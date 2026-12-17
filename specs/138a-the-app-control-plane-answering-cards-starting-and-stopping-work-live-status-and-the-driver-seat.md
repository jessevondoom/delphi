---
id: spec-138a-the-app-control-plane-answering-cards-starting-and-stopping-work-live-status-and-the-driver-seat
title: "138a: The app control plane: answering cards, starting and stopping work, live status, and the driver seat"
author: architect
timestamp: "2026-12-03T00:00:00Z"
status: approved
approved_by: "operator (2026-12-03); amendment 138a-A1 (§12): operator (2026-12-11); amendments 138a-A2 (§13) and 138a-A3 (§14): operator (2026-12-13); erratum E2 (§14.8): operator (2026-12-14); erratum E3 (§14.9) and amendment 138a-A4 (§15): operator (2026-12-14, PR #1225)"   # "waive the council but run a panel review"; "decisions. 1: confirm both and for 2: merge as-is"; 138a-A1: "138a-A1 is approved as is 153"; 138a-A2/A3: "1186 and 1187 are approved, merge them."; erratum E2 (§14.8): "1214 and 1215 are approved as erratta specs"; E3/A4: "approve 1225, 1222, and 1220. merge 1225, 1222, and 1220."
reviewed_by: []   # Panel t_0011 (host Panel of session host-0d4e33d74b032f73, 2026-12-03) read this text; its record is committed as missions/2026-12-03-app-control-plane-138a/councils/001-panel-review-of-spec-138a.md and its changes are applied (section 11). It is a single-family Panel (homogeneous, H-008) and says of itself that it does not count as an independent review, so the lint refuses it here and it is not cited (as specs 139 and 140 do). The operator waived the Council (OD-8: "waive the council but run a panel review").
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the design reads the code on main at 23c56d50 (section 6); the event channel with a hidden window was measured on one Mac with the screen locked (spike X1, section 6), not with the window on screen, on Linux or across sleep; OS notifications from the unsigned app (X2) moved to 138b
source_mission: 2026-11-22-app-control-plane
tags: [spec, app, control-plane, approvals, driver-seat, grants, parity]
---

# Spec 138a: The app control plane

> **Status: approved** by the operator on 2026-12-03, after a Panel review (t_0011; the Council waived). Re-drafted under the parity posture of [`specs/137`](137-parity-with-the-host-agent-no-local-defence-beyond-it-a-clean-daemon-environment-and-a-service-manager-start.md) §2 and GOVERNANCE §5.4 as amended and §5.13. It replaces sections 2.8 and 5.3 of the control-plane plan (`missions/2026-11-22-app-control-plane/design.md`, PR #878): no action-class table, no arming, no daemon dialogs, no dialog probes, no merge classifier in this spec.
> **Builds on (on main):** spec 120 (the app key, its grants and the gate file), spec 130 and spec 120 §13.1 (discovery, pairing by code), 136 S3 and S4 (one key per home, `delphi workspaces`), 137 K (answers bound to workspace, card, exact action and expiry), 137 S1 (a clean daemon environment), 137 B and C (the broker boundary, queued tasks keep their taint).
> **Waits on (not yet on main):** 136 S2 (the driver seat) for slices D1 and D2 (spec 136's amendment A1, called 136-A1 below, is merged, #961); 137 S2a, then 137 S2b (`delphi daemon start`), for slice W1. 136 S5 (the list), which W1 also needs, is merged (#963).
> **Amends:** spec 120 §2 item 5 and AC-1 (pairing by `delphi app` also gives `answer` and `control` once 137 S3's carrier sandbox denies the key file and the app socket, OD-1), spec 120 §4.2 rule 2 and AC-8 (a key holding `answer` may answer a card), spec 120 §5's table (`answer` is built; `control` is added), spec 136 §3.7 item 3 (the app may hold the driver seat), spec 136 §3.2 item 5 (`take` may come from the app's "Take over" button), 136-A1 F3 and AC-20(a) (`driver` and `take` are honoured on the app socket for a key holding `control`; refused `driver_not_allowed` otherwise), spec 136 OD-3 (a Stop for a workspace, in the app), spec 130 §4 item 2 ("answer it in the console"), 137 §5.2 (the typed-lesson composer moved to 138b).
> **Requires of 137 S3 (a stated requirement on that slice):** the carrier sandbox S3 turns on for unattended seats denies reads of `<home>/app/**` and `connect()` to the app socket, and AC-6 here passes under that profile. Until it does, pairing by `delphi app` gives `read` and `request` only (§2.1 item 1, OD-1).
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

> **Proposed amendment, not approved:** [`specs/062`](062-delphi-as-host-agent-mcp-server.md) §3.3.1 (062-A2, Rule 4) adds a `pin` grant (`app.pin_set`, `app.pin_clear`, and the consent action of spec 120's proposed amendment, PR #1270, outside the grants) and a read method `app.projects` under `read`. By operator decision D2 (2026-12-16), `pin` is given at pairing by `delphi app` and in-app to existing keys when a second factor is enrolled (spec 120's proposed amendment, PR #1270), and otherwise through one terminal grant (D4). The terminal grant is an equal alternative everywhere. This is an exception to OD-1 for `pin` only. `answer` and `control` keep OD-1's verified-profile rule. Code pairing stays read-only, and the terminal grant and `--remove` are an equal alternative. `app.hello` gains a read-only `carrier_profile` field. 062 §17 states the exposure that continues on unverified profiles.

Two grants join `app_grants.toml` and `delphi_core::app_keys::GRANTS` (spec 120 §4, §5):

| Grant | Methods | Engine path reused |
| :-- | :-- | :-- |
| `answer` | `app.approval_resolve` | `Broker::resolve_bound` (137 K) |
| `control` | `app.task_cancel`, `app.daemon_stop`, `app.task_submit`, `app.seat_release` | `EngineService::task_cancel`, the server's `daemon.shutdown` (`dispatch_builtin` in `crates/delphi-core/src/server.rs`), `EngineService::task_submit`, spec 136's seat |

1. **Pairing from a terminal gives both, once 137 S3 denies the key to unattended seats** (OD-1, decided, as revised by Panel t_0011 and confirmed by the operator). A key paired by `delphi app` (spec 120 §2) gets `answer` and `control` with `read` and `request`: pairing locally is the operator, so under 137 §2 a separate grant step is friction without security. That default holds **only once** 137 S3's carrier sandbox denies reads of `<home>/app/**` and `connect()` to the app socket, with AC-6 passing under that profile: until then an unattended seat that can read `key.json` could answer its own cards in one call. **Until then**, pairing by `delphi app` gives `read` and `request`, and the operator runs `delphi app grant <name> answer` and `delphi app grant <name> control` once. A key paired by code (spec 120 §13.1) keeps `read` only, and a key paired before this spec gains nothing by an upgrade (spec 120 §5 item 2); the operator gives either grant to such a key once per home with `delphi app grant <name> answer` and `delphi app grant <name> control`, and takes one away with `--remove`. One home's key works at every daemon of the home (136 S3), so one grant covers every workspace. **The default changes in code, with no run-time check:** whichever of A1 and 137 S3 merges second changes the terminal-pairing default to give `answer` and `control`; nothing at pairing time probes whether the sandbox is on. **Where the carrier sandbox is off** (a platform or setup that does not run 137 S3's profile for unattended seats), pairing by `delphi app` gives `read` and `request` only, and the operator grants `answer` and `control` explicitly with `delphi app grant`. `pin` is the one grant that does not wait for a verified profile (062-A2, D2).
2. Each method takes ids and the operator's typed text only (spec 120 §4.2 rule 1). The daemon looks up what an id refers to.
3. Each call writes an event: the engine's own event for the act (`approval.resolved`, `task.cancelled`, `task.created`) with `by: "app:<key name>"`, and `app.request` (key name, method, ids, outcome; never text) as spec 120 §4.2 rule 4 does. `delphi app log` prints both.
4. `delphi app revoke` or taking a grant away applies at the next call, as today (spec 120 §3 item 5; 136 S3's per-call read), and closes a connection that holds the driver seat, which frees the seat (136 §3.2 item 4).
5. **No rate limits** on `answer` or `control`. The console has none; under 137 §2 a limit on the operator's own answers is friction without security.
6. **Their own dispatch, which skips only the rate tally.** Today every keyed app-socket call goes from `server.rs` (`app_request`) to `crates/delphi-engine/src/app_requests.rs`, which admits it through the request rate tally (`tally.admit`), re-reads the key's grants (`app_holds_request`) and writes `app.request`. The `answer` and `control` methods get their own dispatch beside it that skips **only** the rate tally: it keeps the per-call re-read of the key's grants from the key record (so a revoke or a removed grant applies at the next call on an open connection) and the `app.request` record (AC-15). `app.daemon_stop` is routed in `server.rs` (`dispatch_builtin`, next to `daemon.shutdown`), but it is not a shortcut around this dispatch: before it calls `daemon.shutdown` it first passes the same per-call re-read of the key's grants and writes the `app.request` record, as every other `answer` and `control` method does. The other methods are routed to `EngineService`. A test revokes a key between two `app.approval_resolve` calls on one open connection and sees the second refused, and a second test does the same for a `control` method through `server.rs` (AC-2, AC-15).
7. **Both grant names come in A1.** A1 adds `answer` and `control` to `GRANTS` and `app_grants.toml`, with `control` holding no methods; C1 and D1 fill it. So the pairing default of item 1 never hands out a grant that does not exist.

### 2.2 Answering a card (slices A1, A2)

**Daemon (A1).** `app.approval_resolve {approval_id, workspace, payload_blake3, decision, reason?}`:

1. Calls `Broker::resolve_bound(workspace, approval_id, payload_blake3, answer, "app:<key name>")`, the one check 137 K built. So an answer for an expired card, a card of another workspace, a changed action, or a card already answered (by any client) is refused, and exactly one answer commits.
2. **The same answers as the console**: `allow`, `allow_similar`, `allow_session`, `deny` with an optional reason of at most 500 characters (OD-2, decided). `allow_similar` and `allow_session` only where the console offers them (on main: Amber cards); on any other card they are refused as the console refuses them. From the app, `allow_session` lasts for the daemon's current run and ends at `daemon.shutdown`. `allow_similar`'s pattern is built by the daemon, carried on the card, and shown on the card before the click; the app never sends a pattern (AC-4).
3. **The same cards as the console.** A Red card, a merge card (`merge_class::console_only`), an outbound card from a tainted span (spec 145), and a card whose details were withheld from the relay (103 §4.2) may all be answered from the app. The app is not a relay: it runs on this machine and is shown the card's full details (`approval.list` is in `read`, and the app scope is not masked as the relay scope is).
4. No seat is needed and no generation fences it (136 §3.2 item 11a). Fencing is about who drives; the card's own binding is about who may answer. 136-A1's F2 fencing does not apply to answers either: they are bound by 137 K instead.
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
7. **The webview is a boundary for every string the operator did not type**, in every view: the card, the Work view, the list, the composer's history, and the existing Encyclopedia, DocView and Memory views and their Mermaid diagrams (`app/src/Rich.tsx`, `app/src/diagram.ts`), which share the `main` window. Such text comes from agents, pages or the daemon's records of them, which are not the operator (137 §2 item 5.2), and the webview can call the app's commands. So **text not typed by the operator never becomes markup or script, and never reaches an answer or control command.** The live links those existing views already draw (`Rich.tsx`: `openUrl`, `openDoc`) stay as shipped: a link opens a page or a document and calls nothing else. Bidirectional and control characters are shown escaped, and the content security policy (`app/src-tauri/tauri.conf.json`) keeps `default-src 'self'` with no inline script. The answer and control commands are exposed to the `main` window only (`app/src-tauri/capabilities/default.json`) and called from the card component's path only (`Card.tsx` for answers; the Work view, the list's cards and the composer for control), never from a renderer of text not typed by the operator; the composer (2.5) is never pre-filled from agent or page text (AC-5). A per-drawn-card nonce issued by the bridge, so that only `Card.tsx` can reach the answer command, is optional hardening (P2), not a criterion.

### 2.3 Stopping work (slice C1; the buttons in L1 and W1)

1. `app.task_cancel {task_id}` or `{all: true}`: the same call as the console's `task.cancel`, for one task or every task running in the attached workspace. It needs no seat: stopping work is never fenced, so a displaced or read-only-minded operator can always stop a runaway task.
2. `app.daemon_stop {}`: the daemon shuts down as `delphi daemon stop` makes it (`daemon.shutdown`); nothing more, nothing less. Cards still open are ended as the shutdown ends them today.
3. **In the app:** Stop on a running task's row and Stop all in the Work view (built in L1, with the view); Stop workspace on a running workspace's card in the list (136 §3.6; built in W1, beside Start). C1 builds the daemon methods and the bridge call only. Stop on a task and Stop workspace are one click and never confirm. Only Stop all confirms, with one button that names how many tasks are running, and only when any are (OD-7, decided).
4. A cancelled task keeps its inputs' taint if it is resumed later (137 AC-17, unchanged).

### 2.4 Live status (slice L1)

1. **The Work view** (a new screen): every task of the attached workspace's open mission with role, state (queued, running, waiting on a card, blocked, done, failed, cancelled), elapsed time, tokens, and for a waiting task a link to its card. Built from `observe.state` and the event stream, both already in `read`. A field the view needs that `observe.state` lacks is added to `observe.state` as a read; no acting method.
2. **Rebuilt on resync.** On every reconnect, `delphi://resync` (`app/src-tauri/src/lib.rs`) and window focus, the view is rebuilt from `observe.state` and `approval.list`, never from the old event fold alone. A task the daemon reports ended is never shown as running.
3. **Needs-you across workspaces with the list closed** (136 §3.7 item 4): the title row shows the total of waiting cards in every running workspace of the home, refreshed while the window is open (every 30 s, and on focus), within spec 130's and 136 §3.4's limits. A workspace past the summary limit, or one that did not answer, counts as `not checked`, never as 0 (136 §3.4 item 6).
4. **Needs-you with the window hidden: a Dock badge and a count in the window title.** The same total as item 3 is shown as the Dock badge and in the window's title (`Delphi (3)`), through core Tauri (no plugin, no notification). Both show **numbers only**, never a role, a task, a tool or any agent text, since a title and a badge are visible in screen sharing and Mission Control. A workspace counted `not checked` adds nothing to the number. With no waiting card the badge is cleared and the title has no count (AC-16).
5. Activity in the view obeys reduce motion: no spinner, no pulsing state, no animated counters under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`.
6. **While the window is hidden, minimized or on another Space** (decided by spike X1, section 6): its kill criterion fired, so item 2's focus refresh and item 4's refresh are not enough. L1 adds a bridge-side refresh of `approval.list` on a timer while the window is not visible (every 30 s, the same reads and limits as item 3), so a card that arrives hidden is in the window's state when it is shown even if its event was not handled. Because X1 found the delay is macOS's App Nap starving the whole app process (a timer in that process is starved with it), L1 also keeps the app out of App Nap while it is attached to a daemon, through core API (an `NSProcessInfo` activity, `NSActivityUserInitiatedAllowingIdleSystemSleep`; no plugin, no notification), and its tracker row records the hidden-window delay measured again with `app/src-tauri/examples/x1_channel.rs` once it is built. The energy cost of that opt-out is not measured. **Decided 2026-12-05 (operator: "yes turn off app nap"):** the opt-out stays, with the timer; it is held only while the app is attached and given back when it is not (`app/src-tauri/src/nap.rs`).

### 2.5 Driving: the app holds the driver seat (slices D1, D2)

Spec 136 §3.2 keeps one driver seat per workspace, held by a console instance plus a generation (136 OD-6, OD-7 as answered: 137 D12). This spec lets the app hold the same seat under the same rules (136 §3.2 item 12 says what they are: coordination, not a boundary).

**Daemon (D1).**

1. `app.hello` on the app socket gains the optional `driver` object of 136 §3.2 item 2, minus `tty`. Its `instance` is a random id the app makes once per process, never derived from the key or its name, so two processes holding the same key are two holders (AC-10). The daemon records the holder as `app:<key name>` in the seat's `tty` field (cut to 32 characters). Admission is the same function and table as the console's (136 §3.2 item 3) and uses 136-A1's reclaim rows (F1); the app's one connection binds the `command` role, and the seat is freed when it closes (136 §3.2 item 4).
2. A claim needs the `control` grant; there is no separate `drive` grant (OD-3, decided). A `hello` carrying `driver` (or `take`) from a key without `control` is refused `driver_not_allowed`; the same key without `driver` is admitted as a reader, as a console `hello` without `driver` is. This amends 136-A1 F3 and AC-20(a), which refuse `driver` on the app socket: it is honoured there for a key holding `control`. D1 changes the two outputs 136 S2 writes for them: the test for AC-20(a) (`driver_refused_on_app_socket`, which becomes a refusal for a key without `control` and an admission for one with it) and the §12.2 F4 seat-required list (which gains `app.task_submit`).
3. The app sends `driver` only on the operator's action in D2 (OD-6), never when it opens. A reconnect may reclaim the seat (136-A1's reclaim rows) only within the reconnect time; after the app sleeps, is suspended or restarts, it sends no `driver` until the operator sends a turn. `take` from the app is allowed only from the app's explicit "Take over" button (D2), never on a reconnect (136 §3.2 item 5). A console's `--take` takes the seat from the app the same way, and the app's connection is closed and refused on reconnect with `driver_seat_held`, naming the console's terminal.
4. A console refused because the app holds the seat prints: `The desktop app (app-7f3k2q) is driving "research" (since 09:14). Use the app, or take it over here with: delphi --workspace research --take.` with 136 §3.3 item 4's selector.
5. `app.task_submit {target, prompt}`: the console's `task.submit` path, with its checks (an interactive role, not quarantined, 1 to 20,000 characters), **fenced at commit** by the seat's generation (136 §3.2 item 6): its generation compare and its commit share 136-A1's F2 critical section, and `app.task_submit` is on 136-A1 §12.2's seat-required list (the F4 list 136 S2 writes; D1 adds it there). It is a new method, so it needs the seat **from its first release**: no older client sends it, and there is no version-skew window to wait out. Without the seat it is refused with `driver_seat_held` or `driver_seat_lost`. The prompt is the operator's typed text, with the same provenance as a console prompt.
6. `app.seat_release {}` frees the seat without closing the app's connection, so a console can attach without `--take`.
7. Nothing else becomes reachable by holding the seat. `ratify.apply`, `settings.set`, `budget.set`, `permissions.set` and `mission.rewind` stay console methods; a test asserts the app socket refuses them with and without the seat (AC-12).

**App (D2).**

1. A composer under the Work view: choose a role (the interactive roles the daemon lists), type, send. The app claims the seat only on the operator's action: typing in the composer, or pressing "Drive here" (OD-6, decided). It never claims on opening the app or the Work view, so it does not fight a console the operator already uses. The composer is never pre-filled from agent or page text. It keeps the seat until the app quits or the operator releases it (`app.seat_release`). The turn's output streams into the Work view from events the app already reads.
2. When a console holds the seat, the composer says so (holder and since, from the refusal) and offers "Take over", which sends `take` once.
3. When the seat is lost (a console took it), the composer is disabled with one line naming the console's terminal, and a "Take over" button.
4. Stop on the running turn is `app.task_cancel` (2.3).

### 2.6 Starting a workspace (slice W1)

Spec 136 moved `launch` here (136 §5's "moved out" list). Under 137 §2 the plan's signed launch challenge and `launch` grant are dropped: there is no running daemon to check a grant, and starting a daemon is what the operator's own reach can already do from a terminal.

1. A `not running` card in the list (136 §3.6 item 2) gains **Start**. It runs the installed `delphi` (the canonical path the app already resolves for `delphi daemon where`) with `daemon start --workspace=<name>` and `--home=<home>` when the home is not the default (each a single `--flag=value` argument, so a name that starts with `-` cannot be read as a flag): an argument vector built by the selector function of 136 §3.3 item 4, never a shell line.
2. This is a new process-start site in `app/src-tauri/`, listed in `crates/delphi/tests/spawn_sites.toml` with this clause named (136 §3.8). Nothing else may start it.
3. The child gets what 137 §4.1 item 6 says a start with no terminal gets; the app adds nothing to its environment, and in particular no app key, key path or key material (AC-13). 137's starter does the rest: the service-manager backend, the attempt, readiness, rollback.
4. The card shows `starting` until the presence file is ready, then attaches as a pick in the list does. A refused or failed start shows the starter's own message (136 §3.1 item 4's paragraph, or the rollback reason and log path).
5. The button shows on the card of any paired workspace with no running daemon (OD-5, decided): any workspace of a home the app holds a paired key for. No grant is checked, since no daemon is running to check one and starting a daemon is within the operator's own reach (137 §2). A workspace of a home with no paired key keeps 136's copy button.

### 2.7 Friction counts (part of slice C1)

1. `delphi app log --stats [--days N]` prints, per day, from the workspace's event log only: cards raised by tier; answered, by channel (`console`, `app`, `relay`, an authorization); denied on timeout; median and 90th-percentile time to answer by channel; refused answers by reason (expired, answered elsewhere, changed action).
2. No new storage and no card text: it reads `approval.requested` and `approval.resolved` events already written. No network.
3. It is the measure 137 §10 names ("the cost of the posture is not measured"): cards that time out unanswered are the friction that matters, and the app's share of answers shows whether it is the interface in use. It is built in C1, the smallest slice, so it is in place before L1 and before Cut 1 is in use.
4. **Forecast (2027-01-15):** the app answers at least half of all answered cards, and the count of cards denied on timeout does not rise against the two weeks before Cut 1. **Tripwire:** if the app's share of answers is under 25% after two weeks of use, 138b is not written as planned; the counts go to the operator first. These are the decision input for 138b (section 10).
5. **A live Red-card check after Cut 1** (A1 and A2): answer one real Red card from the app, recorded in A2's tracker row; a second live check follows Cut 2 (section 7).
6. **D and W may lag.** D1, D2 and W1 wait on 136 S2 and 137 S2a/S2b. They may land well after Cuts 1 and 2 without reopening 138a.

## 3. Authority

What changes:

- **A paired key holding `answer` answers cards**, any card the console may answer (GOVERNANCE §5.4 as amended allows it). Spec 120 §4.2 rule 2 and AC-8 are amended for such keys only; for every other key they stand.
- **A paired key holding `control` cancels tasks, stops a daemon, holds the driver seat and sends turns.** Pairing by `delphi app` gives `answer` and `control` once 137 S3's carrier sandbox denies the key file and the app socket (OD-1); until then the operator grants them once with `delphi app grant`. Starting a daemon from the app adds one spawn site, shown for any paired workspace with no running daemon (OD-5).

How each limit is classed under 137 §2:

| Check | Faces | Class | Test |
| :-- | :-- | :-- | :-- |
| the key's grants on the app socket | a process with the operator's reach, which can read `<home>/app/key.json` (spec 120 §12) | a confirmation: it stops an unpaired or under-granted copy of the app acting by mistake, not a process of the operator's | AC-2, AC-7 |
| the same grants, `delphi app grant`, pairing, the key file | an agent with only Delphi's tools, or a seat inside Delphi's sandbox | **a broker boundary**, kept: no Delphi tool, bridge method or token reaches an `app.*` acting method, grants itself one, issues a pairing ticket, completes a pairing, connects to the app socket, or reads the key file; under Delphi's sandbox profile and under 137 S3's carrier profile | AC-6 |
| the answer's binding (workspace, card, action hash, expiry, one commit) | every client | kept as built by 137 K; the app's answers go through the same function | AC-3 |
| text rendered in the webview | text not typed by the operator (agents, pages, records of them) | **a boundary**: such text never becomes markup or script and never reaches an answer or control command | AC-5 |
| the app socket's file mode and peer user id | other OS users | **a boundary**, unchanged (spec 120 §8) | spec 120's tests |
| the driver seat | consoles and the app | coordination, not a boundary (136 §3.2 item 12) | AC-10 |
| Start's spawn site | the gate file | a review rule on the code: only the listed clause may start a process | AC-13 |

What it may never do:

1. Raise taint. Answering a card never raises the taint of the inputs behind it, and a cancelled task resumed later keeps its inputs' lowest taint (137 AC-17; AC-6 here repeats it for the app's path).
2. Reach the console's other methods. Holding the seat or both grants gives no `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, pairing or grant method (AC-12).
3. Answer from off the machine. The app socket is a Unix socket checked by peer user id; this spec adds no listener and no forwarding. By GOVERNANCE §5.4, an answer that arrives from off the machine is a relay answer whatever carries it. An answer given in the app through screen sharing or remote-desktop input is therefore an off-machine answer by the charter, and so is one typed at a console over SSH. Delphi cannot detect either: that is a stated limit under §5.13 (OD-4, decided as revised by Panel t_0011), not a local answer, and nothing in this spec claims to tell them apart.
4. Turn a host's or a seat's text into an answer or a turn. The app sends ids and the operator's typed text only.

**A stolen key file with both grants** can do what the operator's terminal can do with the console's answers: approve pending cards, start and stop work. That is the reach any process running as the operator already has (§5.13), and `delphi app revoke` ends it at the next call on every daemon of the home. So that the key does not travel by accident, `<home>/app/key.json` is excluded from `delphi debug bundle`, `/export all` and bundle export (tested in A1, AC-6). So that an unattended seat cannot use it, 137 S3's carrier sandbox denies reading it and connecting to the app socket (header; §2.1 item 1).

**Gate paths.** A1 and C1 change `app_grants.toml`; W1 changes `spawn_sites.toml`. Each is merged by the operator at a terminal (spec 094), one slice per pull request.

## 4. Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| S0 | (the spec) | this file, `compiled/`, tracker | (docs) | — | none | the operator's approval |
| X | AC-1 | section 6 of this file; the probe `app/src-tauri/examples/x1_channel.rs` (with `examples/x1/`) and a burst test in `app/src-tauri/src/bridge.rs`, kept so L1 can measure again | (docs) | 3-5 | S0 | none |
| A1 | AC-2, AC-3, AC-4, AC-6, AC-15 | `crates/delphi-core/src/app_keys.rs` (both grant names; `control` holds no methods yet), `crates/delphi-core/src/server.rs` (route `answer` and `control` methods to the new dispatch), `crates/delphi-engine/src/app_requests.rs` (a dispatch beside `app_request` that skips only `tally.admit`, keeping the per-call grant re-read and `app.request`), `crates/delphi-engine/src/service.rs` (`app.approval_resolve`), `crates/delphi/tests/app_grants.toml`, `crates/delphi/tests/app_grants.rs`, `crates/delphi/src/main.rs` (the terminal-pairing default, conditional on 137 S3 (§2.1 item 1); `key.json` left out of `debug bundle`, `/export all` and bundle export), `crates/delphi-engine/tests/app_socket.rs` (revoke between two calls on one connection), `docs/reference/` regenerated | 280-330 | 7-9 | S0 | gate file: the operator merges |
| A2 | AC-5, AC-9 (cards) | `app/src/screens/Card.tsx` (new), `app/src/view.ts`, `app/src/types.ts`, `app/src/requests.ts`, `app/src-tauri/src/ask.rs`, `app/src-tauri/src/lib.rs`, `app/src-tauri/capabilities/default.json` (checked), `app/test/` (inert-text tests for the card and for the existing Encyclopedia, DocView, Memory and Mermaid paths) | 320-380 | 8-10 | A1 (not L1: X1 found no event lost, section 6) | X1's result written |
| C1 | AC-7 (daemon), AC-14, AC-15 (control) | `app_keys.rs` (`control`'s methods), `crates/delphi-core/src/server.rs` (`app.daemon_stop` in `dispatch_builtin`, beside `daemon.shutdown`), `crates/delphi-engine/src/app_requests.rs` (`app.task_cancel` through A1's dispatch), `service.rs` (`app.task_cancel`), `app_grants.toml`, `app_grants.rs`, `ask.rs` (the daemon methods and the bridge call only; no buttons), `crates/delphi/src/main.rs` (`app log --stats`, `CMDS`), `crates/delphi/tests/app_log.rs`, `docs/reference/` regenerated | 250-320 | 4-6 | S0 (A1 for the dispatch and the grant name, if A1 merges first; else C1 adds them) | gate file: the operator merges |
| L1 | AC-7 (Stop, Stop all), AC-8, AC-9 (status), AC-16 | `app/src/screens/Work.tsx` (new, with Stop and Stop all), `app/src/work.ts` (new), `app/src/view.ts`, `app/src-tauri/src/bridge.rs` (refresh on focus and resync; needs-you summaries), `app/src-tauri/src/locate.rs`, `app/src-tauri/src/lib.rs` (the Dock badge and the window-title count, core Tauri), `crates/delphi-engine/src/service.rs` (`observe.state` fields, read only), `app/test/` | 340-400 | 7-10 | X1, C1 | X1's result written |
| D1 | AC-10, AC-11, AC-12 | `crates/delphi-core/src/server.rs` (`driver` on `app.hello`, the shared admission function), `crates/delphi-core/src/presence.rs` (the refusal's words), `service.rs` (`app.task_submit`, `app.seat_release`), `app_requests.rs` (both through A1's dispatch), `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `crates/delphi-engine/tests/daemon.rs`, and the two 136 S2 outputs it changes: the AC-20(a) test `driver_refused_on_app_socket` and the §12.2 F4 seat-required list | 280-330 | 9-11 (re-estimated when 136 S2 merges) | C1 | 136 S2 merged; gate file |
| D2 | AC-10 (app side), AC-11 (app side) | `app/src/screens/Work.tsx` (composer), `app/src/work.ts`, `app/src-tauri/src/bridge.rs` (the claim with a per-process instance id, `take` once), `ask.rs`, `app/test/` | 200-250 | 4-6 | D1, L1 | none |
| W1 | AC-7 (Stop workspace), AC-13 | `app/src-tauri/src/lib.rs` and a new `app/src-tauri/src/start.rs` (the spawn site; `--workspace=<name>`), `crates/delphi/tests/spawn_sites.toml`, `app/src/screens/Start.tsx` (Start and Stop workspace on the cards), `app/test/` | 180-280 | 5-7 | C1 | 137 S2a, then 137 S2b, merged (136 S5 is merged, #963); gate file |
| | **Total** | | | **47-64, plus about 1 h per red-team read (A1 and D1)** | | |

Eight build slices, at the limit of spec 133 §2.3's guidance. Each closes its criteria with tests and fits one pull request. Order: A1 and C1 start after S0 and do not wait on X; X1 runs beside them, and its result decides A2 and L1, which start only once it is written; A2 after A1; L1 after C1. **Cut 1** (A1, A2): the app answers cards; a live Red-card check follows it (§2.7 item 5). **Cut 2** (C1, L1): it stops work and shows it, with the friction counts and the Dock badge. D1 and D2 follow 136 S2; W1 follows 137 S2a and S2b; D and W may lag without reopening 138a (§2.7 item 6). The AC-6 test under 137 S3's carrier profile, and the switch of the terminal-pairing default to `answer` and `control`, land in whichever of A1 and 137 S3 merges second (§2.1 item 1).

Every slice's pull request carries spec 133 §2.1's table of criteria, tests and results. A1 and D1 each get a red-team read of the diff before merge (about 1 h each, outside the slice hours), as spec 120 §9 asked of its grant slices, with the fixtures named in section 5: a page or card whose text tries to become an answer, an agent span calling `app.*` methods, a replayed answer, a second app process with the same key. C1 repeats A1's grant pattern and dispatch for two methods and gets no separate read.

## 5. Acceptance criteria

1. **AC-1 (spike X):** section 6 holds X1's result, measured on macOS (and on Linux where a machine is available, else marked not run), with its kill criterion applied, before L1 or A2 starts; X2 is run under 138b.
2. **AC-2 (grant):** `app.approval_resolve` is listed only under `answer`, in `GRANTS` and in `app_grants.toml`, and both `answer` and `control` exist from A1 on; pairing by `delphi app` gives `read` and `request`, plus `answer` and `control` once 137 S3's carrier profile denies the key file and the app socket with AC-6 passing under it (the default changes in code in whichever of A1 and 137 S3 merges second, with no run-time check; where the carrier sandbox is off, `read` and `request` only), and pairing by code gives `read` only; a key without `answer` is refused; a key that gains it by `delphi app grant` can call it at the next call, at every daemon of the home; a key revoked between two `app.approval_resolve` calls on one open connection is refused at the second (the dispatch skips only the rate tally, never the grant re-read), and the same holds for a `control` method in a test that reaches `server.rs`, so `app.daemon_stop` from `dispatch_builtin` is refused after a revoke and never reaches `daemon.shutdown`; an upgrade gives no key the grant.
3. **AC-3 (binding):** an app answer is refused when the card has expired, was already answered (by the console, the relay or the app), belongs to another workspace, or when its action changed (another hash); of a console answer and an app answer sent at once, exactly one commits; the committed answer's `by` is `app:<key name>`.
4. **AC-4 (same answers as the console):** from the app, a Red card, a merge card, a tainted outbound card and a card withheld from the relay can each be allowed and denied; `allow_similar` and `allow_session` are offered and accepted only where the console offers them (Amber, on main), and behave as the console's (OD-2); an app `allow_session` ends at `daemon.shutdown` and does not hold in the daemon's next run; `allow_similar` uses the pattern the daemon built and the card showed, and the call carries no pattern; `approval.relay_resolve` is unchanged and still refuses each of those.
5. **AC-5 (text not typed by the operator is data):** every string not typed by the operator, in every view (card, Work view, list, composer history, and the existing Encyclopedia, DocView and Memory views and Mermaid diagrams), that holds HTML, a script tag, a markdown or HTML link, a `javascript:` address, or bidirectional or control characters renders as inert text with the characters escaped; no click on it calls an answer or control command (a live link in the existing views opens a page or a document only); the content security policy has no `unsafe-inline` or `unsafe-eval` in `script-src` (or `default-src`) and no remote source; `app/src-tauri/capabilities/default.json` exposes the answer and control commands to the `main` window only, and in the window the answer command is called only from `Card.tsx` and the control commands only from the named Stop, Stop all, Stop workspace and composer buttons, never from a text renderer (a static test finds each command's call sites in `app/src` and fails on any other); Mermaid is configured with `securityLevel: 'strict'`, so a diagram's click handlers cannot call JavaScript, and a test checks that the configuration uses it; the composer is never pre-filled from agent or page text. On a card: a hashed argument field is never shortened silently; runs of whitespace and newlines are drawn as `␠×N` and `⏎`; a cut field shows its head, its tail and "N characters hidden"; an agent-written summary sits under the daemon-built action, labelled "agent's description". The answer buttons ignore input for 500 ms after the card is first drawn and after a layout change; a card never opens or reorders on its own; Allow is never focused by default. Against a daemon without `app.approval_resolve`, the card says the daemon must be updated and shows no answer buttons.
6. **AC-6 (the broker boundary):** an agent with only Delphi's tools cannot, through any Delphi tool, the bridge, the host socket or its token, call `app.approval_resolve`, `app.task_cancel`, `app.daemon_stop`, `app.task_submit` or `app.seat_release`, run `delphi app grant`, issue a pairing ticket, complete a pairing, `connect()` to the app socket, or read `<home>/app/key.json`; the last four are tested inside the real sandbox profiles, not only through Delphi's tools: Delphi's own profile, and 137 S3's carrier profile (in whichever of A1 and 137 S3 merges second); `key.json` is absent from `delphi debug bundle`, `/export all` and bundle export; an app answer to a card does not raise the taint of the inputs behind it.
7. **AC-7 (stop):** `app.task_cancel` with a task id cancels that task and writes `task.cancelled` with `by: app:<key name>`; with `all` it cancels every running task of the attached workspace; a task id unknown to this daemon is refused; `app.daemon_stop` stops the daemon as `delphi daemon stop` does; neither needs the seat, and both are refused to a key without `control`. In the app, Stop all asks for one confirmation naming the running count, only when any task is running; Stop on a task and Stop workspace never confirm.
8. **AC-8 (live status):** the Work view lists every task with role, state, elapsed time, tokens and its waiting card; after a reconnect, a resync or a focus it is rebuilt from `observe.state` and `approval.list`, and a task the daemon reports ended is never shown as running; the title row's needs-you total counts every running workspace of the home (the total across workspaces), and one not summarized shows `not checked`, never 0.
9. **AC-9 (reduce motion):** under `prefers-reduced-motion` or `DELPHI_REDUCE_MOTION=1`, the card's deadline is a static time, the Work view shows no spinner or animation, and nothing in the title row animates.
10. **AC-10 (the seat):** the app claims the seat with `driver` on `app.hello` through the same admission function as the console, with a random instance id made per process; a second app process using the same key is a different holder and is refused (or takes only by "Take over") as a second console would be; a console started while the app holds the seat is refused with section 2.5 item 4's words and exit code 4; the app sends no `driver` on opening or on a reconnect before the operator types in the composer or presses "Drive here"; a console's `--take` takes it from the app, whose next `app.task_submit` (queued before the take) is refused with `driver_seat_lost`; of a console `--take` and an app `app.task_submit` racing, the submit commits only under the generation it was sent with; the app's "Take over" sends `take` once and a reconnect never does; a reconnect reclaims only within the reconnect time, and after the app sleeps or restarts it sends no `driver` until the operator sends a turn; a `hello` with `driver` from a key without `control` is refused `driver_not_allowed`; `app.seat_release` frees the seat; `delphi app revoke` closes a connection holding the seat and the seat is free afterwards.
11. **AC-11 (send a turn):** `app.task_submit` with the seat starts the same task as the console's `task.submit` with the same checks (interactive role, quarantine, 1 to 20,000 characters), with `by: app:<key name>`; without the seat it is refused; it takes no parameter but `target` and `prompt`.
12. **AC-12 (nothing else):** with both grants and the seat, the app socket refuses `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, `approval.resolve`, `task.submit`, every `APP_ADMIN_METHODS` entry and `auth.issue`.
13. **AC-13 (start):** Start runs the installed `delphi` with exactly `daemon start --workspace=<name>` (plus `--home=<home>` when not the default), from the one site listed in `spawn_sites.toml`, with no shell; shell-hostile names (spaces, quotes, `$`, a leading `-`) reach the starter as single arguments; a refused start shows the starter's message; the button shows on every paired workspace with no running daemon, whatever the key's grants, and is absent on a running one and on a workspace of a home with no paired key.
14. **AC-14 (friction counts):** `delphi app log --stats` over a fixture event log prints the counts and times of section 2.7 per channel and tier, reads no file but the event log, and prints no card text.
15. **AC-15 (record):** every `answer` and `control` call writes `app.request` with the key's name, method, ids and outcome and no text, through the dispatch of §2.1 item 6, `app.daemon_stop` included (its record is written, and its grants re-read, in `server.rs` before `daemon.shutdown` is called); `delphi app log` prints it.
16. **AC-16 (needs-you while hidden):** with the window hidden, the Dock badge and the window title show the needs-you total of §2.4 item 3 as a number only; no role, task, tool or agent text ever reaches the badge or the title; with no waiting card the badge is cleared and the title has no count; it uses core Tauri and adds no plugin.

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
- **X1 result** (2026-12-04; MacBookPro17,1, Apple M1, 8 cores, 16 GB, macOS 26.6.2; macOS only, Linux not run). **How:** `app/src-tauri/examples/x1_channel.rs`. A stand-in daemon, a second run of the same program in its own process and a temporary folder (no Delphi home, no model call), pushes `approval.requested` events on a narrator socket. The app's own `Bridge` attaches, pumps and forwards each batch on `delphi://events` as `lib.rs` does, into a real WKWebView window that follows `App.tsx`'s path to a card: the event arrives, a 300 ms timer, a state read through the bridge (`session.ping` to the stand-in, as `observe.state` would go), the next frame. The window reports wall-clock times back. Window states were set through Tauri's API (`hide`, `minimize`, and a second always-on-top window covering the first as the stand-in for another Space, since both make WebKit see the window as not visible). **Two conditions shaped every number:** the screen was locked through all runs (the operator was away), so the page reported `visibilityState: hidden` in every case, the "visible" one included, and no frame was ever drawn (`requestAnimationFrame` does not run in a hidden page); and other sessions' builds held the load average at 110 to 200 on 8 cores. The app as shipped leaves App Nap on; a second run turned it off for the process (`NSAppSleepDisabled`) and was otherwise the same.

  | Case | App Nap on (as shipped) | App Nap off: events arrived, event p50 / p95 / max | App Nap off: state read p50 / p95 / max |
  | :-- | :-- | :-- | :-- |
  | "visible" (screen locked), 30 events 300 ms apart | 30 of 30, p95 45 ms | 30 of 30; 43 / 52 / 62 ms | 348 / 377 / 379 ms |
  | hidden (`hide`) | **none handled in 29 minutes** (run stopped) | 30 of 30; 44 / 48 / 50 ms | 349 / 364 ms / **316.5 s** (one read) |
  | minimized | not reached | 30 of 30; 45 / 56 / 85 ms | 389 / 672 / 706 ms |
  | occluded (for another Space) | not reached | 30 of 30; 43 / 46 / 49 ms | 368 / 652 ms / 6.3 s |
  | burst of 1,000, "visible" | not reached | 1,000 of 1,000, in order; 9 / 52 / 53 ms | 12.1 s (all) |
  | burst of 1,000, hidden | not reached | 1,000 of 1,000, in order; 7 / 51 / 52 ms | 5.2 s (all) |
  | reconnect (daemon closes every connection), then 30 | not reached | window told up after 600 ms; 30 of 30; 43 / 44 / 54 ms | 356 / 398 / 663 ms |
  | reconnect while hidden, then 30 | not reached | window told up after 550 ms; 30 of 30; 43 / 48 / 52 ms | 367 / 657 ms / 6.4 s |
  | hidden 10 minutes idle, then 30 one second apart | not reached | 30 of 30; 43 / 46 / 65 ms | 1,053 / 1,062 / 2,058 ms |

  **Findings.** (1) With App Nap on, the hidden app dropped to priority 4 (the band App Nap gives a hidden app; Terminal, also hidden, sat there too) and got 0.01 s of CPU in 29 minutes under that load: the 30 events of the hidden case were never handled, and neither were the bridge's own timers. App Nap starves the whole process, the bridge thread included, not only WebKit. (2) With App Nap off, every hidden state delivered every event to the page's listener within 56 ms at p95 (85 ms at most). The state read that draws the card follows within about 0.4 to 0.7 s at p95, and about 1.06 s after 10 idle minutes, when WebKit stretches the 300 ms timer to about one second. Single reads stalled for 6.3 s and once for 316.5 s, unexplained (the event had arrived in 50 ms). (3) No event was lost, duplicated or reordered: 2,210 events in each of two App-Nap-off runs (10 minutes and 2 minutes idle), bursts and reconnects included, and no `resync_required` was needed (the daemon's per-client queue holds 1,024). A reconnect is reported to the window within 0.6 s and the window refetches on it. (4) The round trip of an `invoke` that reaches the daemon, 200 times: p50 1 ms, p95 4 ms, max 27 ms (WebKit's `performance.now` has 1 ms steps). (5) The state reads after a burst (5 to 12 s) are not separated from the probe's own reporting, one `invoke` per batch. `app/src-tauri/src/bridge.rs` keeps a test that a burst of 1,000 reaches the sink whole and in order with no resync.

  **Kill criterion applied.** The 95th percentile exceeded 2 seconds in a hidden state (App Nap on, as shipped: unbounded), so **L1 adds a bridge-side refresh of `approval.list` on a timer while hidden, and §2.4 item 6 says so**. It also adds the App Nap opt-out, the measured remedy, because the timer runs in the same starved process. No event was lost without a resync, so **A2 does not depend on L1** (§4). **Not verified:** listed in §8 item 1. The probe runs again as `x1_channel --stand-in <dir> &` then `x1_channel --dir <dir> --out <file>`.
- **X2 (OS notifications from the unsigned app) moved to spec 138b** (section 10), with its kill criterion: no notification code ships in 138a, so its result decides nothing here.

## 7. Verification plan

| Criterion | Test or check |
| :-- | :-- |
| AC-1 | section 6 read in X's pull request (X1 only); the tracker row for X names the machine and date |
| AC-2 | `crates/delphi/tests/app_grants.rs` (the table equals the file; both grant names present); `delphi_core::app_keys::tests::spec_138a_ac_2_terminal_pairing_gives_answer_and_control_and_code_pairing_does_not` (with the S3 condition); `crates/delphi-engine/tests/app_socket.rs::spec_138a_ac_2_a_revoke_between_two_answers_on_one_connection_refuses_the_second`; `crates/delphi-engine/tests/daemon.rs::spec_138a_ac_2_a_revoke_between_two_control_calls_refuses_the_second_in_server_rs` (`app.daemon_stop` through `dispatch_builtin`; the daemon keeps running); `crates/delphi-engine/tests/daemon.rs::spec_138a_ac_2_a_granted_key_answers_at_a_second_daemon_of_the_home` |
| AC-3 | `service::tests::spec_138a_ac_3_an_app_answer_is_bound_like_a_console_answer` (expired, other workspace, changed hash, already answered); `service::tests::spec_138a_ac_3_of_a_console_and_an_app_answer_exactly_one_commits` (concurrent, 20 rounds) |
| AC-4 | `service::tests::spec_138a_ac_4_the_app_answers_red_merge_tainted_and_withheld_cards`; `service::tests::spec_138a_ac_4_app_allow_session_ends_at_shutdown`; `service::tests::spec_138a_ac_4_allow_similar_uses_the_daemon_built_pattern_shown_on_the_card`; `service::tests::spec_138a_ac_4_allow_similar_and_allow_session_only_where_the_console_offers_them`; `service::tests::a_relay_can_approve_amber_deny_anything_and_never_approve_red` (existing, unchanged) |
| AC-5 | `app/test/card.test.ts::spec 138a AC-5 hostile card text renders inert`; `app/test/work.test.ts::spec 138a AC-5 text not typed by the operator renders inert in every view`; `app/test/rich.test.ts::spec 138a AC-5 the Encyclopedia, DocView, Memory and Mermaid paths render hostile text inert and reach no answer or control command`; `app/test/card.test.ts::spec 138a AC-5 hashed fields are drawn whole, whitespace visible, cuts show head tail and count`; `app/test/card.test.ts::spec 138a AC-5 buttons ignore input for 500 ms after draw and layout change, and Allow is not focused`; `app/test/card.test.ts::spec 138a AC-5 an older daemon shows update needed and no buttons`; `app/src-tauri` tests `spec_138a_ac_5_the_csp_allows_no_inline_or_remote_script` and `spec_138a_ac_5_answer_and_control_commands_reach_the_main_window_only` (reads `capabilities/default.json`); `app/test/call-sites.test.ts::spec 138a AC-5 answer and control commands are called only from Card.tsx and the named Stop, Stop all, Stop workspace and composer buttons` (static: finds each command's call sites in `app/src`, fails on any other); `app/test/rich.test.ts::spec 138a AC-5 Mermaid uses securityLevel strict` |
| AC-6 | `crates/delphi-engine/tests/daemon.rs::spec_138a_ac_6_an_agent_with_only_delphi_tools_reaches_no_app_method` (host socket, bridge token, MCP tools); `daemon.rs::spec_138a_ac_6_inside_the_sandbox_profile_no_pairing_and_no_app_socket_connect` (run under Delphi's real sandbox profile, and under 137 S3's carrier profile in whichever slice merges second); `crates/delphi/tests/debug_bundle.rs::spec_138a_ac_6_the_app_key_is_never_exported` (`debug bundle`, `/export all`, bundle export); `service::tests::spec_138a_ac_6_an_app_answer_does_not_raise_input_taint` |
| AC-7 | `service::tests::spec_138a_ac_7_app_task_cancel_one_and_all`; `daemon.rs::spec_138a_ac_7_app_daemon_stop_stops_like_the_cli`; `app_keys::tests::spec_138a_ac_7_control_is_needed`; `app/test/work.test.ts::spec 138a AC-7 Stop all confirms with the running count only when any run, other Stops never confirm` (L1, and W1 for Stop workspace) |
| AC-8 | `app/test/work.test.ts::spec 138a AC-8 the view is rebuilt on resync and never shows an ended task running`; `app/test/work.test.ts::spec 138a AC-8 total across workspaces`; `app/src-tauri` `locate` test `spec_138a_ac_8_an_unsummarized_workspace_is_not_checked` |
| AC-9 | `app/test/motion.test.ts::spec 138a AC-9` (card, Work view, title row under reduced motion) |
| AC-10 | `daemon.rs::spec_138a_ac_10_the_app_holds_the_seat_and_a_console_is_refused`, `…_a_console_take_fences_the_apps_queued_submit`, `…_a_key_without_control_does_not_drive`, `…_seat_release_frees_the_seat`, `…_a_second_process_with_the_same_key_is_another_holder`, `…_no_reclaim_after_sleep_or_restart`, `…_revoke_frees_the_seat`; `daemon.rs::spec_138a_ac_10_app_submit_fenced_across_take` (100 runs); `crates/delphi/tests/e2e.rs::spec_138a_ac_10_console_refused_while_app_drives` (pty) for the console's words and exit code 4; `app/test/work.test.ts` for "Take over" sending `take` once and for no claim before the operator types or presses "Drive here" |
| AC-11 | `service::tests::spec_138a_ac_11_app_task_submit_has_the_console_checks_and_is_fenced` |
| AC-12 | `daemon.rs::spec_138a_ac_12_the_seat_and_both_grants_reach_no_console_method` |
| AC-13 | `crates/delphi/tests/spawn_sites.rs` (the listed clause); `app/src-tauri` `start` test `spec_138a_ac_13_start_passes_hostile_names_as_single_arguments`; one live start on macOS, recorded in W1's tracker row |
| AC-14 | `crates/delphi/tests/app_log.rs::spec_138a_ac_14_stats_from_a_fixture_event_log` (C1) |
| AC-15 | `service::tests::spec_138a_ac_15_every_app_act_writes_app_request_without_text`; `daemon.rs::spec_138a_ac_15_app_daemon_stop_writes_app_request_before_shutdown` |
| AC-16 | `app/src-tauri` test `spec_138a_ac_16_badge_and_title_show_a_number_only` (a waiting card whose role, task and summary hold marker text: neither the badge nor the title contains it); `app/test/work.test.ts::spec 138a AC-16 no waiting card clears the badge and the title count` |
| Live | after Cut 1: answer one real Red card from the app, recorded in A2's tracker row. After Cut 2: pair with `delphi app` (which gives `answer` and `control`), or grant both with `delphi app grant` until 137 S3 has merged, answer a real Red card from the app, cancel a running task, stop and start a workspace; recorded in L1's tracker row |
| Gates | `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo run -q --locked -p delphi -- lint --repo .`, the app's `npm test` and `cargo test` in `app/src-tauri` |

## 8. What is not verified

1. **What X1 did not reach** (section 6): a window on screen (the screen was locked through every run, so no frame was drawn and the "visible" case is a locked-screen case), a window on another Space itself (occlusion stood in for it), sleep and wake, Linux, App Nap on an idle machine (every run was under other sessions' builds), and whether the App Nap opt-out of §2.4 item 6 holds in the bundled app. X2 (notifications from the unsigned app) is 138b's.
2. **That the app becomes the interface in use.** Section 2.7's counts measure it after release; nothing measures it before.
3. **The fields `observe.state` carries for the Work view** were read from the app's types, not checked against every task state; L1 adds what is missing as a read.
4. **That `daemon.shutdown` ends open cards as a denial.** This spec relies on whatever it does today and says so (2.3 item 2); C1's builder confirms it in a test and writes the answer into C1's tracker row.
5. **Screen-sharing and remote-desktop input** to the app cannot be told from local input. By GOVERNANCE §5.4 such an answer is off-machine (a relay answer whatever carries it), as one from a console over SSH is; Delphi cannot detect it, and that is a stated limit under §5.13 (OD-4).
6. **The hour ranges** are guesses for a builder who knows the code, not measurements. D1's is re-estimated when 136 S2 merges.
7. **The forecast of §2.7 item 4** is a forecast, checked on 2027-01-15 from the counts.

## 9. Decisions for the operator

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | Should pairing from a terminal (`delphi app`) give `answer` and `control` by default, or should the operator grant them once with `delphi app grant`? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"), revised by Panel t_0011 and confirmed by the operator ("1: confirm both"):** pairing from a terminal (`delphi app`) gives `answer` and `control` by default **only once** 137 S3's carrier sandbox denies reads of `<home>/app/**` and `connect()` to the app socket, with AC-6 passing under that profile. Until then it gives `read` and `request`, and the operator runs `delphi app grant` once. Pairing by code keeps `read`; `delphi app grant` gives either grant to such a key or to one paired before this spec (§2.1 item 1). | proposed: yes | A1, C1 |
| OD-2 | Should the app offer every console answer (allow, allow similar, allow for the session, deny) or only allow and deny? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** every answer the console offers: allow, allow similar, allow for the session, deny. §5.4 lets the app answer what the console answers, and the engine path is the same (§2.2). | proposed: yes | A1, A2 |
| OD-3 | One `control` grant for cancel, stop, drive and start, or a separate `drive` grant for the seat and `app.task_submit`? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** one `control` grant, with no separate `drive` grant. The four are one power (running work), and a second grant is a second command for the operator with no gain under 137 §2 (§2.1, §2.5). | proposed: no (a protocol and gate-file shape) | C1, D1 |
| OD-4 | Is an answer given in the app through a screen-sharing or remote-desktop session a local answer, or a relay answer under §5.10? | **Decided 2026-12-03, revised by Panel t_0011 and confirmed by the operator ("1: confirm both"):** by GOVERNANCE §5.4, an answer arriving from off the machine is a relay answer whatever carries it. Remote-desktop or screen-share input is therefore off-machine by the charter, and so is a console over SSH. Delphi cannot detect either; that is a stated limit under §5.13. No slice changes (§3 item 3, §8 item 5). The first decision ("a local answer") contradicted the charter and is withdrawn. | proposed: yes | none |
| OD-5 | What shows the Start button, given there is no running daemon to check a grant? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** the Start button shows for any paired workspace with no running daemon (§2.6 item 5). The draft had recommended showing it only for a key that held `control` at its last connection. | proposed: yes | W1 |
| OD-6 | When does the app claim the driver seat? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** only on the operator's action: typing in the composer or pressing "Drive here", never on open, so it doesn't fight the console. It keeps the seat until the app quits or the operator releases it (§2.5). | proposed: yes | D1, D2 |
| OD-7 | Should Stop workspace and Stop all confirm? | **Decided 2026-12-03 (operator: "follow your 962 recommendations"):** only "Stop all" confirms (one button naming how many tasks are running, and only when any are); stopping one workspace, or one task, does not (§2.3 item 3). The draft had recommended confirming Stop workspace too. | proposed: yes | C1 |
| OD-8 | Approve this spec? | **Decided 2026-12-03:** Council waived; Panel t_0011 (operator: "waive the council but run a panel review"; then "decisions. 1: confirm both and for 2: merge as-is"). Approved with the Panel's changes applied (section 11). | — | none |

## 10. Deferred to spec 138b

Spec 138b (about 45-65 hours, written after 138a's Cut 2 and at least two weeks of section 2.7's counts) holds the richer controls. None is built or approved by this spec.

| Item | From | Hours (guess) |
| :-- | :-- | --: |
| Spike X2, moved from 138a: OS notifications from the unsigned app. On macOS 26 with the ad-hoc-signed `Delphi.app` of the release: whether a notification (the Tauri notification plugin, in a scratch build only) can be posted, whether the permission prompt appears, whether the permission survives an app update (spec 120 §12 found the keychain does not survive one), and whether a click focuses the window; on Linux, whether `org.freedesktop.Notifications` answers. Kill criterion: if permission is lost at every update, the needs-you signal is the Dock badge and the window title, without notifications | 138a's draft spike X | 2-3 |
| Notifications for a waiting card (the Tauri plugin amends spec 111 §2 and passes the dependency gate), shaped by X2's result; the Dock badge and window-title count without a plugin are 138a's (L1) | plan E9; 136 §3.7 item 4 | 6-9 |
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

- **Architect:** A1 and C1 depend on S0, not on X; X2 moved to 138b and X is 3-5 h (§4, §6, AC-1). C1 is the daemon methods and the bridge call only; Stop and Stop all are built in L1, Stop workspace in W1 (§2.3, §4). D1 waits on 136 S2 with 136-A1 merged, uses its reclaim rows (F1), shares F2's critical section for `app.task_submit`, which is on its seat-required list, and amends 136-A1 F3 and AC-20(a) and 136 §3.2 item 5 (header, §2.5). W1 waits on 137 S2a then S2b; 136 S5 is merged (#963). An older daemon shows "update needed" and no buttons (§2.2 item 4). Estimate 45-62 h plus about 1 h per red-team read, for A1 and D1 only (§4). Criteria: the seat clause moved from AC-15 to AC-10; Stop all's confirmation in AC-7; named tests for AC-8 and AC-10.
- **Red-team:** F1 a key without `control` sending `driver` is refused `driver_not_allowed` (§2.5 item 2). F2 the app's `driver.instance` is a random per-process id (§2.5 item 1, AC-10). F3 no pairing or app-socket connect from inside the sandbox, tested under the real profile (§3, AC-6). F4 what is drawn is what the hash covers (§2.2 A2 item 1, AC-5). F5 no answer by surprise (§2.2 A2 item 3, AC-5). F6 every string not typed by the operator, in every view; commands for the main window only; no pre-filled composer (§2.2 A2 item 7, AC-5). F7 `allow_session` ends at `daemon.shutdown`; `allow_similar`'s pattern is the daemon's, shown first (§2.2 item 2, AC-4). F8 reclaim only within the reconnect time; `key.json` never exported; no key in W1's child (§2.5 item 3, §3, §2.6 item 3). F9 136-A1's F2 fencing does not apply to answers (§2.2 item 4).

These are seat reviews and are not cited in `reviewed_by`.

**Panel t_0011, 2026-12-03** (the operator waived the Council: "waive the council but run a panel review"). A host Panel with architect, red-team and strategist seats, all Claude: homogeneous (H-008), so it does not count as an independent review. Record: `missions/2026-12-03-app-control-plane-138a/councils/001-panel-review-of-spec-138a.md`, named in the comment on `reviewed_by` (the lint refuses a non-independent Panel inside the list). All three seats: PROCEED-WITH-CHANGES; Option A, the cuts and the estimate hold. The operator confirmed the two revisions of earlier decisions ("1: confirm both") and took the strategist's keep-eight-slices route over the architect's A1b split ("2: merge as-is"). Applied:

- **OD-4 and §3 item 3** reworded to GOVERNANCE §5.4: remote-desktop, screen-share and SSH-console answers are off-machine by the charter, undetectable, a stated limit under §5.13 (red-team F1).
- **OD-1** gated on 137 S3: the carrier sandbox denies `<home>/app/**` and the app socket (a stated requirement on 137 S3, header); until AC-6 passes under that profile, terminal pairing gives `read` and `request` (red-team F2; §2.1 item 1, AC-2, AC-6).
- **Grant order:** A1 adds both grant names, `control` empty until C1 (§2.1 item 7).
- **Routing:** `answer` and `control` get their own dispatch that skips only the rate tally, keeping the per-call grant re-read and `app.request`; a revoke-between-two-calls test; `app.daemon_stop` in `server.rs` `dispatch_builtin`; file lists fixed (§2.1 item 6, §4, AC-2, AC-15).
- **The webview boundary** restated to match the shipped live links in `Rich.tsx`; AC-5 covers the Encyclopedia, DocView, Memory and Mermaid paths; commands from the card component's path only; a per-card nonce is optional (P2) (§2.2 item 7, AC-5).
- **AC-4:** `allow_similar` and `allow_session` only where the console offers them (Amber).
- **L1:** a Dock badge and a window-title count, numbers only (§2.4 item 4, AC-16; about 1-2 h).
- **`--stats` (AC-14)** moved from A1 into C1; the `key.json` export exclusion stays in A1; still eight slices (§2.7, §4).
- **D1** names the 136 S2 outputs it changes (the AC-20(a) test, the F4 list); `app.task_submit` needs the seat from its first release; re-estimated when 136 S2 merges; `136-A1` is merged (#961) (§2.5, §4).
- **W1** passes `--workspace=<name>` (§2.6, AC-13).
- **§2.7** gains a forecast and a tripwire, a live Red-card check after Cut 1 (A2's tracker row), and says D and W may lag (§2.7 items 4-6).

**Red-team re-read 2026-12-03 (Claude seat):** points 1-3 confirmed; F1-F5 applied (F1 `app.daemon_stop` re-reads grants and writes `app.request` before `daemon.shutdown`, §2.1 item 6, AC-2, AC-15; F2 named call sites with a static test, AC-5; F3 the Live row allows `delphi app grant` until 137 S3 merges, §7; F4 the pairing default changes in code, and gives `read` and `request` where the carrier sandbox is off, §2.1 item 1, AC-2; F5 Mermaid `securityLevel: 'strict'`, AC-5).

## 12. Amendment 138a-A1: the window may start a drag of itself (2026-12-11)

**Status: approved** by the operator on 2026-12-11 (verbatim: "138a-A1 is approved as is 153"), after the cross-family read of §12.10; OD-1 and OD-2 as recommended (§12.9). Asked for by the operator on 2026-12-11 in a host session; written by an `architect` host subagent of the orchestrator's session. Under the operator's review rule of 2026-12-11 (draft spec 153, PR #1117) it needed a cross-family `red-team` read before approval; that read is recorded in §12.10 and folded in. It adds one framework permission to the `main` window and nothing else: no daemon method, no grant in `app_grants.toml`, no gate.

### 12.1 Why

Spec 151 §2.1 item 1 asks for one unified 52px title bar. With the system's title bar above it the app shows two bars; with the system's bar hidden (`titleBarStyle: "Overlay"`, `hiddenTitle: true`) the page covers it and the window cannot be moved, because a drag of the page's own bar must call the framework's `start_dragging` command, which `capabilities/default.json` does not grant (AC-5 asserts exactly `["core:event:default"]`, `app/src-tauri/src/answer.rs:421`). The operator, 2026-12-11, verbatim: "does 2 give me the look from our mock-ups exactly where 1 falls back to a standard system window chrome? if so, give me 2." Option 2 was "Amend 138a for drag: grant exactly core:window:allow-start-dragging"; the orchestrator answered that both look the same when they work and the grant is the proven path, so the grant was chosen.

### 12.2 The grant and its effect

1. **One permission joins the `main` window's capability:** `core:window:allow-start-dragging`. `permissions` becomes exactly `["core:event:default", "core:window:allow-start-dragging"]`, in that order; `windows` stays `["main"]`; no `webviews`, `remote` or `platforms` key. `capabilities/default.json` stays the only file in `app/src-tauri/capabilities/`, and `tauri.conf.json` declares no inline capability (`app.security.capabilities` absent), since the framework loads every file in that folder and every inline entry (`tauri-utils-2.10.2/src/config.rs:3100-3113`).
2. **What it permits (Tauri 2.12.5).** The one command `plugin:window|start_dragging` (`tauri-2.12.5/src/window/plugin.rs:165`, `:336`; the permission is "Enables the start_dragging command without any pre-configured scope", `permissions/window/autogenerated/reference.md:1920-1925`). It asks the system to begin moving the window with the mouse button already held; it creates, closes, resizes, focuses or hides no window, reads nothing, and sends nothing to the bridge or the daemon. Its optional `label` argument can name only `main`, the one window the app declares (AC-5's test).
3. **Not granted: `core:window:allow-internal-toggle-maximize`.** The framework's drag script (`src/window/scripts/drag.js:89-127`) also sends `internal_toggle_maximize` on a double click of a drag region: at `mousedown` with `detail === 2` on Linux and Windows (`:83`, `:103`), at `mouseup` on macOS (`:110-127`). The call is not caught, so a refusal would surface as an unhandled rejection. The title bar therefore stops the propagation of `mousedown` and `mouseup` events with `detail >= 2`, so the document-level script never sends it; a double click on the bar does nothing, where a native bar would zoom. Excluded so the grant is exactly what the operator chose; OD-1 offers it (and then the handler goes).
4. **The window.** `tauri.conf.json`'s `main` window gains `"titleBarStyle": "Overlay"` and `"hiddenTitle": true` (macOS only; Linux and Windows keep their system bar, so two bars there, accepted). `main_window` (`app/src-tauri/src/lib.rs:688-697`) builds from that entry and keeps its navigation guard.
5. **The drag region.** Only the app's title bar header (`<header className="titlebar">` in `App.tsx`, spec 151 S1-fix) carries `data-tauri-drag-region="deep"`. Its buttons, the switcher and the toggle stay clickable, including a click on an icon or label inside them: the script walks `composedPath()` from the target upward (not `closest()`), skips non-HTML nodes such as an SVG icon (`drag.js:51-53`), and stops with no drag at the first interactive element without the attribute (`:57-58`, the tags and roles at `:12-40`). On macOS the bar's left padding grows to about 78px so the native traffic lights do not cover the role dots; the page tells macOS by `navigator.userAgent`, with no new command.
6. **A move re-arms the answer buttons.** A window dragged against a screen edge stops while the pointer goes on, so after the release a card's Allow can sit under the pointer. Both card views already re-arm on `resize`, `focus` and `visibilitychange` (`app/src/screens/Card.tsx:245-252` and `:456-463`: `guard.moved()` and a new nonce through `guardRearm`, §2.2 item 3). They also re-arm on (a) `pointerdown` on the title bar's drag region (the start of every drag) and (b) the framework's `tauri://move` event, which Tauri emits to the window on every move (`tauri-2.12.5/src/manager/window.rs:27`, `:176`) and which the page may listen to under `core:event:default` (`allow-listen`). No new permission.

### 12.3 Markup from text not typed by the operator

The drag script listens on the whole document (`drag.js:78`), so any element carrying `data-tauri-drag-region` starts a drag. A page script or injected markup could therefore only move the window while the mouse is held (and item 6 re-arms the cards): no answer, no control, no daemon call. Even so, the attribute is required to come only from the app's own code:

1. **Markdown cannot carry it.** `Rich.tsx` turns text into data and builds React elements from it; raw HTML is shown as text (spec 111 §2 item 5; AC-5). No attribute of the source reaches the DOM.
2. **Mermaid is drawn as `<img src="data:…">`** (`Rich.tsx:179`), whose SVG is not part of the page's DOM. But `cleanSvg` (`app/src/diagram.ts:99-132`) keeps any attribute that is neither an `on*` handler nor an address, so a `data-tauri-drag-region` in a diagram's HTML label survives the clean. Required: `cleanSvg` drops every attribute whose name starts with `data-tauri-`, compared ASCII case-insensitively, with a test.
3. **A static test** searches `app/src` case-insensitively for `data-tauri-drag-region`, `tauriDragRegion` and `start_dragging` and fails on any place but the title bar.

### 12.4 AC-5, reworded (the capability clause only)

"... `app/src-tauri/capabilities/` holds only `default.json`, `tauri.conf.json` declares no inline capability, and `default.json` exposes the answer and control commands to the `main` window only and grants exactly two framework permissions, `core:event:default` and `core:window:allow-start-dragging`, in that order; `data-tauri-drag-region` appears in `app/src` only on the title bar, `cleanSvg` removes every `data-tauri-*` attribute in any case, a double click on the title bar sends no `internal_toggle_maximize`, and a window move re-arms the answer buttons; ..." The rest of AC-5 is unchanged.

### 12.5 Tests

- `answer.rs::spec_138a_ac_5_answer_and_control_commands_reach_the_main_window_only`: the assertion at line 421 becomes the exact two-item list above (a third permission, a reordering or a missing one fails); it also lists `capabilities/` (only `default.json`) and checks `app.security.capabilities` is absent.
- New `answer.rs::spec_138a_a1_the_main_window_has_an_overlay_title_bar`: `titleBarStyle` is `Overlay` and `hiddenTitle` is `true` on `main`.
- New `app/test/drag-region.test.ts`: `spec 138a-A1 only the title bar is a drag region` (static, case-insensitive, item 3 of §12.3); `spec 138a-A1 a click on a title-bar button, its svg or its span starts no drag` and `spec 138a-A1 a double click on the title bar sends no toggle_maximize` (the framework's `drag.js`, loaded with a stub `__TAURI_INTERNALS__.invoke` that records calls).
- `app/test/rich.test.ts::spec 138a-A1 cleanSvg drops data-tauri attributes in any case`.
- `app/test/card.test.ts::spec 138a-A1 a window move or a title-bar pointerdown re-arms the answer buttons` (both card views; a stub `tauri://move` event).
- `default.json`'s `description` names the one window command it grants and why.

### 12.6 Slice

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on |
| :-- | :-- | :-- | --: | --: | :-- |
| T1 | AC-5 (as reworded) | `app/src-tauri/capabilities/default.json`, `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/answer.rs`, `app/src/App.tsx` (the attribute, the double-click stop), `app/src/theme.css` (the macOS inset), `app/src/diagram.ts`, `app/src/screens/Card.tsx` (the move re-arm), `app/test/drag-region.test.ts` (new), `app/test/rich.test.ts`, `app/test/card.test.ts`, tracker | 120-180 | 3-5 | this amendment approved; spec 151 S1-fix (#1119) merged, which builds the title bar |

The consumer is spec 151's S1-fix follow-up: the title bar it builds becomes the window's only bar. A manual check on macOS records in T1's tracker row that the window moves by its bar, that the bar's buttons still click, that a double click does nothing and that the traffic lights sit clear of the dots.

### 12.7 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Keep two bars | system title bar plus the app's 52px bar | not spec 151 §2.1 item 1's look; the operator chose against it |
| Native movable-by-background | set `NSWindow.movableByWindowBackground` from Rust, no permission | unproven over WKWebView, which takes the mouse events itself; would move the window from any empty area, not the bar only |
| A bridge command of the app's own that calls `start_dragging` | same effect, through the app's commands | the same power under a new name, plus code to keep; the framework permission is smaller and listed in one file |

Simpler alternative considered: keeping two bars; rejected above.

### 12.8 Gate path

`merge-gates.toml` lists no path under `app/`: `app/src-tauri/capabilities/**` and `app/src-tauri/tauri.conf.json` are **not** gate-changing, so T1 merges on the operator's words in chat. OD-2 asks whether they should be.

### 12.9 Decisions for the operator

- **OD-1: double click to zoom.** Grant `core:window:allow-internal-toggle-maximize` too, so a double click on the bar zooms as a native bar does (it only maximizes or restores `main` if resizable, `plugin.rs:220-232`)? Recommendation: no, as the operator's words say "exactly"; revisit if the missing zoom is noticed.
- **OD-2: the window's permissions as gate paths.** Add both `app/src-tauri/capabilities/**` and `app/src-tauri/tauri.conf.json` (which holds the content security policy, the windows and any inline capability) to `merge-gates.toml`? Recommendation: yes, in its own gate-changing pull request at a terminal, not in T1.

**OD-1 to OD-2 answered by the operator, 2026-12-11** (verbatim: "138a-A1 is approved as is 153"): as recommended. OD-1: no zoom grant. OD-2: yes, in its own gate-changing pull request at a terminal.

### 12.10 Review of 2026-12-11

A cross-family read by `ask_family`: model gemini-4-argon, in the `strategist` seat (as `ask_family` seats always are), asked the `red-team` questions; verdict **changes**. No committed record (`specs/153` slice R1). All six findings adopted:

1. (P1) The allow-list could be bypassed by a second capability file or an inline one: AC-5 and its test now cover both (§12.2 item 1, §12.4, §12.5).
2. (P1) OD-2 now names `tauri.conf.json` beside `capabilities/**` (§12.9).
3. (P1) A drag clamped at a screen edge can leave an armed Allow under the pointer: a move and a title-bar `pointerdown` re-arm the answer buttons, through `tauri://move` under the existing event permission (§12.2 item 6).
4. (P2) `data-tauri-*` stripped in any case; the static test is case-insensitive and also looks for `tauriDragRegion` and `start_dragging` (§12.3).
5. (P2) A click on a title-bar button, its icon or its label starts no drag: the script walks `composedPath()`, not `closest()` (`drag.js:51-58`), and a test checks it (§12.2 item 5, §12.5).
6. (P2) A double click sends no `internal_toggle_maximize` and leaves no rejection: the title bar stops `detail >= 2` events (§12.2 item 3).

## 13. Amendment 138a-A2 (2026-12-13): the app sends turns without the driver seat

**Status: approved** by the operator on 2026-12-13 (PR #1186), in their words: "1186 and 1187 are approved, merge them." A cross-family read of the design (t_0001) is folded in (§13.9); a read of this text was attempted and did not run (a socket timeout), so the approval stands on the operator's words. OD-A2-1 to OD-A2-3 were answered by the operator later the same day (§13.11). Asked for by the operator on 2026-12-13 in a live review of the app with the architect, in the host session that holds the operator's turn; written there by the architect. Spec 138a keeps its approval, and so does §12. Under `specs/153` it needs a cross-family `red-team` read before approval: a first read of the design (t_0001) is folded in (§13.9); a read of this text is still owed. The operator's words, verbatim:

1. "the general feedback is that the "drive/release" and general overall connectivity introduces a lot of friction and not a lot of gain. there's no app cache so content renders slowly, a user generally wouldn't think that when they have a half dozen sessions or threads in claude code all talking to delphi that they'd need exclusivity because they're suddenly working in an app."
2. On the composer: "i'd move it to the @-mention functionality with autocomplete and remove the "to" field entirely, consistent with apps like slack or even group chat in imessages"; "default to [the orchestrator] unless you can detect a reply in context" (the theme name replaced by the role, REV-ARCH-05); "i don't think we need a recipient chip. if there's no explicit recipient and no obvious reply it should go to the orchestrator, who can re-route if necessary"; "look at embedding it in the binary so it runs as code, similar to the embedding model."
3. On engagement: "once a chat is sent we first figure out what agent it's being sent to. [...] after the agent is chosen wait a random amount from 300ms to 1800ms then open a reply from the agent we're talking to with 3 pulsing dots [...] if the agent is still working after 30 seconds, complete the message with a one line summary of the work in progress and immediately add a second reply with the 3 dots again that will accept the full answer when it's ready. basically trying to show engagement and emulate human communication styles without lying or overly personifying things"; on timers: "i'm not opposed to utility timers just not trying to schedule llm activity".

**Amends:** §2.1's table (`app.seat_release` leaves `control`), §2.5 (replaced by §13.2 to §13.5), AC-10, AC-11 and AC-12 (reworded in §13.7), spec 136 §3.7 item 3 and 136-A1 F3 and AC-20(a) as 138a amended them (restored: the app never drives; spec 136's own amendment, `specs/136` §13, says the same from its side), and `specs/138b` §2.2 P2, P3, P6 and §18.2 P9 where they say "needs the seat" (they no longer do; §13.2 item 3).
**Not here:** ratification in the app (the operator's rule of 2026-12-13, "ratification should happen in the app too once trust is established") goes to an amendment of `specs/138b`, which owns Settings and curation (§10 here), with a charter amendment to GOVERNANCE §5.7. This section only removes the seat.

### 13.1 Why

Spec 136 §3.2 item 12 says the driver seat is coordination, not a security boundary. §2.5 nevertheless made the app contend for it: the composer said "Sending a turn claims the driver seat for this app", offered "Drive here", "Release the seat" and "Take over", and screens of 138b refused to start a Council or a research run until the operator pressed "Drive here" in the Work view (`app/src/screens/Council.tsx:63`, `Missions.tsx:29`). Host sessions (`delphi mcp`) never needed a seat and run side by side today. An operator with several host sessions open meets an exclusivity the rest of Delphi does not have, for no protection: whatever the seat blocks, the operator's other clients already do.

### 13.2 The daemon (slice D3)

1. **The app never drives.** An `app.hello` carrying `driver` or `take` is refused `driver_not_allowed` for every key, `control` included (136-A1 F3 as first written; §2.5 D1 item 2's change to it is withdrawn). `app.seat_release` is removed from `CONTROL_METHODS`, `app_grants.toml` and `GRANTS`, and refused on the app socket as an unknown method. A console keeps the seat against other consoles, unchanged (`specs/136` §13).
2. **`app.task_submit {mission, prompt, expected_seq, turn_id, target?}`** needs the `control` grant and no seat. It leaves `seat::SEAT_ONLY` and `seat::FENCED`. Its order is the mission's own:
   - The daemon keeps, per mission, an **app turn sequence** (`app_seq`, starting at 0, persisted in the mission's state, so a restart keeps it) and the set of `turn_id`s it has committed for that mission.
   - The submit commits under an **exclusive per-mission lock** (never the seat's shared read guard of 136-A1 F2): a `turn_id` already committed returns the earlier answer unchanged (a retry after a lost reply is idempotent); otherwise the turn commits only when `expected_seq` equals `app_seq`, which then rises by one; a mismatch is refused `thread_seq_mismatch {current_seq}` and the app redraws before the operator sends again.
   - `turn_id` is 16 random bytes made by the app per send; `mission` must name an open mission of the attached workspace (the daemon makes missions; the app never names a new one).
   - Different missions, consoles and host sessions run side by side as host sessions do today. A console holding the seat never refuses the app, and the app never makes a console use `--take`.
   - The checks of §2.5 D1 item 5 stay: an interactive role, not quarantined, 1 to 20,000 characters, the operator's typed text only, with console-prompt provenance. Each submitted turn is its own task (its own `task_id`, its own transcript, its own worktree under `.delphi/worktrees/<task-id>/` for the builder, GOVERNANCE §5.1); a follow-up turn's span takes the lowest taint of the thread history it is given, never a fresh one (GOVERNANCE §4.3).
3. **The other app methods that needed the seat no longer do:** `app.council_start`, `app.council_follow`, `app.digest_review`, `app.handoff_resume`, `app.session_new`, `app.mission_open`, `app.recovery_resume`, `app.research_ask` and `app.research_continue` leave `SEAT_ONLY` and `FENCED` and keep every other check their own sections give them (hash binding, grants, the token confirm). `app.session_new` and `app.mission_open` change what *the app* works in, never what a console works in.
4. **Events.** `turn.accepted {mission, task_id, turn_id, seq, by}` when the submit commits, and `turn.routed {mission, task_id, role, how}` once the target is known, with `how` one of `mention`, `inferred`, `default`. Neither carries prompt text; both go to the console and app sockets only, never to the relay or the narrator. An attached console prints `turn.accepted` as one line (`app sent a turn to <role>`), so a turn sent from the app is never invisible to a console that is driving.
5. **Cancel by thread.** `app.task_cancel` also takes `{mission}`, cancelling that mission's running tasks only; `{task_id}` and `{all: true}` stay (§2.3).

### 13.3 Who a turn goes to (slices D3 and D5)

1. **A mention.** `@<name>` (the theme's display name) or `@<role>` names one interactive role when it stands at the start of the text or after whitespace, is not inside inline or fenced code, and is not followed by `/`, `.`, `@` or a word character (so a path, an email address or a package scope is not a mention). More than one distinct role mentioned: the target is the `orchestrator`.
2. **Otherwise, reply inference** (D5), when the mission has a previous reply:
   - **Candidates** are the authors of the last eight messages of the mission's chat, kept only when the role is interactive and not quarantined at the moment of the submit. A role that changes things (today `builder`; the list is in code, `REACH_ROLES`) is a candidate only when it wrote the message immediately before the operator's turn.
   - **A short reply answers the latest message.** When the operator's text is five words or fewer, or opens with a reply word from a fixed list in code (`yes`, `no`, `ok`, `go`, `do it`, `option`, a number, and their kin), the target is the author of the latest candidate message. This is the common case and needs no model.
   - **Otherwise the model breaks ties**, in the daemon, in the binary, with no network and no tokens, **outside** the per-mission lock, with a 300 ms budget: it scores the operator's new text against each candidate message (each cut to 512 tokens). Its scores are comparable only within one call, so the rule is a **margin**, not a fixed score: the top author is the target when its score leads the next author's by at least the margin X4 sets. Below the margin, on a timeout or with no candidate, the target is the `orchestrator`.
   - **The model.** Spike X4's reading (2026-12-13, code only, nothing run) found the shipped reranker, `cross-encoder/ms-marco-MiniLM-L12-v2` (int8, 34.6 MB, candle, already loaded by the daemon when the knowledge base attaches, about 0.3 to 0.5 s for eight short pairs on an M1), scores topic overlap, not reply structure, and that its training data's terms are research-use only (`specs/004` records this for its existing use). X4's measured part runs before D5: 100 to 200 labelled operator turns from mission event logs, scored for "always orchestrator", "latest agent", the short-reply rule alone, and the rule plus the reranker, reported separately for short and long turns. D5 ships the model step only if it beats the rule alone; otherwise D5 is the rule alone, and a different small model needs its own amendment.
   - Its only output is a choice among the candidates or `orchestrator`. It never changes text, grants, taint or tier.
3. **Otherwise the orchestrator**, who may re-route as it does today.
4. **Nothing on screen says where a turn went** (operator, 2026-12-13): the reply's badge does. `turn.routed`'s `how` is in the event log for audits.

### 13.4 Showing that the turn was taken (slice D4)

1. Under the operator's bubble, **"Delivered"** once `turn.accepted` arrives.
2. On `turn.routed`, the app waits a random 300 to 1,800 ms, then opens a small reply bubble under the target's badge holding three dots that pulse in turn. Its accessible label is "<name> is working" (working, not typing). Under `prefers-reduced-motion`, `DELPHI_REDUCE_MOTION=1` or `NO_COLOR`, the dots are a static "•••" and there is no delay.
3. **At 30 seconds** without an answer, the bubble is completed with one line built in code from the task's own step events (for example "Reading specs/138a and Work.tsx; 4 tool calls so far"), never by a model and never from agent-written prose; the line is inert text (AC-5). A second bubble with dots opens at once and will hold the answer. From then on that same line updates in place every 30 seconds; past five minutes it adds "see Work view".
4. The answer replaces the dots. An approval card raised by the task shows at once, whatever delay is pending.
5. **Timers.** These are presentation timers. The operator's rule, as narrowed on 2026-12-13: the app never uses a timer to schedule work (a model call, a task, agent activity); presentation and utility timers are allowed. §2.4 item 6's refresh while hidden is a utility timer and stands.

### 13.5 The app (slice D4)

1. **The composer has no "To" field.** Typing `@` opens an autocomplete of the interactive roles: badge, display name and role, filtered as the operator types. Removed: "Drive here", "Release the seat", "Take over", the seat footer, the seat-lost state, and every refusal text that sends the operator to "Drive here" (`Council.tsx`, `Missions.tsx`).
2. The app sends `expected_seq` from the last `turn.accepted` it drew for the mission; on `thread_seq_mismatch` it redraws the thread and keeps the operator's text in the composer, unsent.
3. Each app process makes its own `turn_id`s; two windows or processes on one key are two senders, ordered by the mission lock (AC-17).

### 13.6 What it may never do (added to §3)

1. Infer a target from agent-written text that is not one of the candidate messages, or let inference choose a role outside the candidates of §13.3 item 2.
2. Put prompt text in `turn.*` events, `app.request`, the relay or the narrator.
3. Hold, claim, take or free a console's seat.

### 13.7 Acceptance criteria

AC-10, AC-11 and AC-12 are reworded, and AC-17 to AC-20 are added:

10. **AC-10 (no seat in the app):** `app.hello` with `driver` or `take` is refused `driver_not_allowed` for every key, `control` included; `app.seat_release` is refused as unknown; with a console holding the seat, `app.task_submit` and every method of §13.2 item 3 succeed; spec 136 AC-19's console race test still passes.
11. **AC-11 (send a turn):** `app.task_submit` starts the same task as the console's `task.submit`, with the same checks and `by: app:<key name>`; it takes only `mission`, `prompt`, `expected_seq`, `turn_id` and `target`; an unknown or closed mission is refused.
12. **AC-12 (nothing else):** with `control`, the app socket refuses `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, `approval.resolve`, `task.submit`, every `APP_ADMIN_METHODS` entry and `auth.issue` (until the 138b ratification amendment adds a grant for some of them).
17. **AC-17 (order):** a 100-iteration race of two app connections on one key submitting to one mission with the same `expected_seq` commits exactly one and refuses the other `thread_seq_mismatch`; a repeated `turn_id` returns the first answer and starts nothing; after a daemon restart `app_seq` continues; submits to two missions and a console turn run at once, each in its own task and transcript, and two builder turns get two worktrees.
18. **AC-18 (mentions):** fixtures route the orchestrator's display name in lower and title case (`@<name>`, `@<Name>,`) and `@orchestrator` to the orchestrator; `ops@builder.dev`, `@project/delphi/specs/x.md`, `` `@builder` `` and `@architect/cli` are not mentions; two distinct mentions route to the orchestrator.
19. **AC-19 (inference):** the target is always a candidate or the orchestrator; a quarantined or non-interactive author is never chosen; `builder` is chosen only when it wrote the immediately preceding message; a short reply goes to the latest candidate's author; a timeout, an empty mission or a lead below the margin gives the orchestrator; scoring holds no lock (a test submits to the mission while scoring is stalled); a follow-up turn in a thread holding `external_untrusted` text runs at that taint.
20. **AC-20 (engagement):** `turn.accepted` and `turn.routed` reach no relay or narrator socket and carry no prompt text; the 30-second line is built only from step events and passes AC-5's inert-text fixtures; an `approval.requested` shows at once during a pending delay; under reduce motion there is no delay and no animation (AC-9).

### 13.8 Slices and effort

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on |
| :-- | :-- | :-- | --: | --: | :-- |
| X4 | (spike) | this section (results); a test-only harness under `crates/delphi-engine/` scoring 100-200 labelled turns from mission event logs (`embed.rs`'s `Reranker::score`) | (docs) | 3-5 | none |
| D3 | AC-10, AC-11, AC-12, AC-17, AC-18, AC-20 (daemon) | `crates/delphi-core/src/seat.rs` (lists), `server.rs` (refusal, remove `app.seat_release`, the per-mission lock), `app_keys.rs`, `app_grants.toml`, `crates/delphi-engine/src/service.rs` (`app_seq`, `turn_id`, events, cancel by mission), the console's event line, tests | 320-420 | 9-12 | none |
| D4 | AC-20 (app), AC-9 | `app/src/screens/Work.tsx` (composer, mentions), `app/src/screens/Activity.tsx` (Delivered, dots, progress line), `Council.tsx`, `Missions.tsx` (refusal texts), `app/src/motion` helpers, `app/src-tauri/src/bridge.rs` (the new submit fields), `app/test/` | 300-380 | 8-10 | D3 |
| D5 | AC-19 | `crates/delphi-engine/src/route_infer.rs` (new: the short-reply rule, and the reranker margin if X4 keeps it), `service.rs`, tests and labelled fixtures | 180-280 | 5-8 | X4, D3 |
| | **Total** | | | **25-35, plus about 1 h for a red-team read of D3's diff** | |

Order: X4 and D3 at once; D4 after D3; D5 after X4 and D3. **Cut A** (D3, D4) removes the seat and the friction at once, with the orchestrator as the default target; D5 adds inference on top.

### 13.9 Review

A cross-family read of the design (not of this text) by `ask_family`, `red-team` seat, model gemini-4-carbon-medium, t_0001, 2026-12-13; verdict **changes**; no committed record. Folded in: the exclusive per-mission lock and `expected_seq`/`turn_id` instead of the seat's shared read guard (P0-1); one task, transcript, taint and worktree per turn, daemon-made missions (P0-2); candidate filtering, the builder rule, anchored mentions, inference outside the lock with a timeout (P1-1); `app.seat_release` removed and app turns shown on a driving console (P1-2); events kept off the relay and narrator, cards cutting through presentation delays, the inert progress line, reduce motion (P1-3); cancel by mission (P2-1). The builder rule was the operator's choice of 2026-12-13 ("Builder only if last speaker").

### 13.10 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Keep the seat, claim it silently | the app claims on send and never shows the seat | still refuses the app while a console drives, still makes a console use `--take`; exclusivity with no protection, hidden instead of removed |
| One seat per client kind | the app and consoles each hold their own seat | two kinds of coordination where none is needed; host sessions already run side by side without one |
| Sticky last responder, no model | every turn without a mention goes to whoever replied last | misroutes a new topic meant for the orchestrator; kept for short replies only (§13.3 item 2), where X4 found it is the strongest signal |

Simpler alternative considered: sticky last responder, above; kept for short replies.

### 13.11 Decisions for the operator

Answered by the operator on 2026-12-13, in their words: "follow your recommendation for #2". Each recommendation below is therefore the decision.

- **OD-A2-1: the margin, the short-reply list and the eight-message window.** Decided: X4 sets all three from its labelled turns, and they are written here before D5.
  **Answered 2026-12-14 by the operator** ("agree with the D5 values."), from the X4 eval (`missions/2026-12-03-app-control-plane-138a/x4-reply-inference-eval.md`, 46 labelled turns):
  - D5 uses the short-reply rule alone: a turn of 5 words or fewer goes to the latest agent within a window of 8 messages.
  - The reranker is not used to break ties: no gain was shown (rule alone 36/46; rule + reranker at best 37/46; always-orchestrator 38/46).
  - Re-measure once the app has real chat turns (100-200 labelled).
  - D5 must also: test short turns that are not replies (a new 4-word question; a 3-word ratify command), and trim the operator's turn as well as the candidate messages before any reranker call (the tokenizer refuses an over-long turn).
- **OD-A2-2: `REACH_ROLES`.** Decided: `builder` only today; any role whose manifest gains a write scope outside `missions/**` joins it in the same pull request.
- **OD-A2-3: the reranker's licence.** Its training data (MS MARCO) is research-use only; it already ships for knowledge search. Decided: the question is recorded for the knowledge-search owners, and D5 does not widen the reranker's use unless X4 shows a clear gain.

### 13.12 Gate path

`crates/delphi-core/src/seat.rs`, `server.rs` and the app are not listed in `merge-gates.toml`; D3 to D5 merge on the operator's words in chat.

## 14. Amendment 138a-A3 (2026-12-13): the app cache

**Status: approved** by the operator on 2026-12-13 (PR #1186), in their words: "1186 and 1187 are approved, merge them." The design's cross-family read (t_0003) is folded in (§14.6); a read of this text was attempted and did not run, so the approval stands on the operator's words. Asked for by the operator on 2026-12-13 in the same review ("there's no app cache so content renders slowly"); written by the architect in the host session that holds the operator's turn. The operator's decisions, verbatim: on whether private reads may be cached on disk, "i like your approach to private notes too. accepted", where the approach was: private bodies and titles in memory only; public rows and placeholders on disk. A cross-family read of the design (t_0003) is folded in (§14.6); a read of this text is still owed.

### 14.1 Why

Every screen waits on the daemon ("Waiting for the daemon's state.", `app/src/screens/Activity.tsx:75`, `Decisions.tsx:92`, `Work.tsx:249`) while the title row already says "daemon connected", and the composer shows "no interactive role" until the role list arrives. An app the operator opens many times a day should show its last state at once.

### 14.2 Design (slices K1, K2)

1. **Where.** One cache per workspace and per paired key, in the app's own data folder (`~/Library/Application Support/<app id>/cache/<workspace id>/`, the platform's equivalent on Linux), as one SQLite file opened with `secure_delete` on, checkpointed and truncated after every wipe. The folder carries the platform's "exclude from backup" mark and a `.noindex` suffix; the WebView keeps no disk cache for daemon views.
2. **What goes on disk.** Every row the app has read, in full, **unless it is private**. A row is private when it is labelled `private`, carries the `personal`, `confidential` or `text_held` trait, or was written by a task or session holding the private-read mark (`specs/103` §4.1). For a private row only an opaque id (a hash of the daemon's id with a per-cache salt), its kind, its time and its author role go to disk; its body and its **title** stay in memory for the life of the app process (operator, 2026-12-13: not cleared on lock or idle).
3. **Wipes.** The cache folder of a workspace is deleted on unpair, on key rotation and when the workspace is removed. The daemon serves a **forget epoch** (a counter it raises on every forget, redaction, retention cut or change of a row to private) in `observe.state`; when the cached epoch is behind, the app wipes that workspace's cache before drawing anything and rebuilds it from the daemon.
4. **At start.** Each screen draws from the cache at once; a private row shows as "Private: loads when connected". The app then refreshes and replaces what changed. Staleness shows only in the connection popover ("Updating…"), never as a page-level wait.
5. **A view, never a source.** No answer, ratification, submit or other act is sent from cached content: every act carries the daemon's current hash for what it acts on (138b §2.1 item 6, "bind what was shown"), so an act on a stale cached row is refused and the row is redrawn.

### 14.3 Authority

The daemon's store stays the one governed copy: forget, redaction, retention and `delphi debug bundle` reach it. The cache adds no reader of private text (it holds none on disk) and no egress: it is read only by the app's own views.

### 14.4 Acceptance criteria

21. **AC-21 (no private on disk):** after a session that read private, `personal`, `confidential`, `text_held` and private-read-task rows, a byte scan of the cache folder (the SQLite file, its `-wal`, and the WebView's data folder) finds none of their titles, bodies or daemon ids.
22. **AC-22 (cold start):** with the daemon unreachable, every screen draws from the cache, with private rows as placeholders, and no page shows "Waiting for the daemon's state."
23. **AC-23 (forget):** a row forgotten, redacted or made private while the app was closed is absent from the screen on the next start, before the first refresh completes; a byte scan then finds none of it.
24. **AC-24-A3 (stale act):** an act on a cached row whose daemon hash has changed is refused and the row redrawn.
25. **AC-25 (wipe):** unpair, key rotation and workspace removal each leave no cache folder for that workspace.

### 14.5 Slices and effort

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on |
| :-- | :-- | :-- | --: | --: | :-- |
| K1 | AC-23 (daemon side) | `crates/delphi-engine/src/service.rs` (the forget epoch in `observe.state`, raised by forget, redaction, retention and relabel), each row's private flag as the daemon computes it, tests | 120-180 | 3-5 | none |
| K2 | AC-21, AC-22, AC-23, AC-24-A3, AC-25 | `app/src-tauri/src/cache.rs` (new), `bridge.rs`, `app/src/view.ts` and the screens' first draw, `app/test/` and a Rust byte-scan test | 350-450 | 10-14 | K1 |
| | **Total** | | | **13-19** | |

### 14.6 Review

A cross-family read of the design by `ask_family`, `red-team` seat, model gemini-4-carbon-medium, t_0003, 2026-12-13; verdict **changes**; no committed record. Folded in: private covers private-read tasks and the `personal`, `confidential` and `text_held` traits, opaque ids on disk (P0-4); secure delete, WAL truncation, no WebView disk cache, the forget epoch (P1-5); the byte-scan criteria (P1-8). Not taken: clearing private bodies on lock or idle (P2-9), declined by the operator; encrypting the cache with a keychain key, because nothing private is on disk to protect and the unsigned app's keychain access is not settled (spec 120 §12).

### 14.7 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Memory only | no disk cache | the cold start stays blank, the operator's complaint |
| Everything on disk, encrypted | private rows too, under a key | a second copy forget and redaction must chase; the key's storage for an unsigned app is unsettled |

Simpler alternative considered: memory only; rejected above.

### 14.8 Erratum 138a-E2 (2026-12-14): §13 and §14 as built

**Status: approved** by the operator on 2026-12-14 (PR #1214), in their words: "1214 and 1215 are approved as erratta specs", recorded by the architect in the host session that holds the operator's turn (135 §20.3). Written by the architect on 2026-12-14 from what the builds of D3, D4, K1, K2 and three fixes (the per-mission task ids #1204, the approval broker #1208 and the turn label #1210) found, revised after a cross-family `red-team` read of the first draft (t_0013, Gemini, verdict *changes*). An erratum corrects wording and records decisions; it does not lower an acceptance criterion. Where the code falls short of a criterion, the item below is an **open deviation**: the criterion stands as written, stays unmet, and a fix is owed (listed at the end). Nothing here grants an act or a reader that §13 and §14 do not.

**Corrections and decisions (§13, sending turns):**

1. **§13.12, gate path.** D3 changed `crates/delphi/tests/app_grants.toml` (it removed `app.seat_release` from the `control` grant), which `merge-gates.toml` lists, so D3 was merged at the operator's terminal. §13.12 reads: a slice that changes a grant carries `app_grants.toml` with its code and is merged at the operator's terminal; D4 and D5 change no grant and merge on the operator's words in chat.
2. **§13.2 item 4 and §13.3, `target`, mentions and `how`.** An explicit `target` wins over any `@` in the text, and the turn is reported `how: "mention"`. With no `target`, one distinct role named gives that role with `how: "mention"`; two or more distinct roles named give the `orchestrator`, also with `how: "mention"`. `default` means nothing was named and no inference ran. `inferred` appears only once D5 ships.
3. **§13.2 item 2, an open mission.** A mission id is 1 to 64 characters of lowercase letters, digits and `-`, not starting with `-` (so it holds no path separator and no `..`). The mission is open when its folder exists under the workspace's `local/sessions/` (or the older `local/missions/`), or it is the daemon's default mission; an id beginning `host-` (a host session's) is refused `NOT_FOUND`, and a mission held under `specs/058` §23.2 is refused `FORBIDDEN` with the hold's line.
4. **§13.2 item 4, the console line.** `turn.accepted` carries no role, so an attached console prints `app sent a turn to <role>` once both `turn.accepted` and `turn.routed` for the turn have arrived.
5. **§13.5 item 2, `expected_seq`.** `turn.accepted.seq` is the mission's `app_seq` after the commit, which is the next turn's `expected_seq`. The app reads the mission's current `app_seq` from `observe.state` when it draws a thread, and after that from the last `turn.accepted` it drew.
6. **§13.3 item 4, every turn.** No turn shows where it went, whoever sent it: a host handoff, a timer turn or a delegation shows its sender only, as the operator's own turn shows "You" (#1210). The reply's badge says who answered.
7. **AC-17, the approval broker** (`crates/delphi-engine/src/approval.rs`). The broker's grants, "allow similar" grants, degraded marks and pending cards are keyed by (mission, task). A call whose mission or task id is empty or only whitespace gets no automatic approval (no mode, grant or session grant applies; `need` answers "ask") and the card it would raise is denied at once with `NO_MISSION`, never raised; `Engine::ask` records nothing for it. When a task ends, the broker records that it ended, deletes the task's "allow similar" grants and degraded mark, and denies its pending cards (`TASK_ENDED`); after that the task gets no automatic approval and every new card for it, Red included, is denied `TASK_ENDED`, because every card, of any tier, is raised through the same `request` check. Red cards never pass through `need`, whose tool tiers are Green and Amber only; they are raised by their callers at Red through that check. `build.merge` reopens its ended task to raise its merge cards and ends it again when the merge finishes, whether it succeeds or fails.

**Corrections and decisions (§14, the app cache):**

8. **§14.2 item 4, first draw.** While the bridge is still looking for the daemon, for at most 3 seconds, the window draws nothing from the cache and each page shows "Nothing to show yet." (no wait is shown). If the daemon answers, the app reads `observe.state` and checks its forget epoch before any cached row is drawn; a failed read draws nothing and the window reads again. Only when the daemon is not connected after the wait does the app draw the cache as it is.
9. **§14.2 item 3, the epoch.** The app wipes a workspace's cache whenever the daemon's forget epoch differs from the cached one, ahead or behind, and whenever the daemon serves `null` (a counter it cannot read). Views kept without an epoch are never drawn. The epoch is the sum of two counters (the workspace's `local/forget_epoch.json` and the install's `library/forget_epoch.json`) and carries no id of the store it counts.
10. **§14.2 item 2, which reads are flagged.** For the app's connection only, the daemon flags rows `cache_private` in exactly these reads (`app_cache::FLAGGED_READS`): `observe.state`, `observe.snapshot`, `approval.list`, `session.snapshot`, `app.owed_list` and `usage.get`, and on every row of the encyclopedia's reads. In those six reads, a row the daemon flags private, or any row holding words (a string field other than ids, kinds, times and roles) that carries no flag, is kept on disk as a placeholder; the top level's word fields are dropped unless the daemon names them in `cache_private_keys`. In the encyclopedia's reads, a row with a title or body is kept only when flagged `cache_private: false`. Rows without words are kept as they are. A session holding the private-read mark makes its rows private, task-less ones included (this hides more than strictly needed, by choice).

**Open deviations (the criterion stands, unmet, fix owed):**

11. **AC-23 (forget) and §14.2 item 3: three changes do not raise the epoch.** A host recapture that replaces a captured source, a research record made private after capture, and `evict_pages` change or hide rows without raising the forget epoch, so a row changed by one of them can stay in an app's cache. AC-23 is unmet for these three until each raises the epoch.
12. **AC-23 with the daemon unreachable.** When the daemon cannot be reached at start, the app draws the cache without an epoch check (item 8), so a row forgotten while the app was closed and the daemon was down is drawn from the cache until the daemon answers and the wipe runs. AC-23 is unmet in that case.
13. **AC-23 and a reset counter.** Because the epoch carries no store id (item 9), a workspace whose counter files are deleted starts counting again from zero and could reach the exact value an app cached, and then that app's cache is not wiped. AC-23 is unmet in that case.
14. **AC-11, "a closed mission is refused".** The daemon has no step that closes a mission, so no mission is ever closed; only unknown, host and held missions are refused (item 3).
15. **AC-17, the ended-task records.** For the same reason they are never pruned, so they grow by one per ended task for the daemon's life.
16. **AC-17, an aborted merge.** If a `build.merge` is cancelled while its merge runs, the step that ends the task again does not run, so the task stays reopened: its new cards can be raised and approved until the daemon restarts.

**Fixes owed (each a candidate fix pull request):**

- F1. Raise the forget epoch on host recapture, on a research record made private, and in `evict_pages` (item 11).
- F2. Give the epoch a store id (for example, a random id written with the counter) and wipe on a changed id; consider refusing to draw the cache offline once it is older than a set age (items 12, 13).
- F3. A mission-close step that closes a mission, refuses its turns as AC-11 says, and prunes its ended-task records (items 14, 15).
- F4. End the task again on every exit path of `build.merge`, cancellation included (item 16).

Options considered: none; this records the code as merged and what it owes. Simpler alternative considered: leave the text as written; rejected, because builders read the spec and items 1, 2 and 4 were wrong.

### 14.9 Erratum 138a-E3 (2026-12-14): the cache has no offline age limit

**Status: approved** by the operator on 2026-12-14 (PR #1225), in their words: "approve 1225, 1222, and 1220. merge 1225, 1222, and 1220." Recorded by the orchestrator in the host session that holds the operator's turn (135 §20.3). Open decisions stand at their recommendations; the operator gave no other answer. Revised after a cross-family `red-team` read (t_0017, gemini-4-carbon-medium, verdict *changes*). The operator's decision is recorded below. Spec 138a keeps its approval, and so do §12 to §14.8. Its delta read (`specs/153` §3.1) was attempted twice (t_0023, t_0024) and did not run (the agy idle clock; fix in PR #1234), so the approval stands on the operator's words.

The operator's words, 2026-12-14, verbatim, on F2's "consider refusing to draw the cache offline once it is older than a set age": "we don't need to artificially constrain. show what you can."

1. **No age limit.** The app draws its cache when no daemon is running, however old the cache is. No setting, timer or date check is added. AC-22 stands as written.
2. **No daemon, or a slow one.** §14.8 item 8's 3-second wait is replaced by two states the bridge tells apart:
   - **No daemon:** the socket file is absent, or `connect()` fails with "not found" or "refused". The app draws the cache at once.
   - **Connecting:** the socket accepted the connection and `observe.state` has not yet been read. The app draws nothing from the cache ("Nothing to show yet."; the connection popover says "Connecting…"), however long this takes. It draws once `observe.state` has passed through the epoch and store-id check (`app/src-tauri/src/cache.rs:323-356`, before `first_draw`, 386-396). A failed read is retried. A dropped connection goes back to the first state.

   So a daemon that is slow to answer (cold boot, wake from sleep) never shows a forgotten row; only a daemon that is not running does.
3. **AC-23 is scoped by this decision.** An erratum may not lower a criterion (§14.8), so this narrowing is an operator decision, carried here and approved with this text. AC-23 now reads: "a row forgotten, redacted or made private while the app was closed is absent from the screen on the next start **at which the daemon accepts the app's connection**, before the first refresh completes; a byte scan then finds none of it. **With no daemon running at start, the cache is drawn as it is (§14.9).**"
4. **E2 item 12 is closed**, decided by the operator (words above), and F2's age-limit clause is withdrawn. F2's store-id half (item 13) is closed by #1223 (`crates/delphi-engine/src/app_cache.rs:12-15, 92-119`; the app's wipe is at `cache.rs:330-350`).
5. **The remaining risk, stated plainly:**
   a. **Drawn offline.** A row forgotten, redacted or made private while the app was closed is drawn from the cache, words included, at every start with no daemon running, until a daemon accepts the connection and the check wipes the cache. Accepted, not mitigated.
   b. **On disk.** Until then the row also stays on disk, in the cache's SQLite file (a 0700 folder, `secure_delete`, the WAL truncated; `cache.rs:440-473`), however long the app goes without reaching a daemon. A forget at the terminal raises the epoch (`app_cache.rs:16-18`) but does not touch the app's file. Unpairing, or deleting `<app data>/cache/<workspace hash>.noindex`, removes it. Accepted (OD-E3-1).
   c. **"Never on disk" has two limits.** (i) It holds for rows that were private when the app wrote them. A row cached before its session took the private-read mark was written in cleartext. The mark raises the epoch when it is first taken (`crates/delphi-engine/src/private_read.rs:426-427`), so the next connected start wipes the row; with no daemon running it is drawn (5a). (ii) It holds for the flagged reads (`app_cache::FLAGGED_READS`, `app_cache.rs:208`) and the encyclopedia's per-row reads. Every other view (`cache.rs:54-63`: `kb`, `ency:pages.links` and the other `read:` views) is kept in full, except rows the daemon flags `cache_private: true`. Those views rely on their reads serving no private text. For `kb.*` that rests on the index holding no private library source (`private_read.rs:106`). For `memory.*`, `changes.since` and `sources.*` it is not validated (fix F5).
   d. **Prerequisite.** F1 (#1221) raises the epoch on recapture, on a research record made private and in `evict_pages` (`app_cache.rs:42-49`). It is merged.

**Fixes owed:** K3: the bridge tells "no daemon" from "connecting" (item 2): `app/src-tauri/src/bridge.rs`, the first draw, `app/test/`; 60-100 lines, 2-3 h; a chat merge. F5: a test that walks every `Policy::Public` read with a private fixture and finds no private text in what is kept (item 5c(ii)); 1-2 h.

Options considered: an age limit after which the cache is not drawn offline (F2's suggestion), rejected by the operator; the terminal wiping the app's cache folder on a forget (OD-E3-1). Simpler alternative: this one.

## 15. Amendment 138a-A4 (2026-12-14): closing a mission

**Status: approved** by the operator on 2026-12-14 (PR #1225), in their words: "approve 1225, 1222, and 1220. merge 1225, 1222, and 1220." Recorded by the orchestrator in the host session that holds the operator's turn (135 §20.3). Open decisions stand at their recommendations; the operator gave no other answer. Revised after a cross-family `red-team` read (t_0017, gemini-4-carbon-medium, verdict *changes*: 1 P0, 5 P1, 1 P2). Asked for by the operator on 2026-12-14, in their words: "that makes sense yeah. do we not close them out now? we should." Written by the architect from erratum E2's F3 (§14.8 items 14 and 15). Spec 138a keeps its approval, and so do §12 to §14.9. Its delta read (`specs/153` §3.1) was attempted (t_0023, t_0024, t_0025) and did not run, so the approval stands on the operator's words.

**Amends:** AC-11 (now met: a closed mission exists and is refused); AC-17 (the broker gains a closed mark and a watermark, §15.3 item 4); §14.8 items 14 and 15 (closed by this section once built; item 15 only for closed and reopened missions); `specs/138b` §2.2 P3 item 4 (`app.missions_list` gains a real `closed` flag).

### 15.1 What exists today (read at the branch's base, which includes #1218, #1221 and #1223)

- `MissionState` has no open or closed field (`crates/delphi-engine/src/mission.rs:139-171`).
- The mission log's lock is the EventLog's. It is taken in `MissionState::open` (`mission.rs:187`) and held as long as the state lives (`log`, `mission.rs:142`). A second open, in any process, fails with `LogError::Locked` (`mission.rs:759-766`). A daemon holds the lock only for the missions it has loaded and still references.
- `turn_mission` runs before the per-mission turn lock (`app_turns.rs:134-146, 167-169`). Routing and the task start run under that lock (177-181). Reply inference (D5) is not built (`app_turns.rs:8`).
- Every task starts in `Engine::start_task` (`engine.rs:999-1102`), reached from `run_task`, `run_task_with_id`, `run_task_attended`, `run_task_woken` (timers), `run_task_from_handoff` and `run_help_task` (`engine.rs:922-980`). `task.created` is committed at `engine.rs:1095`.
- A timer names its mission (`timers.rs:40`). The ticker starts the task, then marks the timer fired (`timers.rs:4-6`).
- A research run is a workspace job queued under the session `daemonconsole`, not a task of a mission. Its `mission` is only the binding `app.research_running` and `app.research_cancel` use (`research_console.rs:22-24, 54-56`).
- Broker (`approval.rs`): `similar`, `degraded` and `ended` are kept per (mission, task) (230-239). Session grants `(tool, pattern)` are daemon-wide (232-233, 337-339). A task's end denies its waiting cards (`end_locked`, 527-540). `Reopened` ends a reopened task again on every exit (512-560, F4).
- Missions' last activity: the newest event file's mtime, else the folder's (`crates/delphi/src/missions.rs:14-18`).
- The daemon's mission map is `service.rs:75`; running tasks are kept by (mission, task) at `service.rs:70, 77`. Per the first draft's reading, not re-read for this revision: `app.missions_list`'s `open` means "loaded" (`app_work.rs:334-366`), and the only refusal states are unknown, `host-*` and held (`scope.rs:52-54`).

### 15.2 Who and where

1. **Only the operator closes or reopens a mission.** No agent tool, host method, bridge method, timer, digest item, relay reply or raised decision closes or reopens one, even through a card the operator answers (OD-A4-4).
2. **One engine function each way:** `close_mission(id, by, cancel_running: Option<u32>)` and `reopen_mission(id, by)`. Three places call them:
   - **Terminal:** `delphi missions close <id> [--cancel-running]` and `delphi missions reopen <id>` (OD-A4-1). The CLI first calls the console methods `mission.close` and `mission.reopen` on the daemon's socket. If no daemon answers, it opens the mission's log itself, taking the same lock a daemon would hold, and calls the same function. If the lock is held (a daemon that is starting, or `delphi run`), it writes nothing and says "this mission is open in another Delphi process: try again, or close it there." It never writes without the lock and never creates a mission folder. With `--cancel-running` it prints the running count and sends it as `cancel_running`.
   - **App:** `app.mission_close {mission_id, payload_blake3, cancel_running?}` and `app.mission_reopen {mission_id, payload_blake3}`, under the existing **`control`** grant (OD-A4-6). No new grant. Both are bound by `mission_hash` (`app_work.rs:120-122`) and go through §2.1 item 6's dispatch (the grant re-read per call, `app.request` written with ids only).
   - **`delphi chat`** gains nothing (`specs/146`). A turn there to a closed mission is refused with the words of §15.3 item 1.
3. **Checked in the functions themselves, so the offline CLI checks the same.** The id has the form of §14.8 item 3 (`valid_mission_id`; no separator, no `..`). The folder exists under the workspace's sessions folder (`delphi_core::sessions::dir`). The id is not `host-*`. It is not the daemon's default mission while that daemon runs (OD-A4-3). A held mission may be closed: closing only narrows.
4. **Repeats.** Closing a closed mission is refused `ALREADY_CLOSED`, and reopening an open one `MISSION_NOT_CLOSED`. Neither writes anything.

### 15.3 What closing does

1. **One gate per mission (the choke point).** `MissionState` gains `closed` and a lifecycle lock (an async read-write lock).
   - `MissionState::begin_work()` returns a `WorkPermit` (the read side) or refuses `MISSION_CLOSED` ("this mission is closed: reopen it with `delphi missions reopen <id>`").
   - `Engine::start_task` and `Engine::resume_task` take a `&WorkPermit` of their mission as a parameter, so no path can start or resume a task without one. A caller takes the permit before it allocates a task id and holds it until `task.created` (or the resume event) is committed.
   - `build.merge` holds a permit for the whole merge, from before `reopen_until_dropped` until after its guard drops.
   - An inventory test, built like `private_read::READS` (`private_read.rs:82-84, 264-271`), lists every production caller of `start_task` and `resume_task`, and every top-level entry of a Council or Panel run. It fails on any caller that holds no permit, so a start path added later cannot skip the gate.
   - `close_mission` and `reopen_mission` take the write side.
   - Covered through the gate:
     - `app.task_submit`, `task.submit` and `build.start`;
     - handoff and recovery resumes, with their app methods;
     - `council.start`, `council.follow` and their app methods;
     - `session.new` and `app.session_new` (they take a permit to write their event);
     - `mission.rewind`;
     - a digest review that starts a task;
     - `delphi run` into the mission (it opens the mission, holding its lock, and starts through `start_task`);
     - a timer: refused, it is not started and not marked fired. It stays pending while the mission is closed, and the ticker skips it by a `stat` of `closed.json` (a hint only; the permit decides). After a reopen it fires late and is reported late, as after a daemon that was down (`timers.rs:4-6, 96-109`). `delphi timers` shows "waiting: mission closed" (OD-A4-7).
   - **Not mission work:** a research run starts no task in the mission. A run asked while its mission is closed is bound to no mission (OD-A4-8).
   - **The app's turn:** the closed check comes after the committed-`turn_id` lookup (`app_turns.rs:171-173`), so a retry of a turn committed before the close still gets its earlier answer and starts nothing. The permit is taken there, under the turn lock, and passed to `task_submit_by`, which commits `task.created` before it returns a task id. Inference, wherever D5 runs it, comes before the permit, so a close during inference refuses the turn and writes nothing to `app_turns.json`.
   - **Reads stay open.** `app.mission_open` may still make a closed mission the app's current one, for reading. Its composer shows the refusal line and a Reopen button. `observe.*`, history, export and the notebook read it as before.
2. **The close, in order.** Under the lifecycle write lock, waiting at most 5 seconds for it; past that the close is refused `MISSION_BUSY` ("work is starting or merging in this mission").
   a. Count the mission's live tasks: those this daemon holds a cancel handle for (`service.rs:70, 73, 77`). A task the log shows unfinished after a crash is not running. Offline the count is 0, because no daemon has the mission open.
   b. If the count is above 0: with no `cancel_running`, refuse `MISSION_BUSY {running}`. With `cancel_running` different from the count, refuse `MISSION_BUSY {running}` (the app redraws and asks again). With `cancel_running` equal to the count, cancel each task through `app.task_cancel`'s path (§13.2 item 5), which denies its waiting cards `TASK_ENDED`, and wait up to 30 s for each end event. If one does not end, refuse `MISSION_BUSY` and write nothing.
   c. Write `<mission dir>/closed.json` (`{closed_at, by}`; a temporary file, then a rename). Append `mission.closed {mission, by, cancelled}` (`by` is `console`, `cli` or `app:<key name>`; no other text). Set `closed`, then call `Broker::close_mission`.

   Reopening runs under the write lock too: it deletes the file, appends `mission.reopened {mission, by, ended_up_to}`, clears `closed`, and calls `Broker::reopen_mission`. `status.rs` treats both kinds as affecting status, and `status.md` says "closed".
3. **Loading a mission.** `MissionState::open` reads `closed.json` only once it holds the log lock (after `mission.rs:187`). If the file is there, it sets `closed` and calls `Broker::close_mission`. Every process therefore acts on a closed state read under the lock its writer held: there is no scan at daemon start, and the broker cannot disagree with the disk.
4. **The broker.**
   - `close_mission(m)`, under the broker's one lock: adds `m` to `closed`; denies every waiting card of `m`, from any task or path, with `MISSION_CLOSED` (`by: daemon`); deletes `m`'s `ended`, `similar` and `degraded` entries, which the mark now covers. An answer that loses the race finds the card gone with that denial recorded (`approval.rs:398-403`). So no answer from the console, the app or a relay approves a card of a closed mission.
   - In `need` and `request`, a closed mission is checked first: no mode, "allow similar" or session grant applies, and a new card, Red included, is denied `MISSION_CLOSED`.
   - `reopen_task` and `reopen_until_dropped` touch only `ended`; they never lift the mark.
   - `reopen_mission(m, up_to)` removes the mark and sets a watermark: `up_to` is the highest task number allocated in `m` (`mission.rs:156, 310-312`). A task at or below it is treated as ended (no automatic approval; new cards denied `TASK_ENDED`), unless `reopen_task` has made an exception for it, which ending the task again removes. New tasks are numbered above the watermark (`mission.rs:205`). It costs one entry per mission and covers tasks that crashed or never logged an end.
   - Session grants are daemon-wide, not per mission (`approval.rs:232-233`). Closing and reopening leave them alone, as a task's end does. While the mission is closed none applies, because the mark is checked first. After a reopen a new task gets them as any task in the daemon does (OD-A4-9).
   - The mark and the watermark are kept in memory. A daemon start has neither, as today it has no tombstones from an earlier daemon; the mark comes back from `closed.json` when the mission is loaded (item 3).
5. **Task ids and worktrees** (#1204, #1208). Ids keep counting from the log after a reopen (`mission.rs:205`), so none repeats. Closing deletes no worktree, branch or transcript. A kept branch is merged only after a reopen.
6. **Daemon memory.**
   - A closed mission leaves the mission map (`service.rs:75`) once no app or console holds it as its current mission, and its recovery plan goes with it. The state itself, with its log lock, lives as long as anything still references it.
   - The `app_turns` lock entry is removed only while nothing else holds it (`Arc::strong_count == 1`, checked under `app_asked`'s mutex).
   - Closing the app's current mission does not move the app: it keeps the mission as its current one, read-only, with Reopen. The entry is removed when the app moves to another mission.
7. **The app cache** (§14). A close is not a forget: it raises no forget epoch and deletes no cached row. `app.missions_list` gains `closed`; `open` is renamed `loaded` (OD-A4-5). A closed mission's cached rows are drawn as before, labelled closed.
8. **The default mission.** The daemon, and `delphi chat` with no `--mission`, never take a closed mission as the default. They take the newest one that is not closed, or make a new one. M1 finds where the daemon chooses its default; `missions.rs:38` documents only that the console opens the newest.

### 15.4 Old missions (the operator's "do we not close them out now?")

`delphi missions` gains a `closed` column and `--idle <days>` (a whole number from 1 to 3650; anything else is refused). A mission is idle since its last activity: the newest event file, or the folder's own time when it has no events (`missions.rs:14-18`).

`delphi missions close --idle <days>` prints the list. It leaves out missions already closed, `host-*` missions, the default mission while a daemon runs, missions with a live task, and missions another process holds open; those are listed as skipped. It asks **once** at a terminal (y/N, no `--yes`, refused without a tty), then closes each one through `close_mission` with no `cancel_running`, one `mission.closed` per mission with `by: cli`. It never runs on its own: no timer, no daemon sweep (OD-A4-2).

### 15.5 What it may never do (added to §3)

1. Close or reopen a mission for an agent, a host, a timer or a relay. No Delphi tool, host method, relay method, bridge method or token reaches `mission.close`, `mission.reopen`, `app.mission_close` or `app.mission_reopen`.
2. Lift a closed mission's mark when an ended task is reopened.
3. Start or resume work in a mission without a `WorkPermit`.
4. Write `closed.json` without holding the mission's log lock, or create a mission folder.
5. Delete a mission's log, worktrees, branches or cached rows, or raise the forget epoch.

### 15.6 Acceptance criteria

26. **AC-26 (close and refuse):**
    - After a close (by the daemon, or offline), each path in §15.3 item 1 is refused `MISSION_CLOSED` with the reopen command. That includes `app.task_submit` (closing AC-11), a timer, `build.merge` and `delphi run --mission`.
    - The inventory test finds every caller of `start_task`, `resume_task` and the Council and Panel entries holding a permit.
    - A retry of a `turn_id` committed before the close returns its earlier answer and starts nothing. Reads still succeed.
    - The log holds `mission.closed`, with `by` and no other text, and `closed.json` exists.
    - After an offline close and then a daemon start, the daemon refuses work on its first load of the mission.
    - A CLI close while another process holds the mission's lock writes nothing and says so.
    - A timer that falls due while the mission is closed is not run and stays pending; after a reopen it fires, reported late.
27. **AC-27 (running tasks):**
    - A close with a live task is refused `MISSION_BUSY` with the count, and so is a `cancel_running` that differs from the count.
    - With the matching count, each task is cancelled, its waiting cards are denied `TASK_ENDED`, and `cancelled` equals the count. This holds for the CLI and for `app.mission_close`.
    - A close while a `build.merge` runs is refused `MISSION_BUSY`.
28. **AC-28 (broker):**
    - After a close, a call for any task of the mission gets no automatic approval, and a new card, Red included, is denied `MISSION_CLOSED`.
    - A card waiting at the close is denied `MISSION_CLOSED`, and a later answer to it gets `Gone`.
    - `reopen_until_dropped` does not lift the mark. The broker holds no `ended`, `similar` or `degraded` entry for the mission.
    - After a reopen, every task at or below the watermark, including one that crashed with no end event, gets no automatic approval, and its new cards are denied `TASK_ENDED`. No "allow similar" grant or degraded mark comes back. Session grants apply to new tasks as to any task in the daemon.
29. **AC-29 (reopen):** `delphi missions reopen <id>` and `app.mission_reopen` remove the record, write `mission.reopened` with `ended_up_to`, and the mission takes turns again. The next task id follows the highest in the log. A second close is refused `ALREADY_CLOSED`, and reopening an open mission `MISSION_NOT_CLOSED`, each writing nothing.
30. **AC-30 (who):**
    - A `host-*` mission and the daemon's default mission cannot be closed.
    - An id that is malformed, contains `..`, or names no folder is refused by `close_mission` and `reopen_mission`, offline included, and no folder is created.
    - No Delphi tool, host socket call, relay socket call (`RELAY_METHODS`, `private_read.rs:255-261`), narrator-scope call, bridge method or agent token reaches any of the four methods (tested as AC-6 is).
    - The app methods are under `control` only, in `GRANTS` and `app_grants.toml`. A key without `control` is refused, and a stale `payload_blake3` is refused `MISSION_CHANGED`. Each app call writes `app.request` with ids only.
31. **AC-31 (memory and default):** A closed mission leaves the mission map once no client holds it as current. An app whose current mission is closed keeps it, read-only, with Reopen. The turn-lock entry is never removed while something holds it. A daemon start never takes a closed mission as its default.
32. **AC-32 (cache):** A close raises no forget epoch and deletes no cached row. `app.missions_list` carries `closed` and `loaded`.
33. **AC-33 (old missions):** `delphi missions close --idle N` refuses an N below 1, lists only eligible missions (closed ones left out, a mission held open listed as skipped), closes nothing without one yes at a tty, refuses without a tty, and writes one `mission.closed` per mission it closes.
34. **AC-34 (races):**
    (a) A close racing `app.task_submit` (the start held between its check and its commit by a test hook) ends one of two ways. Either the turn is committed and counted at the close (busy, or cancelled), or it is refused `MISSION_CLOSED` with nothing in `app_turns.json`. Never a `task.created` after `mission.closed` in the log.
    (b) An offline CLI close racing a daemon that is loading the mission: one of them gets `Locked`, and the daemon's first answer agrees with `closed.json`.

### 15.7 Slices and effort

| Slice | Criteria closed | Files (expected) | Lines (est.) | Hours | Depends on | Merge |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| M1 | AC-26, AC-27 (daemon and CLI), AC-28, AC-29, AC-31, AC-34 | `mission.rs` (`closed`, lifecycle lock, `begin_work`, the read on open), `mission_close.rs` (new: `close_mission`, `reopen_mission`, checks), `engine.rs` (`start_task`, `resume_task`, `merge_kept` take a permit), `approval.rs` (mark, sweep, watermark), `service.rs` (console methods, callers take permits, map and turn-lock removal, default choice), `app_turns.rs`, `timers.rs` (skip while closed), `status.rs`, the inventory test, `crates/delphi/src/missions.rs` and `main.rs` (`CMDS`), `docs/reference/` regenerated, tests | 560-720 | 14-18 | this amendment approved | chat |
| M2 | AC-30, AC-32 (daemon side), AC-27 (app) | `app_work.rs` (two methods, `closed`, `loaded`), `app_requests.rs`, `crates/delphi-core/src/app_keys.rs`, **`crates/delphi/tests/app_grants.toml`**, `app_grants.rs`, `daemon.rs` (the reach test, relay and narrator included) | 170-240 | 4-6 | M1 | **terminal** (gate file) |
| M3 | AC-31, AC-32 (app side) | `app/src/screens/Missions.tsx` (Close, Reopen, the count confirmation), `Work.tsx` (refusal line, read-only current mission), `app/src-tauri/src/client.rs`, `work.rs`, `nonce.rs`, `app/test/` | 180-250 | 4-6 | M2 | chat |
| M4 | AC-33 | `crates/delphi/src/missions.rs` (`--idle`, the one prompt, skipped list), tests | 90-130 | 2-3 | M1 | chat |
| | **Total** | | | **24-33, plus about 1 h for a red-team read of M1's and M2's diffs** | | |

Order: M1, then M2 and M4 side by side, then M3. A red-team read of M1 and M2 is recommended: M1 changes the broker and every start path, and M2 adds app methods. `ui/` is frozen (`specs/146`) and is not changed. E3's K3 and F5 (§14.9) are independent of these.

### 15.8 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Close by idle time, automatically | the daemon closes missions with no activity for N days | an act nobody chose; the operator asked for a close they run |
| Closed state in the log only | no marker file; every check replays the log | a replay per start |
| A check on each RPC that starts work | `MISSION_CLOSED` at every method | a list that grows with every new path; the permit is one gate the compiler and the inventory test enforce |
| A workspace-wide daemon lockfile | the daemon holds it from start; the CLI goes offline only when it is free | not needed: the closed state is read and written only under the mission's own log lock (§15.3 item 3) |
| A per-task rebuild of `ended` on reopen | fresh pairs from logged ends | misses crashed and unlogged tasks and grows per task; the watermark is O(1) |
| Revoking all session grants on close | clear `session` | they are daemon-wide and cover other missions; closing would reach outside the mission |
| A new `missions` grant for the app | close and reopen under their own grant | a second grant with no gain under 137 §2; `control` already stops work |
| An agent may close a mission on a card | the orchestrator raises "close mission X?" | a path to an act that an agent starts (OD-A4-4) |

Simpler alternative considered: a CLI close only, with no app methods. It avoids a terminal merge, but the app could not close or reopen (OD-A4-6).

### 15.9 Decisions for the operator (one pass: "as recommended" answers all)

- **OD-E3-1: the terminal wiping the app's cache on a forget.** Recommendation: no. The terminal would write into the app's data folder; §14.9 item 5b states the risk instead.
- **OD-E3-2: "Connecting" has no time limit.** A daemon that accepts the connection and never answers shows "Connecting…" and nothing from the cache. Recommendation: yes. The alternative is showing forgotten rows from a live daemon.
- **OD-A4-1: the command's name.** Recommendation: `delphi missions close|reopen <id>`, under the existing command.
- **OD-A4-2: the one-time sweep.** Recommendation: yes, run `delphi missions close --idle 30` once after M4. The operator sees the list and answers once; nothing recurs.
- **OD-A4-3: the daemon's default mission.** Recommendation: refuse to close it while the daemon runs.
- **OD-A4-4: agents suggesting a close.** Recommendation: not in this amendment. An agent may say so in a reply, and the operator runs the command.
- **OD-A4-5: rename `open` to `loaded`** in `app.missions_list` (M2; the window in M3). Recommendation: yes.
- **OD-A4-6: close from the app.** Recommendation: add the two methods under `control` (M2 is a terminal merge).
- **OD-A4-7: timers into a closed mission.** Recommendation: they wait and fire late after a reopen. The alternative is cancelling them at the close, which a reopen would not undo.
- **OD-A4-8: a research run asked while its mission is closed.** Recommendation: run it bound to no mission (it starts no task there). The alternative is refusing it.
- **OD-A4-9: session grants.** Recommendation: leave them daemon-wide and untouched by close and reopen (§15.3 item 4). The alternative is revoking every session grant on any close.
- **OD-A4-10: approve E3 and A4,** under `specs/153`, after a delta read of this revision.

### 15.10 Gate path

M2 changes `crates/delphi/tests/app_grants.toml`, which `merge-gates.toml` lists, so the operator merges M2 at a terminal (§14.8 item 1). M1, M3, M4, K3 and F5 change no gate path and merge on the operator's words in chat.
