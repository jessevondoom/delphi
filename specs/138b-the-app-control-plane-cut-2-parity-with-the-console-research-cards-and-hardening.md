---
id: spec-138b-the-app-control-plane-cut-2-parity-with-the-console-research-cards-and-hardening
title: "138b: The app control plane, cut 2: parity with the console, research cards, and hardening (draft)"
author: architect
timestamp: "2026-12-05T00:00:00Z"
status: draft
reviewed_by: []   # no Council and no Panel has read this text yet; a cross-family Panel was requested 2026-12-05 (OD-10, decided) and approval follows the operator's reading of its result
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the methods named here were read from the code on main at 94a21b53 (section 6) and from `ui/src`, not run against the app; the hours are guesses; spec 098's card shapes are its own and not yet built
source_mission: 2026-11-22-app-control-plane
tags: [spec, app, control-plane, parity, console-retirement, grants, cards, hardening]
---

# Spec 138b: The app control plane, cut 2

> **Status: PROPOSED.** A draft for the operator to read, not approved, and nothing in it may be built until it is (AGENTS.md: "a draft spec is a proposal, not permission"). The operator asked for it on 2026-12-05: "merge 1010 and 1011, and draft the 138b spec". The operator decided its open questions on 2026-12-05, each as recommended ("for 138b and 1015 follow the current recommendations"; section 9). That includes OD-10, a cross-family Panel before approval, so it stays PROPOSED: **Panel review requested 2026-12-05; approval follows the operator's reading of its result.**
> **Builds on (on main):** spec 138a, every slice built: A1 and C1 (the `answer` and `control` grants, #972), A2 (the card view and inert text, #990), L1 (the Work view, live status, App Nap off while attached, #991), W1 (Start and Stop workspace, #992), D1 (the app holds the driver seat, #989). **Open as this is written**, both named in the operator's words above: D2 (the composer, the claim on the operator's act, Take over, #1011) and the carrier-sandbox proof (#1010: terminal pairing gives `answer` and `control` where the carrier guards the key). Spec 146 (retire the Ink console; its parity checklist, section 5) and spec 098 amendment A1 (source triage and operator-approved URLs, §20).
> **Waits on (not on main):** spec 098 A1-S2 and A1-S3 (the `source` card, the answer channel and the per-kind answer check; 098's prioritized order is S1, then S2 and S3 together) for slice K1; 098 A1-S6 (the `fetch_request` card, into which 098's S5, recall queries, is folded) for K2. The shapes K1 and K2 draw and send are settled by 098's owner in PR #1013 (merged; section 9, OD-8).
> **Amends, on approval:** spec 120 §5 (two new grants, `settings` and `review`, named with their methods, as its item 1 requires; OD-3); spec 138a §2.5 item 5 (a connection that never claimed the seat is refused `driver_seat_required`, as D1 built and its red-team read asked to be written down); spec 138a §10 (replaced by this spec and by spec 138c, section 10); spec 146 §5.1 (each `138b` row now names the slice that closes it, and row 27 becomes a `terminal` row, OD-6 as decided); spec 102 §5.1 (the operator's own read-only history view may also be drawn by the app, under the same rules as the console's); spec 129 OD-8 (the operator's typed lesson may come from the app, as 138a §10 foresaw).
> **Leaves for spec 138c:** section 10 (notifications, the activity feed and undo, batch answers, the execute preview, the merge classifier), written later, after 138a §2.7's counts (OD-1 and OD-2, decided).

---

## 1. Scope and objectives

The operator's goal is unchanged from 138a (2026-11-21): the desktop app becomes Delphi's primary human interface. 138a gave it the minimum: answer any card, stop work, see work, drive, start a workspace. Spec 146 then decided to delete the Ink console once nothing it does is lost, and listed what the app still lacks (146 §5.1): 18 gap rows, plus 8 rows it assigned to "138b's listed items" (146 §5.2). Its OD-8 put the 18 gaps into this spec as its first group (146 §5.4).

This spec holds four groups, in this order:

1. **P: parity with the console** (section 2.2). The 18 gap rows of 146 §5.4, as seven slices. The six rows with no fallback once `ui/` is gone (146 §5.2: rows 19, 33, 36, 39, 46, 51) come first.
2. **C: the rows 146 already assigned to 138b** (section 2.3): settings (rows 10, 41, 43), lessons and the typed lesson (rows 29, 30), held research and provisional decisions (rows 22, 28). Row 27 (`/attest`) is proposed to stay at a terminal (OD-6). Together with P, these close every row of 146 §5 that names 138b, so 146's slice R1 can start once they merge (146 §2.1).
3. **K: two new card kinds for spec 098** (section 2.4): `source` and `fetch_request`, drawn and answered in the app. The daemon side is 098's; this spec only draws the card and sends the answer.
4. **H: hardening and live checks left by 138a's reviews** (section 2.5): the content security policy and a navigation guard, a per-card nonce for the answer call, three card and list fixes, Stop on a workspace the app is not attached to, Linux, and the live checks on the bundled app that 138a's tracker rows still owe.

138a §10's other items (OS notifications and their spike X2, the activity feed with undo, batch answers, the execute preview, trust profiles and the merge classifier) are not in this spec. They wait for 138a §2.7's counts, as 138a §10 said, and go to a spec 138c (section 10, OD-1).

### 1.1 Non-goals

- **No local defence beyond the host agent's** (137 §2 item 1, unchanged): no arming, no daemon dialog, no typed code before an answer.
- **No new remote channel.** Everything here is the app talking to a daemon on this machine over the app socket (spec 120 §3).
- **No console token for the app, and no generic pass-through.** Each act is its own `app.*` method in the gate file, as in 138a (section 1.3).
- **No console method reachable that 138a AC-12 refuses.** `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, `approval.resolve`, `task.submit`, `auth.issue` and the app admin methods stay refused on the app socket. Where this spec gives the app a narrower twin (`app.settings_set` for a fixed list), the console method itself stays refused (AC-3).
- **No daemon logic for spec 098's cards.** The card's payload, its answer schema and the check in `resolve_bound` are 098 A1-S2, S3 and S6.
- **No Linux release.** Spec 122 keeps the app macOS-only; H5 measures and fixes the app on Linux from source (OD-9).
- **No Apple code signing or notarization**, and none proposed.

### 1.2 Simpler alternative considered

- **Alternative:** close the 18 gap rows by amending spec 146 to class each as `terminal`, pointing at `delphi chat` or a CLI command, and build nothing.
- **Why rejected:** six rows have no terminal fallback once `ui/` is deleted (146 §5.2), so they would be lost, not moved. For the other twelve, a terminal fallback keeps the terminal as the interface for that act, which is the friction the operator named for 138a. It is taken for one row only, `/attest`, where the act is a Xenia attestation with its own code and the steward's signing stays at a terminal already (146 row 25; OD-6).

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional, as 138a | one `app.*` twin per console act, each listed under one grant in the gate file, each calling the console method's engine path, through 138a §2.1 item 6's dispatch | the criteria of section 5 and the gate-file test |
| B | constraint removed: "one method per act" | one `app.console_call {method, params}` with an allowlist of console methods in code | a test per allowed method; rejected: the gate file would list one row for many acts, so a widening would be a code change the gate file does not show, and a console method's parameters (paths, `cwd`, free text) would reach the app unreviewed |
| C | inversion: the app drives `delphi chat` | the app runs `delphi chat` in a hidden pseudo-terminal and types slash commands into it | rejected: a new process-start site per act, text parsing as the interface, and every chat answer would come from a "terminal" the operator never saw |

Chosen: A. It keeps spec 120 §5's rule (one grant, one listed method, one test), and each method takes ids and the operator's typed text only. Flagged by the guard: none.

## 2. Design

### 2.1 Rules every new method follows

1. **A twin of a console act.** Each `app.*` method calls the same engine path as its console twin, with `by: "app:<key name>"` on the engine's own event, and takes only ids, fixed words and the operator's typed text (spec 120 §4.2 rule 1). Where the console method takes a path or a working folder (`handoff.resume`'s `cwd`, `/save`'s file), the app's twin does not: the daemon uses the mission's own folder, or the operator's drop of a file (P4).
2. **One grant each, through 138a's dispatch.** Each method is listed under exactly one grant in `GRANTS` and `crates/delphi/tests/app_grants.toml`, and goes through the dispatch of 138a §2.1 item 6: the key's grants are read again at every call, and `app.request` is written with the key's name, the method, the ids and the outcome, never text (AC-1).
3. **The seat rule.** A method that starts work, or changes the session, the mission or a setting, is on `seat::SEAT_ONLY` and `seat::FENCED` from its first release, as `app.task_submit` is (138a §2.5 item 5): refused `driver_seat_required`, `driver_seat_held` or `driver_seat_lost` without the seat. A method that stops or narrows work, answers a card or a decision, or reads, needs no seat (136 §3.2 item 11a; 138a §2.3 item 1). Section 3's table gives each method's class (AC-2).
4. **Reads added to `read` start nothing.** A read the app gains never starts a model call, a job or a write. Where the console's read does (on main, `decision.list` starts a brief for each plain card decision, section 6 P2), the app gets its own read built from the same records without that side effect.
5. **Inert text, in every new view.** Every string not typed by the operator is drawn through `inertBridge` and as text nodes, under 138a §2.2 A2 item 7 and AC-5; no such string becomes markup, a link that calls a command, or the text of an answer, a turn or a setting.
6. **Named call sites.** Every new acting command is called only from its named button, and `app/test/call-sites.test.ts` lists each one (138a AC-5's static test, extended).
7. **Reduce motion.** Nothing in a new view animates under `prefers-reduced-motion`, `DELPHI_REDUCE_MOTION=1` or `NO_COLOR` (138a AC-9).
8. **An older daemon.** A method the attached daemon does not offer shows "this daemon must be updated for this" and no button, never a grant hint (H3 makes the app know which methods the daemon offers before the first call).

### 2.2 Group P: parity with the console (slices P1-P7)

The 18 rows of 146 §5.4, by slice. "No fallback" marks the six rows that have none after 146 R1.

| Row (146 §5.1) | What | Slice | App method (grant; seat) | Console path reused |
| --: | :-- | :-- | :-- | :-- |
| 19 | Everything the operator owes, not only cards: proposals, lesson cards, Council choices (no fallback) | P1 | `app.owed_list` (`read`) | `ratify.list`, `retro.list`, `learn.health`, the decision records behind `decision.list` |
| 39 | `/history`, read-only (no fallback) | P1 | `history.view` (`read`) | `history.view` (102 §5.1, S5) |
| 51 | the mission notebook: read (no fallback) | P1 | `app.notes_get` (`read`) | the notebook file `/notes` reads |
| 31 | Start a Council | P2 | `app.council_start` (`control`; seat) | `council.start` |
| 33 | `/follow`, and Choose when a Council asks the operator (no fallback) | P2 | `app.council_follow` (`control`; seat); `app.decision_resolve` (`answer`; no seat) | `council.follow`; `decision.resolve` (bound by hash) |
| 34 | `/new` | P3 | `app.session_new` (`control`; seat) | `session.new` |
| 35 | `/context [full]` | P3 | `app.session_context` (`read`) | `session.context` |
| 37 | reopen an earlier mission | P3 | `app.missions_list` (`read`); `app.mission_open` (`control`; seat) | the list `delphi chat` prints (`missions::list`); `mission.open` |
| 46 | `/resume-host` (no fallback) | P3 | `app.handoff_resume` (`control`; seat) | `handoff.resume` |
| 51 | the mission notebook: pin (no fallback) | P4 | `app.notes_pin` (`control`; no seat) | the notebook write `/pin` makes |
| 52 | `/save` a reply or a file into the knowledge base | P4 | `app.kb_save` (`control`; no seat) | `delphi kb import` (spec 068) |
| 36 | `/export`, `/export all` (no fallback) | P4 | the bridge's `export_session` command (a registered sink) over `events.subscribe` reads | the console's `exportAll` |
| 49 | cite a document into the prompt | P4 | none: the app inserts a pointer into D2's composer | `@path` |
| 7 | `/build [--optimistic]` | P5 | `app.build_start` (`control`; seat) | `build.start` |
| 11 | `/quarantine` (unquarantine stays at a terminal) | P5 | `app.agent_quarantine` (`control`; no seat) | `agents.quarantine` |
| 8 | `/resume`, `/pause` after a restart | P6 | `app.recovery_resume` (`control`; seat); `app.recovery_pause` (`control`; no seat) | `recovery.resume`, `recovery.pause` |
| 9 | `/timer` set, list, cancel | P6 | `app.timer_set` (`control`; seat); `timer.list` (`read`); `app.timer_cancel` (`control`; no seat) | `timer.set`, `timer.list`, `timer.cancel` |
| 3 | a reply as it is written | P7 | none: `delta.frame` from `events.subscribe` (`read`) | the chat deck |
| 26 | `/org`: the read view | P7 | `org.view` (`read`) | `org.view` (026 §7.1) |

**P1: what the operator owes, the history, the notebook (rows 19, 39, 51 read).**

1. **Owed, in L1's needs-you.** Beside the waiting cards, needs-you lists, read-only, the proposals waiting for `/ratify`, the lesson cards and proposed rules waiting for `/retro`, the staged learn notes `learn.health` counts, and decisions a Council left for the operator. Each row says what it is, since when, and **where to act**: a button where this spec gives one (a Council choice, after P2; a lesson, after C2), else the exact `delphi chat` command or CLI line, as copyable text. `app.owed_list` builds the list from the same records as the console's reads and starts no brief (section 2.1 item 4). The counts join the title row's total only as a separate "owed" number; the Dock badge and the window title keep counting cards only (138a AC-16 unchanged).
2. **History**, a read-only view of the open mission's exchange records (102 §5.1's operator view): the records as `history.view` returns them, cleaned and cut at read time by the daemon, drawn as inert text. When history is off it says so and how to turn it on (`delphi history`), and nothing else. History is `private` (102 §7 item 2): no view of it offers export, copy-to-page or save, and P4's export leaves it out (AC-6).
3. **The notebook, read**: `app.notes_get {mission_id}` returns the notebook's text without its front matter, as `/notes` shows it; drawn inert.

**P2: Councils from the app (rows 31, 33).**

1. **Start:** a "Start a Council" form on the Council screen: a proposition the operator types (1 to 4,000 characters) and the console's tier choice; `app.council_start {proposition, tier?}` calls `council.start`. Needs the seat.
2. **Follow:** after a verdict with next steps, "Follow" calls `app.council_follow {option?, again?}` (003 §4.2's `council.follow`). A Council that escalated shows its options; the operator picks one; the call carries its number. Needs the seat.
3. **Choose:** a Council that asks the operator to choose raises a decision (spec 044). The app draws it as a card: the daemon-built question, each option, and the hash. **Options are agent-written text**: each is drawn inert under its number, the buttons are labelled by number and by a daemon-built short label only, and the click sends `app.decision_resolve {id, choice_id, payload_blake3, conditions?}` (`conditions` the operator's typed text, at most 500 characters). The daemon checks it as `decision.resolve` does: the hash, the decision still open, exactly one answer between console and app. It is an answer, so it needs no seat (138a §2.2 item 4) and goes under `answer`. A2's guard applies (500 ms after drawing or a layout change; no focus on a choice).

**P3: sessions, missions, the handoff (rows 34, 35, 37, 46).**

1. **New session:** "New session" in the Work view calls `app.session_new {}`; the view clears only when the daemon's `session.started` arrives (as 146 AC-7 asks of chat). Needs the seat.
2. **Context:** "What the next turn is told" opens `app.session_context {full?}`'s report, drawn inert.
3. **Missions:** a Missions list (`app.missions_list`: id, title, last active, open or closed; read) with "Reopen" calling `app.mission_open {mission_id}`. The daemon refuses a held mission as `mission.open` does (058 §23.2 R4). Needs the seat.
4. **Resume a host handoff:** when the daemon reports a coding tool's handoff waiting for this mission's project, a "Resume" row calls `app.handoff_resume {session?}`; `session` is the handoff's id from the daemon's list. The daemon uses the mission's own project folder, never a folder from the app (section 2.1 item 1). Needs the seat.

**P4: pin, save, export, cite (rows 51 pin, 52, 36, 49).**

1. **Pin:** "Pin" on a finished reply in the Work view, on a document or a passage in Knowledge, and on a page in the Encyclopedia, calls `app.notes_pin {mission_id, from}`, where `from` is `{task_id}` (the daemon finds the reply), `{pointer, range?}` (the daemon reads the document and writes its pointer and a hash of what it said, 029 §6), or `{text}` (the operator's typed note). The daemon appends to the same notebook file in the same format as the console's `/pin`, with control and escape characters removed. No seat: it does not drive.
2. **Save:** "Save to knowledge base" on a finished reply calls `app.kb_save {task_id}`; the daemon finds the reply and imports it through `delphi kb import`'s own path, labelled `operator-imported summary · not yet checked` (spec 068). A Markdown file dropped on the Knowledge screen calls `app.kb_save {dropped}` with the dropped file's path as core Tauri's drop event gives it; the daemon reads only a regular `.md` file the operator's user owns, under the size limit `kb import` uses. Saving never raises a trust or validation level (AC-9).
3. **Export:** "Export session" and "Export mission" in the Work view build Markdown from the events the window already reads, as the console's `exportAll` does, and write it through a new bridge command `export_session`, registered in `egress::APP_COMMANDS` as a sink and passed through the same label gate as the Encyclopedia's `export_page` (spec 141's check at the sink), into the operator's Downloads folder with a name that says the mission and the time, then shown with the existing `reveal` command (OD-7). It leaves out history records, the app key and anything labelled `private` that the gate refuses.
4. **Cite:** "Cite in prompt" on a document or a passage inserts a pointer chip into D2's composer, not text: the daemon-given pointer, checked against the pointer form (`kb/…` or a path in the knowledge base, no whitespace or control characters) before it is drawn. The composer sends it as `@<pointer>` in the turn. This is the only way a non-typed string reaches the composer, and it is a pointer the operator chose by clicking, never page text (138a §2.2 A2 item 7 amended to say so).

**P5: build and quarantine (rows 7, 11).**

1. **Build:** a "Build" choice in the composer sends `app.build_start {target?, prompt, optimistic}`: `prompt` typed, `optimistic` a checkbox the operator ticks (off by default), as `/build [--optimistic]`. It is the console's `build.start`, with its checks and its merge card at the end, answered as any card. Needs the seat.
2. **Quarantine:** "Quarantine" on a role in the Team screen calls `app.agent_quarantine {role}` (063 §3.2). It narrows dispatch, so it needs no seat. **Unquarantine stays at a terminal** (146 row 11), and `agents.unquarantine` stays refused on the app socket (AC-3).

**P6: after a restart, and timers (rows 8, 9).**

1. **The restart banner:** when `mission.open`'s `recovery` (or `observe.state`) reports tasks a restart interrupted, the Work view shows one banner: how many, which roles, and "Resume" (`app.recovery_resume {task_ids?}`, all by default; needs the seat) and "Leave paused" (`app.recovery_pause {}`; no seat). The banner never acts on its own and never reorders.
2. **Timers:** a Timers panel in the Work view lists `timer.list` (role, when, what), "Cancel" on each (`app.timer_cancel {id}`, no seat), and a form to set one: a role, a time or a delay, and a typed prompt (`app.timer_set`, needs the seat, the console's checks).

**P7: live reply text and the org view (rows 3, 26).**

1. **Live text:** the Work view draws a running task's `delta.frame` text under its row as it streams: appended only, coalesced to at most one draw per animation frame (or per 100 ms under reduce motion, with no caret or cursor animation), bounded to the last 20,000 characters with "N earlier characters" above, replaced by the finished reply when it arrives. Drawn inert (138a AC-5).
2. **Org:** a read-only Org view (`org.view`): the added bundles, their goals, perspectives and open items, and each bundle's trust as the daemon reports it. Changing any of it stays `delphi bundle` at a terminal (146 row 26).

### 2.3 Group C: the rows 146 already gave to 138b (slices C1-C3)

**C1: settings from the app (rows 10, 41, 43).** A new grant, `settings` (spec 120 §5 named it: "change config keys from a fixed list; never keys that widen an agent's authority"; OD-3).

1. `app.settings_set {key, value}` accepts only keys on a fixed list in code, `SETTINGS_FROM_APP`: `pace` (`sprint`, `balanced`, `frugal`), `reduce_motion`, and `role_tier.<role>` for a listed role. Anything else is refused, whatever the console allows. `/solo` is `app.session_solo {solo}`, the console's `session.solo`, which narrows dispatch.
2. `app.settings_accept {id}` and `app.settings_dismiss {id}` act on a proposed setting only when its key is on the list; any other proposal shows "accept or dismiss at a terminal: `delphi chat`, `/settings accept <id>`".
3. **What the list may never hold**, tested by name: permissions and approval mode, budgets and caps, sandbox and egress keys, trusted sources, connectors and MCP servers, harness or seat options, history and private-read switches, and any key `settings.set` marks as widening. A test enumerates `settings.set`'s keys and fails when a key on the list is not one of the three named above (AC-12).
4. All three are on the seat lists, as their console twins are (`settings.*`, `session.solo`).

**C2: lessons and proposed rules (rows 29, 30).** A new grant, `review` (spec 120 §5: "writes memory the operator alone may write today; needs its own red-team pass"; OD-3).

1. The proposed rules of `/retro` in their own view (the list from P1), each with "Accept" (`app.retro_accept {ref, scope?}`, `scope` `workspace` or `operator`) and "Reject" (`app.retro_reject {ref}`). Accepted lessons have "Unteach" (`app.lesson_unteach {role, id}`, the path of `delphi learn unteach`), with the lesson's history (accepted when, by whom, unteached when).
2. **The typed lesson** (138a §10; 137 §5.2 trim 1): a form with a role and the lesson's fields (T, D, and optionally F and G), sent as `app.lesson_teach {role, text}`: the console's `learn.teach`, accepted at once in the workspace scope, `by: app:<key name>`. This is the operator's typed text only; the form is never pre-filled from a proposed rule or an agent's text.
3. `retro.accept` and `retro.reject` are seat-only for the console, so their app twins need the seat. Unteach and teach do not drive, and need none.

**C3: held research and provisional decisions (rows 22, 28).** Under `review`.

1. **Held research** (`/validate`, 058 §14): the list of `pending.list`, with "Promote by the validator's pass" (`app.pending_pass {project?}`), "Ratify" (`app.pending_ratify {rel, project?}`) and "Discard" (`app.pending_discard {rel, project?}`). Ratifying puts the entry in the index as **noted, not validated**, as the console's does. Seat-required, as their console twins are.
2. **Provisional decisions of an optimistic build** (`/decisions`, spec 015): each decision with its payload hash, and "Keep" or "Revert" with an optional typed note, sent as `app.decisions_review {decision_id, payload_blake3, resolution, note?}`, bound by the hash as `decisions.review` is. An answer, so no seat.
3. **`/attest` (row 27) is not built here** (OD-6): it is a Xenia attestation with its own code (`xenia.attest.prepare`, `xenia.attest.decide`), and the steward's signing already stays at a terminal (146 row 25).

### 2.4 Group K: card kinds for spec 098 (slices K1, K2)

098 §20.10 makes `app.approval_resolve` accept an answer schema per card kind, checked in `resolve_bound`, and says "the app's 138a slice only draws the card and sends the answer". Those two slices are here. Both draw through A2's card view (`Card.tsx`, `card.ts`, `inert.ts`) and send through the bridge's `answer` command, bound by the card's payload hash.

**K1: the `source` card** (098 R4-R8; daemon and answer check 098 A1-S2 and A1-S3, built together).

1. **Drawn from daemon fields, counts only**: the host in ASCII; for an IDN, its punycode and its Unicode form side by side, the Unicode form marked as such; pages kept, claims kept, quotes verified, claims contested or disproved, runs the host appeared in. **No page text** (no title, snippet or quote) is drawn on the card; "Show claims" opens them in a separate view labelled "untrusted text", drawn inert (098 R4).
2. **Three buttons**: Trust this source, Reject, Not now. The bridge's `answer` command gains a typed answer for this kind: `{"choice": "trust", "kind": "<kind>"}`, `{"choice": "reject"}` or `{"choice": "not_now"}` (settled by 098's owner in #1013; OD-8). The bridge refuses any other shape for a `source` card before anything is sent. The card shows 098's closed list of kinds (028 §10.3) with **no default**, and Trust stays disabled until one is picked; the daemon checks the kind against the same closed list.
3. A2's guard holds (500 ms; nothing focused). Trust and Reject are never the default and never answer on Enter.
4. The relay may not answer it (098 OD-3), and the card says nothing about that; the app is not the relay.

**K2: the `fetch_request` card** (098 D1b, with D1a's recall queries folded in; daemon 098 A1-S6, which now carries S5).

1. **Up to 10 items in all, of two types**, each marked by type in words ("web address" or "search query"), never by colour alone:
   - **a URL**, in full and in ASCII, with the host's raw and punycode forms from the card's payload; a URL with a query string, a fragment or a path over 120 characters is also marked as such;
   - **a recall query the scout proposed**: the exact query string the continuation would send (as 098 builds it, `"<title>" site:<host>`), and the search provider it would go to, both as the payload gives them.
   Every string is drawn as inert text with A2's marks (whitespace, control and look-alike characters marked), and a query string is never shortened silently (A2's head, tail and count rule).
2. **Every item starts unticked** (settled by 098, #1013). The operator ticks the items to send.
3. **The answer**: `{"choice": "approve", "selected": [<index>, …]}`, the ticked indices in ascending order over the card's one list of items, or `{"choice": "decline"}`. The bridge builds it from the ticks, never from a URL or a query string, and refuses an empty selection with "approve" (the button is disabled with no tick). The daemon checks the hash, the range and repeats (098 §20.10). An approved URL is fetched once and an approved query is sent once, by the continuation, with no redirect followed (098's; the card says "fetched once" and "sent once" beside the button, and nothing else about it).
4. A tick changes the layout, so the guard re-arms after each tick (500 ms before Approve accepts input).

### 2.5 Group H: hardening and live checks (slices H1-H6)

**H1: the content security policy and navigation** (A2 red-team #13).

1. `app/src-tauri/tauri.conf.json`'s policy gains `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`, `frame-src 'none'`, and `frame-ancestors 'none'` where the webview honours it in the policy Tauri injects. `default-src 'self'`, no remote source and no `unsafe-inline` or `unsafe-eval` in a script source stay as they are.
2. **A navigation guard:** the main window's builder gets an `on_navigation` handler that allows only the app's own origin and refuses every other navigation (a link in agent text, a `location` change, a form); external pages open only through the existing `open_url` command, in the browser. New windows from the webview are refused.

**H2: a per-card nonce for the answer call** (A2 red-team #14; 138a §2.2 A2 item 7 called it optional hardening, P2).

1. When the card view draws a card, it asks the bridge for a nonce for that card (`card_nonce {approval_id}`); the bridge makes 128 random bits, keeps them in memory with the card id, the payload hash and the time, and never writes or logs them.
2. The `answer` command (and `decision_answer` for P2's choices and C3's reviews) requires the nonce. The bridge refuses an answer whose nonce is unknown, used, for another card or hash, older than the card's deadline, or **issued less than 500 ms before the answer** (the guard, enforced in Rust as well as in the view). A nonce is used once.
3. This does not stop code running in the main window from asking for a nonce; it makes an answer need a drawn card and a wait, and moves the 500 ms guard out of the view's reach. The static call-site test stays.

**H3: card and list fixes.**

1. **The older-daemon wording** (A2 red-team #11): the app learns which methods the attached daemon offers this key before the first call. `app.hello`'s reply gains `methods`: the `app.*` methods this daemon serves that the key's grants list (a read of the gate table; no grant changes). A card on a daemon without `app.approval_resolve` says "update this daemon" whatever the key holds; a key without `answer` on a daemon that has it says how to grant it.
2. **Rows that shift under the cursor** (A2 red-team #9): needs-you, the owed list (P1) and the Work view never move a row while the pointer is over the list or within 1 s of a click. New rows are held behind one line, "3 new: show", and join the list when the pointer leaves or the operator clicks it. A row that ends is drawn ended in place until the pointer leaves.
3. **Names that fail to open after escaping** (A2 re-check P3-1, as reported to this draft; its text was not found in the repository or the pull requests, so the builder confirms the case first): every string the bridge sends to a view goes through `inertBridge`, ids included, so an id or a name holding a character it escapes comes back escaped and no longer names the item. Each item a view can open carries its raw id beside its display form, the raw id is sent back unchanged, and only the display form is escaped. A test opens a page, a document and a workspace whose names hold a bidirectional mark, a control character and a look-alike letter.

**H4: Stop on a workspace the app is not attached to** (W1's tracker row: "Other running rows have no Stop").

1. A running row of the list gets Stop when the app holds the home's key and the key holds `control` (one key per home works at every daemon, 136 S3).
2. The bridge opens a second, short-lived app-socket connection to that daemon with the same key, sends `app.daemon_stop {}`, and closes it. It sends no `driver`, so no seat is claimed. Nothing else is sent on that connection.
3. **Confirmation** (OD-5): when that workspace's summary says tasks are running, one confirmation naming the count, as Stop all has (138a OD-7); none when none run, or for the attached workspace (unchanged).

**H5: Linux.** The app is built and run from source on Linux (WebKitGTK), not released (spec 122 and OD-9).

1. Spike X1 runs on Linux with `app/src-tauri/examples/x1_channel.rs`, and section 6 records it, with 138a's kill criterion: if the 95th percentile from `approval.requested` to the card exceeds 2 s in any hidden state, the bridge's hidden-window refresh (138a §2.4 item 6) is confirmed to run on Linux too.
2. The App Nap opt-out (`nap.rs`) is a no-op off macOS, and says so in a test. The window-title count works; the Dock badge has no Linux counterpart and is skipped without an error.
3. The app's `npm test` and `cargo test` in `app/src-tauri` run in Linux CI (they may already; the slice confirms and adds them if not).

**H6: the live checks on the bundled app.** 138a's tracker rows owe these, each "not verified". They need the operator, a built `Delphi.app` from a release, a real daemon and a real Red card. The builder writes `docs/guides/app-live-checks.md`, a checklist with the commands, and records each result in the named tracker row:

1. pairing by `delphi app` gives `answer` and `control` where the carrier guards the key (#1010's "not verified"; A1's row);
2. one real Red card answered from the app (138a §2.7 item 5; A2's row);
3. Cut 2's check: cancel a running task, Stop all, stop and start a workspace (138a §7 "Live"; L1's row);
4. one real Start through launchd from the bundled app (W1's row);
5. the driver seat live: drive, a console `--take`, the lost line, Take over (D2's row);
6. App Nap held in the bundle while attached and released when not, and the Dock badge and title as macOS draws them (L1's row).

## 3. Authority

What changes:

- **`read` gains reads only**: `app.owed_list`, `history.view`, `app.notes_get`, `app.session_context`, `app.missions_list`, `timer.list`, `org.view`. None starts a model call, a job or a write (section 2.1 item 4). Two of them return the operator's private records to the app (history, the notebook); OD-4.
- **`answer` gains two answers**: `app.decision_resolve` (a Council's choice and other operator decisions, bound by hash) and `app.decisions_review` (an optimistic build's provisional decisions, bound by hash). The answers for spec 098's card kinds go through the existing `app.approval_resolve`.
- **`control` gains** `app.council_start`, `app.council_follow`, `app.session_new`, `app.mission_open`, `app.handoff_resume`, `app.notes_pin`, `app.kb_save`, `app.build_start`, `app.agent_quarantine`, `app.recovery_resume`, `app.recovery_pause`, `app.timer_set`, `app.timer_cancel`.
- **Two new grants, a widening beyond `read`, `request`, `answer` and `control`, said here** (OD-3): `settings` (`app.settings_set` for a fixed list, `app.settings_accept`, `app.settings_dismiss`, `app.session_solo`) and `review` (`app.retro_accept`, `app.retro_reject`, `app.lesson_unteach`, `app.lesson_teach`, `app.pending_pass`, `app.pending_ratify`, `app.pending_discard`). Neither is given at pairing by code; both are given at terminal pairing on the same condition as `answer` and `control` (138a §2.1 item 1: where the carrier sandbox guards the key), else by `delphi app grant <name> settings|review`. A key paired before this spec gains neither by an upgrade (spec 120 §5 item 2).
- **One new sink in the app**: `export_session`, through the label gate at the sink.
- **No new process-start site.** H4 opens a socket connection, not a process.

Each new method, by class:

| Method | Grant | Seat | Class |
| :-- | :-- | :-- | :-- |
| `app.owed_list`, `history.view`, `app.notes_get`, `app.session_context`, `app.missions_list`, `timer.list`, `org.view` | `read` | no | read |
| `app.decision_resolve`, `app.decisions_review` | `answer` | no | answer, bound by hash (138a §2.2 item 4) |
| `app.council_start`, `app.council_follow`, `app.session_new`, `app.mission_open`, `app.handoff_resume`, `app.build_start`, `app.recovery_resume`, `app.timer_set` | `control` | yes, from the first release | starts work or changes the session or mission |
| `app.agent_quarantine`, `app.recovery_pause`, `app.timer_cancel` | `control` | no | stops or narrows (138a §2.3 item 1) |
| `app.notes_pin`, `app.kb_save` | `control` | no | the operator's own write, labelled, raising no trust (OD-5) |
| `app.settings_set` (fixed list), `app.settings_accept`, `app.settings_dismiss`, `app.session_solo` | `settings` | yes | changes a setting |
| `app.retro_accept`, `app.retro_reject`, `app.pending_pass`, `app.pending_ratify`, `app.pending_discard` | `review` | yes | writes rules or the index, as the console's twin |
| `app.lesson_unteach`, `app.lesson_teach` | `review` | no | the operator's own lesson, as `delphi learn` |

How each limit is classed under 137 §2 (rows of 138a §3 that do not change are not repeated):

| Check | Faces | Class | Test |
| :-- | :-- | :-- | :-- |
| a method's grant on the app socket | a process with the operator's reach | a confirmation, as in 138a | AC-1 |
| the grants, the gate file, the key file | an agent with only Delphi's tools, or a seat in either sandbox | **a broker boundary**, kept: no Delphi tool, bridge method or token reaches any method of this spec | AC-1 (extends 138a AC-6) |
| `SETTINGS_FROM_APP` | the app | **a boundary**: no key that widens an agent's authority is settable from the app | AC-12 |
| the decision and review binding (id, hash, still open, one commit) | every client | kept, as the console's | AC-7, AC-13 |
| the nonce and the 500 ms wait in the bridge | script in the main window | hardening, not a boundary: it raises the cost of an answer without a drawn card | AC-17 |
| the navigation guard and the policy | text not typed by the operator | **a boundary**, with 138a AC-5 | AC-16 |
| the export's label gate | a mission's `private` content | **a boundary** at the sink (spec 141) | AC-9 |

What it may never do:

1. **Raise trust or taint by an app act.** Saving, pinning, ratifying held research and accepting a rule leave each item's trust and validation level as the console's twin leaves it: saved and ratified items are "noted, not validated"; nothing becomes validated, trusted or a rule except by the act the console already uses. A `source` card's Trust is 098 R5's act, the operator's keystroke in the app, as 098 R7 allows.
2. **Turn text not typed by the operator into an act.** Council options, proposed rules, held research, URLs and hosts are drawn inert; every act sends ids, indices, fixed words and the operator's typed text. P4's cite inserts a checked pointer, not text.
3. **Reach a console method that 138a AC-12 refuses**, or `agents.unquarantine`, `org.action`, `org.trust`, `bundle.distill`, `shell.run`, `xenia.*`, `ratify.reject`, `permissions.revoke` or `decision.confirm` (AC-3).
4. **Answer from off the machine.** Unchanged from 138a §3 item 3.

**Gate paths.** Every slice that changes `crates/delphi/tests/app_grants.toml` (P1-P6, C1-C3, and P7 for `org.view`) is merged by the operator at a terminal (spec 094; CONTRIBUTING lists `app_grants.toml`). K1, K2, H1-H6 change no gate path. A same-spec bundle may carry up to five of them, so the operator can merge them at one sitting (OD-2).

## 4. Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| S0 | (the spec) | this file, `compiled/`, tracker | (docs) | — | none | the operator's approval |
| P1 | AC-1, AC-2, AC-5, AC-6 (rows 19, 39, 51 read) | `crates/delphi-engine/src/service.rs` (`app.owed_list` from the decision, retro, learn and ratify records with no brief started; `history.view` and `app.notes_get` for the app scope), `crates/delphi-engine/src/app_requests.rs`, `crates/delphi-core/src/app_keys.rs`, `crates/delphi/tests/app_grants.toml`, `app_grants.rs`, `app/src/screens/Work.tsx` (owed in needs-you), `app/src/screens/History.tsx` (new), `app/src/screens/Notes.tsx` (new), `app/src/view.ts`, `app/src-tauri/src/client.rs`, `app/test/` | 280-330 | 5-7 | S0; 138a D2 merged | gate file |
| P2 | AC-1, AC-2, AC-7 (rows 31, 33) | `service.rs` (`app.council_start`, `app.council_follow`, `app.decision_resolve` through `decision.resolve`'s check), `app_requests.rs`, `crates/delphi-core/src/seat.rs` (lists), `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Council.tsx` (start, follow, choose), `app/src/card.ts` (the decision card), `app/src-tauri/src/answer.rs` (`decision_answer`), `app/test/` | 300-350 | 5-7 | P1 | gate file; red-team read |
| P3 | AC-1, AC-2, AC-8 (rows 34, 35, 37, 46) | `service.rs` (`app.session_new`, `app.session_context`, `app.missions_list`, `app.mission_open`, `app.handoff_resume` without `cwd`), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Work.tsx`, `app/src/screens/Missions.tsx` (new), `app/test/` | 280-340 | 5-8 | P1 | gate file |
| P4 | AC-1, AC-2, AC-9 (rows 36, 49, 51 pin, 52) | `service.rs` (`app.notes_pin`, `app.kb_save`), `app_requests.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src-tauri/src/export.rs` (new: `export_session`, the label gate, Downloads, `reveal`), `crates/delphi-engine/src/egress.rs` (`APP_COMMANDS`: the sink), `app/src/screens/Work.tsx`, `app/src/screens/Knowledge.tsx`, `app/src/compose.ts` (the pointer chip), `app/test/` | 300-360 | 5-8 | P1 | gate file; red-team read |
| P5 | AC-1, AC-2, AC-10 (rows 7, 11) | `service.rs` (`app.build_start`, `app.agent_quarantine`), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Work.tsx` (Build), `app/src/screens/Team.tsx` (Quarantine), `app/test/` | 220-280 | 4-6 | P1 | gate file |
| P6 | AC-1, AC-2, AC-10 (rows 8, 9) | `service.rs` (`app.recovery_resume`, `app.recovery_pause`, `app.timer_set`, `app.timer_cancel`; `timer.list` for the app scope), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Work.tsx` (banner, timers), `app/test/` | 220-280 | 4-5 | P1 | gate file |
| P7 | AC-4, AC-11 (rows 3, 26) | `app/src/screens/Work.tsx`, `app/src/work.ts` (delta frames), `app/src/screens/Org.tsx` (new), `app_keys.rs`, `app_grants.toml`, `app_grants.rs` (`org.view` into `read`), `app/test/` | 200-260 | 4-5 | S0 | gate file |
| C1 | AC-1, AC-2, AC-12 (rows 10, 41, 43) | `app_keys.rs` (the `settings` grant), `service.rs` (`app.settings_*`, `app.session_solo`, `SETTINGS_FROM_APP`), `app_requests.rs`, `seat.rs`, `app_grants.toml`, `app_grants.rs`, `crates/delphi/src/main.rs` (`app grant` names; terminal pairing), `app/src/screens/Settings.tsx`, `app/test/`, `docs/reference/` regenerated | 280-340 | 6-8 | P1 | gate file; red-team read |
| C2 | AC-1, AC-2, AC-13 (rows 29, 30) | `app_keys.rs` (the `review` grant), `service.rs` (`app.retro_*`, `app.lesson_*`), `app_requests.rs`, `seat.rs`, `app_grants.toml`, `app_grants.rs`, `crates/delphi/src/main.rs`, `app/src/screens/Lessons.tsx` (new), `app/test/`, `docs/reference/` regenerated | 280-340 | 6-8 | C1 (the grant pattern) | gate file; red-team read |
| C3 | AC-1, AC-2, AC-13 (rows 22, 28) | `service.rs` (`app.pending_*`, `app.decisions_review`), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Review.tsx` (new), `app/test/` | 260-320 | 5-7 | C2 | gate file; red-team read (with C2's, if bundled) |
| K1 | AC-14 | `app/src/card.ts`, `app/src/screens/Card.tsx` (the kind list), `app/src/inert.ts` (IDN forms), `app/src-tauri/src/answer.rs` (the `source` answer shape with `kind`), `app/test/` | 200-260 | 2-3 | H2 if merged first (else K1 adds the nonce for its kind when H2 lands) | 098 A1-S2 and A1-S3 merged (shapes per #1013); red-team read |
| K2 | AC-15 | `app/src/card.ts`, `app/src/screens/Card.tsx` (URL and query items), `app/src-tauri/src/answer.rs` (the `fetch_request` shape), `app/test/` | 240-300 | 4-5 | K1 | 098 A1-S6 merged (with S5 folded in; shapes per #1013); red-team read |
| H1 | AC-16 | `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/lib.rs` (`on_navigation`, new windows refused), `app/src-tauri` tests | 80-140 | 2-3 | S0 | none |
| H2 | AC-17 | `app/src-tauri/src/answer.rs`, `app/src-tauri/src/lib.rs` (`card_nonce`), `crates/delphi-engine/src/egress.rs` (`APP_COMMANDS`), `app/src/screens/Card.tsx`, `app/test/`, `app/src-tauri` tests | 180-240 | 3-4 | S0 | red-team read (with H1's diff) |
| H3 | AC-18 | `crates/delphi-core/src/server.rs` (`methods` in the `app.hello` reply), `app/src-tauri/src/bridge.rs`, `app/src/card.ts`, `app/src/inert.ts` (raw id beside the display form), `app/src/screens/Work.tsx`, `app/src/screens/Activity.tsx`, `app/test/` | 220-280 | 3-4 | S0 | none |
| H4 | AC-19 | `app/src-tauri/src/bridge.rs` (a short-lived keyed connection, `app.daemon_stop` only), `app/src-tauri/src/lib.rs`, `app/src/screens/Workspaces.tsx`, `app/test/workspaces.test.tsx` | 140-200 | 2-3 | S0 | none |
| H5 | AC-20 | section 6 of this file (X1 on Linux), `app/src-tauri/src/nap.rs` (no-op test), `app/src-tauri/src/lib.rs` (no badge off macOS), `.github/workflows/ci.yml` only if the app's tests are not already in Linux CI (a gate path: then its own pull request) | 80-160 | 3-5 | S0 | a Linux machine with a display |
| H6 | AC-21 | `docs/guides/app-live-checks.md` (new), the 138a tracker rows A1, A2, L1, W1, D2 | (docs) | 2-3, plus the operator's time | a release carrying 138a | the operator |
| | **Total** | | | **70-99, plus about 1 h for each of 8 red-team reads** | | |

Eighteen build slices, more than spec 133 §2.3's guidance of about eight. Why it is one spec: spec 146 OD-8 asked for the app's remaining parity work to be "one spec and one decision about its order", and groups P and C together are that gate (146 §2.1). K and H are small and edit the same files as A2 (`Card.tsx`, `answer.rs`), so a separate spec would put two specs on one file. OD-1 offers the split instead.

**Order.**

1. **P1, then P2, P4 and P3**: the six rows with no fallback (19, 39 and 51 in P1; 33 in P2; 36 and 51 in P4; 46 in P3).
2. **P5, P6, P7, then C1, C2, C3.** When all of P and C have merged, every row of 146 §5 that names 138b is closed, and 146's R1 may start (146 §2.1; R1 still waits for every other row).
3. **H1-H4 may run beside P and C** at any time; H2 before K1 if possible.
4. **K1** after 098 A1-S2 and A1-S3 (098 builds S1 first, then S2 and S3 together); **K2** after 098 A1-S6.
5. **H5** when a Linux machine is free; **H6** when a release carries 138a, with the operator.

**Red-team reads** (about 1 h each, outside the slice hours, before merge): **P2** (a new answer path; agent-written options next to choice buttons), **P4** (two writes and a new sink), **C1** (a new grant; the fixed list must hold nothing that widens authority), **C2** and **C3** (the `review` grant writes rules and the index, which spec 120 §5 says needs its own red-team pass; one read covers both when they are bundled), **K1** (a trust-raising answer; IDN and look-alike hosts), **K2** (an egress approval; URL and query spoofing; a query item passed off as a URL or the reverse; the ticks to indices mapping), **H2** (the answer path's nonce, read with H1's policy). Fixtures: a Council option, a proposed rule, a held entry, a host and a URL that each try to become an answer or markup; an agent span calling each new method; a replayed answer and a replayed nonce; a settings key that widens authority.

## 5. Acceptance criteria

1. **AC-1 (grants):** each method of section 3 is listed under the grant section 3 names, and only there, in `GRANTS` and `app_grants.toml`; a key without that grant is refused, and gains it at the next call after `delphi app grant`; a key revoked between two calls of each new acting method on one open connection is refused at the second; each call writes `app.request` with the key's name, method, ids and outcome and no text; an agent with only Delphi's tools reaches none of them through any tool, the bridge or the host socket (138a AC-6's test extended); `settings` and `review` are given at terminal pairing only where the carrier guards the key, never at pairing by code, and no upgrade gives them.
2. **AC-2 (the seat):** every method section 3 marks "yes" is in `seat::SEAT_ONLY` and `seat::FENCED` and is refused without the seat from its first release; its generation check and its commit share the seat's lock; every method marked "no" is answered without the seat.
3. **AC-3 (nothing else):** with every grant of this spec and the seat, the app socket refuses every method 138a AC-12 lists, and `agents.unquarantine`, `org.action`, `org.trust`, `bundle.distill`, `shell.run`, `xenia.attest.prepare`, `xenia.attest.decide`, `xenia.quarantine`, `ratify.reject`, `permissions.revoke`, `decision.confirm` and `settings.set`.
4. **AC-4 (live text):** a running task's `delta.frame` text is drawn under its row, appended only, at most once per animation frame (once per 100 ms and with no caret animation under reduce motion), bounded to its last 20,000 characters with the count of earlier ones, inert, and replaced by the finished reply.
5. **AC-5 (owed):** needs-you lists waiting proposals, proposed rules, staged learn notes and open operator decisions read-only, each with where to act; `app.owed_list` starts no brief, job or model call; the badge and the window title count cards only.
6. **AC-6 (history and notebook):** the History view shows `history.view`'s records inert and offers no export, copy-to-page or save; with history off it says so and shows nothing else; the notebook view shows the notebook's text without its front matter, inert.
7. **AC-7 (Councils):** `app.council_start` starts the console's Council with the typed proposition and tier; `app.council_follow` starts the verdict's steps, with `option` for an escalated Council, and not twice without `again`; a Council's choice is answered with `app.decision_resolve` bound by its hash, refused when expired, already answered (by the console or the app), or its hash changed; of a console and an app answer at once, exactly one commits; options render inert and a click sends ids only; the choice buttons ignore input for 500 ms after drawing and a layout change.
8. **AC-8 (sessions, missions, handoff):** `app.session_new` begins a new session and the view clears only on `session.started`; `app.session_context` returns the console's report; `app.mission_open` reopens a listed mission and refuses a held one; `app.handoff_resume` takes no folder and resumes the handoff of the mission's own project; each sets `by: app:<key name>`.
9. **AC-9 (pin, save, export, cite):** `app.notes_pin` appends to the same notebook file in the console's format, with a pointer and a hash for a document pin and control characters removed; `app.kb_save` imports a reply found by task id, or a dropped regular `.md` file the user owns under the size limit, labelled `operator-imported summary · not yet checked`, and raises no trust or validation level; a dropped file of another type, a link, or one over the limit is refused; `export_session` is a registered sink that passes the label gate, writes into Downloads only, and never includes history records or the app key; "Cite in prompt" inserts only a pointer that passes the pointer check, and a pointer holding whitespace, control or bidirectional characters is refused.
10. **AC-10 (work controls):** `app.build_start` starts the console's build with `optimistic` only when ticked; `app.agent_quarantine` quarantines a role as the console does, and the app has no unquarantine; after a restart the banner offers Resume and Leave paused and never acts on its own; timers are listed, set (with the seat) and cancelled (without it) through the console's paths.
11. **AC-11 (org):** the Org view shows `org.view`'s bundles, goals, perspectives, open items and trust, inert, and offers no change.
12. **AC-12 (settings):** `app.settings_set` accepts `pace`, `reduce_motion` and `role_tier.<role>` only, and refuses every other key; a test enumerates `settings.set`'s keys and fails if any key on the app's list widens authority (permissions, approval mode, budgets, sandbox, egress, trusted sources, connectors, MCP, harness, history, private-read); a proposed setting whose key is off the list cannot be accepted or dismissed from the app and says where to do it; `app.session_solo` narrows as `/solo` does.
13. **AC-13 (review):** proposed rules are accepted (with scope) and rejected through the console's paths; a lesson is unteached through `delphi learn unteach`'s path and its history shown; a typed lesson is accepted at once in the workspace scope with `by: app:<key name>` and the form is never pre-filled; held research is passed, ratified (noted, not validated) or discarded through the console's paths; a provisional decision is kept or reverted bound by its hash, and refused when the hash changed.
14. **AC-14 (`source` card):** the card shows the host in ASCII, and for an IDN its punycode and Unicode forms side by side, with counts and no page text; claims open only in a separate view labelled untrusted; the bridge sends only `{"choice": "trust", "kind": "<kind>"}` with a kind from the closed list, `{"choice": "reject"}` or `{"choice": "not_now"}`, and refuses another shape for this kind; no kind is preselected and Trust cannot be sent without one; no button is focused or answers on Enter.
15. **AC-15 (`fetch_request` card):** at most 10 items in all are shown, each marked in words as a web address or a search query; a URL is shown in full and in ASCII with marks, and one with a query string, a fragment or a path over 120 characters is marked; a query item shows its exact query string, never shortened silently, and its provider; every item starts unticked; the answer is the ticked indices in ascending order over the one list, or `decline`, built from the ticks, never from a URL or query string; "approve" with no tick cannot be sent; each tick re-arms the 500 ms guard.
16. **AC-16 (policy and navigation):** the policy holds `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'` and `frame-src 'none'`, still no `unsafe-inline` or `unsafe-eval` in a script source and no remote source; the main window refuses navigation to any origin but its own and refuses new windows; an external link opens only through `open_url`.
17. **AC-17 (nonce):** `answer` and `decision_answer` are refused without a nonce issued for that card and hash, with a used, unknown or other card's nonce, and with one issued less than 500 ms before; a nonce works once; nonces are never written to disk or a log.
18. **AC-18 (wording, rows, ids):** with a daemon whose `app.hello` lacks `app.approval_resolve`, the card says to update the daemon whatever the key holds; with a daemon that has it and a key without `answer`, it says how to grant it; no list row moves while the pointer is over the list or within 1 s of a click, and new rows wait behind one line; a page, a document and a workspace whose names hold a bidirectional mark, a control character and a look-alike letter each open.
19. **AC-19 (Stop elsewhere):** a running row of the list not attached shows Stop for a key holding `control`; Stop opens one connection with the home's key, sends `app.daemon_stop` and nothing else, claims no seat and closes; it confirms once, naming the count, only when that workspace's summary shows running tasks.
20. **AC-20 (Linux):** section 6 holds X1's Linux result with the kill criterion applied; `nap.rs` is a no-op off macOS; no badge call fails off macOS; the app's tests run in Linux CI.
21. **AC-21 (live):** each of H6's six checks is recorded in its tracker row with the date, `delphi --version`, the app's version and the outcome, or "not run" with why.
22. **AC-22 (every new view):** every view of this spec passes 138a AC-5 (text not typed by the operator renders inert; acting commands only from their named buttons, the static test extended) and AC-9 (nothing moves under reduce motion).

## 6. Observed premises

**Read from the code on main (94a21b53), not run:**

| # | Premise | Where |
| :-- | :-- | :-- |
| P1 | every console method a gap row needs exists and needs the console scope: `council.start`, `council.follow`, `decision.resolve`, `session.new`, `session.context`, `mission.open`, `handoff.resume`, `build.start`, `agents.quarantine`, `recovery.resume`, `recovery.pause`, `timer.set`, `timer.list`, `timer.cancel`, `history.view`, `org.view` | `crates/delphi-engine/src/service.rs` (the dispatch match) |
| P2 | `decision.list` starts a brief for each plain card decision when it is read, so it cannot join `read` as it is | `service.rs` (`decision_list`, `spawn_brief`) |
| P3 | the console's notebook (`/pin`, `/notes`) and `/save` are not daemon methods: the console writes the notebook file itself and runs `delphi kb import` | `ui/src/research.ts` (`pin`, `readNotes`), `ui/src/save.ts`, `ui/src/app.tsx` |
| P4 | `handoff.resume` takes the console's `cwd`; `pending.ratify` and `pending.discard` take a `rel`; `decisions.review` is bound by `payload_blake3` | `ui/src/run.ts`, `ui/src/decisions.ts` |
| P5 | the seat lists: `session.new`, `session.solo`, `settings.*`, `retro.accept`, `retro.reject` and `pending.*` are seat-only for a console; `timer.set` and `timer.cancel` are fenced, not seat-only | `crates/delphi-core/src/seat.rs` (`FENCED`, `SEAT_ONLY`) |
| P6 | the app's policy is `default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; connect-src ipc: http://ipc.localhost`, and no `on_navigation` handler exists | `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/` |
| P7 | the app already has one sink, `export_page` and `print_page`, through `page_gate` | `crates/delphi-engine/src/egress.rs` (`APP_COMMANDS`) |
| P8 | spec 098's per-kind answers are not built: `app.approval_resolve` takes the four fixed answers | 098 §20.10; 138a A2's tracker row |

**No spike gates this spec's first slices.** H5 runs X1 on Linux (138a §6's probe, unchanged) and records it here; nothing else depends on its result. The X2 spike (notifications) moved to spec 138c with its item (section 10).

## 7. Verification plan

| Criterion | Test or check |
| :-- | :-- |
| AC-1 | `crates/delphi/tests/app_grants.rs` (the table equals the file); `app_keys::tests::spec_138b_ac_1_each_method_is_under_its_grant_only`; `app_keys::tests::spec_138b_ac_1_settings_and_review_follow_the_terminal_pairing_rule`; `crates/delphi-engine/tests/app_socket.rs::spec_138b_ac_1_a_revoke_between_two_calls_refuses_the_second` (one case per new acting method); `service::tests::spec_138b_ac_1_every_new_act_writes_app_request_without_text`; `daemon.rs::spec_138a_ac_6_an_agent_with_only_delphi_tools_reaches_no_app_method` (extended to every method of this spec) |
| AC-2 | `seat::tests::spec_138b_ac_2_new_app_methods_are_on_the_seat_lists`; `app_socket.rs::spec_138b_ac_2_seat_methods_are_refused_without_the_seat_and_others_are_not` |
| AC-3 | `app_socket.rs::spec_138b_ac_3_every_grant_and_the_seat_reach_no_other_console_method` |
| AC-4 | `app/test/work.test.ts::spec 138b AC-4 live text is appended, bounded, inert and replaced by the reply`; `app/test/motion.test.tsx::spec 138b AC-4 live text under reduce motion` |
| AC-5 | `service::tests::spec_138b_ac_5_owed_list_starts_no_brief`; `app/test/work.test.ts::spec 138b AC-5 owed items are listed read-only with where to act and the badge counts cards only` |
| AC-6 | `app/test/history.test.tsx::spec 138b AC-6 history is inert, read-only and never exported`; `app/test/notes.test.tsx::spec 138b AC-6 the notebook is shown without front matter` |
| AC-7 | `service::tests::spec_138b_ac_7_app_council_start_and_follow_are_the_consoles`; `service::tests::spec_138b_ac_7_an_app_decision_answer_is_bound_like_the_consoles` (expired, answered, changed hash); `service::tests::spec_138b_ac_7_of_a_console_and_an_app_choice_exactly_one_commits` (20 rounds); `app/test/council.test.tsx::spec 138b AC-7 options render inert and a choice sends ids only` |
| AC-8 | `service::tests::spec_138b_ac_8_session_mission_and_handoff_twins` (a held mission refused; no folder taken); `app/test/work.test.ts::spec 138b AC-8 the view clears only on session.started` |
| AC-9 | `service::tests::spec_138b_ac_9_notes_pin_writes_the_consoles_format`; `service::tests::spec_138b_ac_9_kb_save_is_labelled_and_raises_nothing`; `service::tests::spec_138b_ac_9_kb_save_refuses_a_link_another_type_or_a_large_file`; `app/src-tauri` `export::tests::spec_138b_ac_9_export_passes_the_label_gate_and_leaves_out_history_and_the_key`; `egress::tests::every_command_that_hands_text_out_is_registered` (existing, gains `export_session`); `app/test/compose.test.ts::spec 138b AC-9 cite inserts a checked pointer only` |
| AC-10 | `service::tests::spec_138b_ac_10_build_quarantine_recovery_and_timers_are_the_consoles`; `app/test/work.test.ts::spec 138b AC-10 the restart banner never acts on its own` |
| AC-11 | `app/test/org.test.tsx::spec 138b AC-11 the org view is read-only and inert` |
| AC-12 | `service::tests::spec_138b_ac_12_settings_from_the_app_is_a_fixed_list`; `service::tests::spec_138b_ac_12_no_key_on_the_list_widens_authority` (enumerates `settings.set`'s keys); `app/test/settings.test.tsx::spec 138b AC-12 a proposal off the list says where to act` |
| AC-13 | `service::tests::spec_138b_ac_13_review_twins_are_the_consoles` (retro, unteach, teach, pending, decisions review); `app/test/lessons.test.tsx::spec 138b AC-13 the typed lesson form is never pre-filled` |
| AC-14 | `app/test/card.test.ts::spec 138b AC-14 a source card shows counts and the host forms and no page text`; `app/src-tauri` `answer::tests::spec_138b_ac_14_a_source_answer_has_only_its_shape_and_trust_needs_a_kind` |
| AC-15 | `app/test/card.test.ts::spec 138b AC-15 every item starts unticked and urls and queries are marked as such`; `app/test/card.test.ts::spec 138b AC-15 a query item shows its exact string and its provider inert`; `answer::tests::spec_138b_ac_15_a_fetch_request_answer_is_ascending_indices_or_decline` |
| AC-16 | `app/src-tauri` `answer::tests::spec_138b_ac_16_the_policy_has_the_added_directives` (beside 138a's `spec_138a_ac_5_the_csp_allows_no_inline_or_remote_script`); `tests::spec_138b_ac_16_navigation_away_and_new_windows_are_refused` |
| AC-17 | `answer::tests::spec_138b_ac_17_an_answer_needs_a_fresh_nonce_for_its_card_used_once`; `answer::tests::spec_138b_ac_17_a_nonce_under_500_ms_is_refused` |
| AC-18 | `app_socket.rs::spec_138b_ac_18_hello_lists_the_methods_the_key_may_call_here`; `app/test/card.test.ts::spec 138b AC-18 an older daemon says update whatever the key holds`; `app/test/rows.test.tsx::spec 138b AC-18 rows do not move under the pointer`; `app/test/open.test.tsx::spec 138b AC-18 escaped names open` |
| AC-19 | `app/src-tauri` `bridge::tests::spec_138b_ac_19_stop_elsewhere_sends_daemon_stop_only_and_claims_no_seat`; `app/test/workspaces.test.tsx::spec 138b AC-19 stop elsewhere confirms only when tasks run` |
| AC-20 | section 6 read in H5's pull request; `nap::tests::spec_138b_ac_20_nap_is_a_no_op_off_macos`; the Linux CI job's log |
| AC-21 | the tracker rows A1, A2, L1, W1 and D2 of 138a, as H6 records them |
| AC-22 | `app/test/call-sites.test.ts` (every new acting command at its named buttons only); `app/test/motion.test.tsx::spec 138b AC-22 no new view moves under reduce motion`; `app/test/inert.test.ts::spec 138b AC-22 hostile text is inert in every new view` |
| Gates | `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo run -q --locked -p delphi -- lint --repo .`, the app's `npm test` and `cargo test` in `app/src-tauri` |

## 8. What is not verified

1. **The methods and parameters of section 2** were read from `service.rs` and `ui/src`, not called from the app. A builder confirms each before its slice, and a parameter the console passes that is not an id or typed text (as `handoff.resume`'s `cwd`) is replaced as section 2.1 item 1 says.
2. **The A2 re-check's P3-1** (escaped names that fail to open) reached this draft as a one-line summary; its text was not found in the repository or in the pull requests' bodies and comments. H3 states the likeliest cause, and its builder confirms the case before fixing it.
3. **Spec 098's card payloads** are not built (098 A1-S2, S3, S6), and the shapes this spec draws come from 098's owner's PR #1013 (merged). K1 and K2 follow whatever those slices write; a difference is a 098 question first.
4. **Whether `frame-ancestors` holds** in the policy Tauri injects, on macOS and Linux.
5. **The hours** are guesses for a builder who knows the code. The 146 §5.1 guesses for the 18 rows add to 29-44 h; this spec's P group is 32-46 h, the difference being P2's decision answer and the shared plumbing of section 2.1.
6. **That the app is the interface in use.** 138a §2.7's counts measure it; this spec adds no measure.
7. **#1010 and #1011** were open pull requests when this was written; the operator had asked for both to merge.

## 9. Decisions for the operator

**Decided 2026-12-05.** The operator's words, verbatim: "for 138b and 1015 follow the current recommendations". Each open question below is decided as its recommendation:

- **OD-1, decided:** split by readiness. 138b holds P, C, K and H (18 slices, 70-99 h); the rest of 138a §10 goes to a later spec 138c (section 10).
- **OD-2, decided:** P, C, K and H do not wait for 138a §2.7's counts; 138c does, with 138a §2.7 item 4's tripwire. Gate-file slices merge as same-spec bundles of up to five.
- **OD-3, decided:** two new grants, `settings` and `review`, each with its own red-team read; given at terminal pairing on the same carrier condition as `answer` and `control`, else by `delphi app grant`; never at pairing by code. No `curate`.
- **OD-4, decided:** history and the notebook are read under `read`; history stays out of every export.
- **OD-5, decided:** Stop on a non-attached workspace confirms once, naming the count, only when its summary shows tasks running; pin and save are under `control`.
- **OD-6, decided:** `/attest` stays at a terminal; 146 §5.1 row 27 becomes a `terminal` row by an amendment to 146.
- **OD-7, decided:** Export writes to Downloads, shown with `reveal`; no plugin.
- **OD-8, settled by spec 098's owner** (PR #1013, merged), not an operator decision: see its row.
- **OD-9, decided:** Linux is measured and fixed only (H5); no Linux release.
- **OD-10, decided:** a cross-family Panel with Strategist and Red-Team seats reads this spec before approval. **Panel review requested 2026-12-05; approval follows the operator's reading of its result.** Until then the spec stays PROPOSED (`status: draft`).

The original questions, with the recommendations as they were proposed:

| OD | Question | Recommendation (decided as written, 2026-12-05, except OD-8) | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | 138a §10 listed about 45-65 h of richer controls for 138b, and spec 146 added 18 gap rows. Keep all of it in one spec, or split? | **Split by readiness.** 138b holds parity (P, C), the 098 cards (K) and hardening (H): 18 slices, 70-99 h. Notifications and their spike X2, the activity feed with undo, batch answers, the execute preview, trust profiles and the merge classifier go to a spec 138c, written after 138a §2.7's counts as 138a §10 said (section 10). Alternative, closer to spec 133 §2.3: 138b holds only P and C (10 slices) and K and H become 138c's first groups. | proposed: yes | none |
| OD-2 | 138a §10 said 138b is written after Cut 2 and two weeks of 138a §2.7's counts, with a tripwire if the app answers under a quarter of cards. Build 138b before the counts? | **Yes for P, C, K and H; no for 138c.** P and C gate the console's retirement (146 OD-8), K is 098's need, H is hardening; none is a bet on the app being used. The tripwire applies to 138c. Merge the gate-file slices as same-spec bundles of up to five, so the operator merges them at few terminal sittings. | proposed: yes | P1-C3 |
| OD-3 | Settings and the review acts (rules, lessons, held research, provisional decisions) need authority the four grants do not give. Two new grants as spec 120 §5 foresaw, or fold them into `control`? | **Two new grants, `settings` and `review`**, each with its own red-team read, given at terminal pairing on the same carrier condition as `answer` and `control`, and by `delphi app grant` otherwise; never at pairing by code. They write what the operator alone writes today, so the operator should be able to keep a key that drives work without them. (`curate` is not needed by any row and is not added.) | proposed: yes | C1, C2, C3 |
| OD-4 | History records and the mission notebook are the operator's private records. Under `read` (which pairing by code also gives) or only for a key holding `control`? | **Under `read`.** The app runs on this machine as the operator, already reads private knowledge-base entries under `read`, and draws everything inert; history stays out of every export (AC-6). | proposed: yes | P1, P3 |
| OD-5 | Stop on a workspace the app is not attached to: confirm or not? And pin and save: under `control`, or the `review` grant? | **Confirm once, naming the count, only when its summary shows tasks running** (the rule of Stop all; the operator cannot see those tasks from the list). **Pin and save under `control`:** they write the operator's own notebook and a "not yet checked" entry and raise no trust. | proposed: yes | H4, P4 |
| OD-6 | `/attest` (146 row 27) is a Xenia attestation with its own code. Build it in the app, or keep it at a terminal? | **Keep it at a terminal**, as the steward's signing already is (146 row 25), by an amendment to 146 §5.1 that classes row 27 `terminal` (146 §2.1 item 4's rule for a changed row). | proposed: yes | 146 R1 |
| OD-7 | Where does Export write: Downloads with no plugin, or a save dialog (the Tauri dialog plugin, which amends spec 111 §2 and passes the dependency gate)? | **Downloads**, named for the mission and the time, then shown with `reveal`. No plugin. | proposed: yes | P4 |
| OD-8 | Spec 098's shapes: the `kind` in a trust answer, and whether any `fetch_request` item starts ticked. | **Settled by spec 098's owner, not an operator decision** (PR #1013, merged): the trust answer is `{"choice": "trust", "kind": "<kind>"}`, checked against a closed list with no default; every item starts unticked; S6 follows no redirects. K1 and K2 are written to it (section 2.4). Not an open question here; a change belongs in 098. | — | none |
| OD-9 | Linux: measure and fix only, or release the app on Linux? | **Measure and fix only** (H5). A Linux release amends spec 122 and is its own spec. | proposed: yes | H5 |
| OD-10 | Approve this spec, and with what review? | **A cross-family Panel with Strategist and Red-Team seats** before approval (spec 133 §2.3 rule 5: it has an Authority section and two new grants), its record committed under `missions/`; then the operator's approval. | — | all |

## 10. Deferred to spec 138c

Spec 138c is written after 138a §2.7's counts (the forecast is checked on 2027-01-15), and 138a §2.7 item 4's tripwire applies to it. None is built or approved by this spec. The hours are 138a §10's.

| Item | From | Hours (guess) |
| :-- | :-- | --: |
| Spike X2: OS notifications from the unsigned app (the prompt, the permission across an app update, a click focusing the window; `org.freedesktop.Notifications` on Linux), with 138a §10's kill criterion | 138a §10 | 2-3 |
| Notifications for a waiting card (the Tauri plugin amends spec 111 §2), shaped by X2 | 138a §10; 136 §3.7 item 4 | 6-9 |
| An activity feed of what agents did since the operator last looked, with one-click undo where an act has an undo | 138a §10 (plan E1) | 8-12 |
| Batch answers: one tier, one origin, never Red, each item in daemon-built text | 138a §10 (plan E2) | 5-7 |
| "What this will execute" on merge and run cards | 138a §10 (plan E4) | 5-7 |
| Per-project trust profiles and the merge classifier, if the counts show merge cards are the friction | 138a §10 (plan 4.3, 4.7, E3) | 4-6 |
| **Subtotal** | | **30-44** |

138a §10's other three items are in this spec: settings (C1), curation and review (C2, C3), and the typed-lesson composer (C2).

## 11. Review

None yet; a cross-family Panel was requested on 2026-12-05 (OD-10, decided), and its record will be committed under `missions/` and cited here. This is a draft by the architect seat in a Claude Code session, 2026-12-05, from: spec 138a (all of it, and §10), spec 146 §2.1 and §5, spec 098 §20.3 and §20.10 and `missions/2026-12-05-098-a1-build/build-plan.md` (which counts the app's half of 098 here, "~3-5" h), the tracker rows `missions/2026-10-23-foundational-design/tracker/138a/*.md`, and the bodies of pull requests #989, #990, #991, #992, #1010 and #1011. Spec 136 §3.7 item 4 (notifications) and spec 137 §5.2 trim 1 (the typed lesson, via 138a §10) are the only items those specs left to 138b; both are placed (138c and C2). OD-10 asks for a Panel before approval.
