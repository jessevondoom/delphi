---
id: spec-138b-the-app-control-plane-cut-2-parity-with-the-console-research-cards-and-hardening
title: "138b: The app control plane, cut 2: parity with the console, research cards, and hardening"
author: architect
timestamp: "2026-12-05T00:00:00Z"
status: approved
approved_by: "operator (2026-12-05); amendment 138b-A8 (§19) and erratum E1 (§19.16): operator (2026-12-13); erratum E2 (§19.17): operator (2026-12-14); amendment 138b-A9 (§20): operator (2026-12-15), \"1253 is approved with your suggestions.\"; erratum 138b-A9-E4 (§20.17): operator (2026-12-18), \"approve 138b-A9-E4\""   # "B, keep private, approve 138b" (B is the private offer defaulting to yes at terminal pairing on a proven setup; keep private is the grant's name); 138b-A8: "i approve 138b-A8, merge 1192"; 138b-A8-E1: "1200 is approved and merge 138b arratum PRs as ready"; erratum E2: "1214 and 1215 are approved as erratta specs" ; amendment 138b-A10 (§21): operator 2026-12-23, at 6c0ad0490, PR #1437, "Approve all three, merge 1429, 1437, 1436 and 1435"; erratum 138b-A10-E1 (§22): operator 2026-12-24, at 5ff685781, PR #1443, "approve and merge 1440, 1441, 1442, 1443 and 1444, colours and fonts"; erratum 138b-A10-E2 (§23): operator 2026-12-24, at 7d90b088b, PR #1453, "approve both, merge 1453 and 1454 once checks pass"
reviewed_by: []   # Council t_0013 (2026-12-05; architect on claude, strategist on openai, red-team abstained) read the first draft; its record is committed as missions/2026-12-03-app-control-plane-138a/councils/002-council-review-of-spec-138b.md and its changes are folded in. A red-team seat then read the full text at ded0c990 ("do not approve", two P0s) and its findings are folded in (section 11). Neither is cited here: the Council record predates the independence line, and the red-team read is a single seat.
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # the methods named here were read from the code on main at 94a21b53 (section 6) and from `ui/src`, not run against the app; six engine facts are left to build-time checks (section 6, B1-B3 and B5-B7; B4 is answered); the hours are provisional and re-estimated after the first parity slice
source_mission: 2026-11-22-app-control-plane
tags: [spec, app, control-plane, parity, console-retirement, grants, cards, hardening]
---

# Spec 138b: The app control plane, cut 2

> **Status: approved** by the operator on 2026-12-05: "B, keep private, approve 138b". The operator asked for it the same day ("merge 1010 and 1011, and draft the 138b spec") and decided its open questions as recommended ("for 138b and 1015 follow the current recommendations"; section 9). Council t_0013 then read it (both answering seats: approve with named changes), and the operator reopened OD-4 and asked for the Council's changes to be folded in, in these words, quoted as given (the stray closing quotation mark is theirs [sic]): "reopen OD-4 with a private-read grant, fold in the Council's changes" but if it introduces undue friction we'll roll back this change too". A red-team read of the full amended text followed ("do not approve", two P0s), then a re-check ("approve once one P1 is fixed"); all are folded in (section 11). The operator's final answer settled the `private` offer's default (yes, OD-4) and the grant's name (`private`), and approved the spec.
> **Builds on (on main):** spec 138a, every slice built and merged: A1 and C1 (#972), A2 (#990), L1 (#991), W1 (#992), D1 (#989), D2 (the composer and Take over, #1011), and the carrier-sandbox proof (#1010). Spec 146 (retire the Ink console; its parity checklist, section 5). Spec 098 amendment A1 (§20), with the card shapes settled by its owner in #1013 (merged).
> **Waits on (not on main):** spec 098 A1-S2 and A1-S3 (built together, after S1) for slice K1; 098 A1-S6 (into which S5, recall queries, is folded) for K2. **A spec 146 amendment** (section 2.6), as its own spec pull request: chat gains `/settings`, `/pace` and `/attest`, row 19 is corrected, and 146 R1's gate gains per-row evidence and an operator rehearsal.
> **Amends, on approval:** spec 120 §5 (three new grants, `settings`, `review` and `private`, named with their methods, as its item 1 requires; OD-3, OD-4); spec 138a §2.5 item 5 (a connection that never claimed the seat is refused `driver_seat_required`, as D1 built); spec 138a §2.2 A2 item 7 (one non-typed string may reach the composer: a checked pointer the operator chose, P4b); spec 138a §10 (replaced by this spec and by spec 138c, section 10); spec 102 §5.1 (the operator's own read-only history view may also be drawn by the app, under `private`); spec 116 §6 (consolidation proposals, which move memory notes, may be answered from the app under `review`) and spec 052 §3.3 (the daily digest's items, acquisitions and the accept-all card among them, may be answered from the app, split between `answer` and `review` by what each choice does, section 2.2 P2); spec 129 OD-8 (the operator's typed lesson may come from the app, as 138a §10 foresaw).
> **Leaves for spec 138c:** section 10 (notifications, the activity feed and undo, batch answers, the execute preview, the merge classifier), written after 138a §2.7's counts (OD-1, OD-2).
> **Amendment 138b-A1, §12 (operator, 2026-12-06):** the five corrections spec 146 §12.7 lists: chat `/attest` is `delphi kb attest`, not the Xenia signing card; row 28's terminal fallback is chat `/validate`; a halt at the checkpoint leaves rows 34, 35 and 37 closed; `private` is needed for all six no-fallback rows; C1's `SETTINGS_FROM_APP` is `settings_narrow::allowed`, shared with chat. §12 governs where it differs from sections 1 to 11.
> **Amendment 138b-A2, §13 (operator, 2026-12-06):** §2.3 C3 item 3's last sentence about row 27 now matches §12.2 item 1: `delphi chat` has no `/attest` yet, and `delphi kb attest` is its terminal command. Resolves OQ-A1-2. §13 governs where it differs from sections 1 to 12.
> **Amendment 138b-A6, §17 (operator, 2026-12-12; approved):** P6 is narrowed to the restart banner for tasks (no app timers, per 146-A4), and Resume and Leave paused are bound to what was drawn. §17 governs where it differs from sections 1 to 16.
> **Amendment 138b-A7, §18 (operator, 2026-12-12; approved):** P4b as built, with the operator's decision on who may hand the daemon a dropped file; and two new slices, P8 (row 40, Settings) and P9 (row 53, research), that bring those rows into the app in the prototype's layout. §18 governs where it differs from sections 1 to 17.

---

## 1. Scope and objectives

The operator's goal is unchanged from 138a (2026-11-21): the desktop app becomes Delphi's primary human interface. 138a gave it the minimum: answer any card, stop work, see work, drive, start a workspace. Spec 146 decided to delete the Ink console once nothing it does is lost, and listed what the app still lacks (146 §5.1): 18 gap rows, plus 8 rows it assigned to "138b's listed items" (146 §5.2). Its OD-8 put the 18 gaps into this spec as its first group (146 §5.4).

This spec holds four groups:

1. **P: parity with the console** (section 2.2). The 18 gap rows of 146 §5.4, in eight slices. The six rows with no fallback once `ui/` is gone (146 §5.2: rows 19, 33, 36, 39, 46, 51) are built first, after the security prerequisites. Row 19 is wider than 146 recorded: the console's decisions pane is also the only place to answer decisions agents raise and digest items (section 2.2, P2; section 2.6).
2. **C: the rows 146 already assigned to 138b** (section 2.3): settings (rows 10, 41, 43), lessons and the typed lesson (rows 29, 30), provisional decisions (row 22) and held research (row 28). Row 27 (`/attest`) stays at a terminal, through a chat command the 146 amendment adds (section 2.6; OD-6).
3. **K: two new card kinds for spec 098** (section 2.4): `source` and `fetch_request`. The daemon side is 098's.
4. **H: hardening and live checks** (section 2.5): the content security policy, a navigation guard and inert-rendering regressions (first, before any new view); a per-item nonce for every bound act; card and list fixes; Stop on a workspace the app is not attached to; Linux; the live checks and the operator's rehearsal on the bundled app.

**The `private` grant is required for five of the six no-fallback rows** (19, 36, 39, 46, 51: the decision bodies, the export, History, the handoff body and the notebook); only row 33's Follow works without it. If the operator declines `private` at pairing, those workflows do not work in the app until `delphi app grant <name> private`. H6's rehearsal records whether `private` was granted. The friction rollback target stays `control` (OD-4).

**The retirement's critical path** is H1, H2, H3, the parity group, C, and H6's rehearsal, plus the 146 amendment. K1, K2, H4, H5 and spec 138c are off it: none of them blocks 146 R1.

### 1.1 Non-goals

- **No local defence beyond the host agent's** (137 §2 item 1, unchanged): no arming, no daemon dialog, no typed code before an answer.
- **No new remote channel.** Everything here is the app talking to a daemon on this machine over the app socket (spec 120 §3).
- **No console token for the app, and no generic pass-through.** Each act is its own `app.*` method in the gate file (section 1.3).
- **Nothing on the app socket outside the gate file.** The set of methods the app socket accepts equals the gate file's list (AC-3).
- **No claim that an act came from a human.** Nothing here proves that the operator typed a string or clicked a button: the static call-site test and H2's nonce raise the cost of a scripted act in the main window, and do not authenticate one (section 3).
- **No daemon logic for spec 098's cards** (098 A1-S2, S3, S6).
- **No Linux release** (spec 122; OD-9). **No Apple code signing.**

### 1.2 Simpler alternative considered

- **Alternative:** close the 18 gap rows by amending spec 146 to class each as `terminal`, pointing at `delphi chat` or a CLI command, and build nothing.
- **Why rejected:** six rows have no terminal fallback once `ui/` is deleted (146 §5.2), and raised and digest decisions have no answer surface but the console's pane (section 6, P10), so they would be lost, not moved. It is taken for `/attest` only (OD-6), and for the settings the app may not change (section 2.3), each with a chat command the 146 amendment adds.

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional, as 138a | one `app.*` twin per console act, each listed under one grant in the gate file, each calling the console method's engine path, through 138a §2.1 item 6's dispatch | the criteria of section 5 and the gate-file test |
| B | constraint removed: "one method per act" | one `app.console_call {method, params}` with an allowlist in code | rejected: the gate file would list one row for many acts, and a console method's parameters (paths, `cwd`, free text) would reach the app unreviewed |
| C | inversion: the app drives `delphi chat` | the app runs `delphi chat` in a hidden pseudo-terminal and types slash commands | rejected: a process-start site per act, text parsing as the interface, answers from a terminal nobody saw |

Chosen: A. Flagged by the guard: none.

## 2. Design

### 2.1 Rules every new method follows

1. **A twin of a console act.** Each `app.*` method calls its console twin's engine path, with `by: "app:<key name>"` on the engine's event, and takes only ids, content hashes, fixed words and text typed into an app form (spec 120 §4.2 rule 1). It never takes a path, a folder, Markdown or a label from the webview. Where the console method takes a path (`handoff.resume`'s `cwd`, `pending.ratify`'s `rel`, `/save`'s file), the daemon maps an id to it, uses the mission's own folder, or the bridge supplies a path from a native drop (P4b). Every id is checked against its form (a fixed alphabet and length) before use.
2. **One grant each, through 138a's dispatch.** Each method is listed under exactly one grant in `GRANTS` and `crates/delphi/tests/app_grants.toml`, and goes through 138a §2.1 item 6's dispatch: the key's grants are read again at every call, and `app.request` is written with the key's name, the method, the ids and the outcome, never text (AC-1).
3. **Reading a body is its own method.** A view that shows an item's body (a handoff, a proposed rule or an accepted lesson, a held research entry, a setting proposal, a raised or digest decision, a timer's prompt) reads it through a named read method with one grant and a gate-file row (section 3's table). **A body that can quote the operator's words is under `private`**; lists under `read` carry kinds, ids, ages, counts and daemon-built fixed labels only.
4. **The seat rule.** A method that starts or queues work, or changes the session, the mission or a setting, is on `seat::SEAT_ONLY` and `seat::FENCED` from its first release, as `app.task_submit` is (138a §2.5 item 5): refused without the seat, and its generation is checked at commit under the seat's lock (AC-2). A method that stops or narrows work, answers a card or a decision, reads, or makes a record whose console twin runs without a console (a pin, a save, a typed lesson, a review answer; section 3 says why for each), needs no seat (136 §3.2 item 11a).
5. **Reads start nothing.** A read the app gains never starts a model call, a job or a write. Where the console's read does (on main, `decision.list` starts a brief for each plain card decision, section 6 P2), the app gets its own read without that side effect.
6. **Bind what was shown** (AC-24). The content hash of an item is **computed by the daemon** and sent with the item; the view draws every field the hash covers, or marks each cut and **refuses the act until the item has been shown whole** ("show all" first). An act that turns agent, host or page content into a rule, an index entry, a setting, a task, a notebook entry or an answer sends that hash back, and the daemon refuses it when the item changed: `app.decision_resolve`, `app.digest_answer`, `app.digest_review`, `app.retro_accept`, `app.pending_ratify`, `app.settings_accept`, `app.handoff_resume`, `app.notes_pin` (for a reply or a passage), `app.kb_save` (for a reply) and `app.decisions_review`.
7. **Provenance is kept** (AC-23). Pin, save, a resumed handoff, a dropped file and anything later ingested from them carry **the source's most-tainted, lowest-trust level** and its **attribution** (the role, host, page, or "a file dropped on the app"). A dropped file is `external_untrusted`. The operator's choosing it is recorded separately, as `selected_by: app:<key name>` with the time, and never as authorship. Nothing the daemon writes for this spec (a notebook entry, a saved entry, an export) carries `author: operator` for content the operator did not type.
8. **Nonce and guard.** Every bound act (answers, decisions, digest answers and reviews, reviews, rules, settings, the typed lesson, a handoff resume, a pin or save of a reply) needs H2's per-item nonce, issued at least 500 ms before the act. **The bridge checks the nonce and strips it**; the daemon never sees it, and binds by the content hash instead (AC-17).
9. **Inert text, in every new view.** Every string not typed by the operator is drawn through `inertBridge` and as text nodes (138a AC-5); no such string becomes markup, a link that calls a command, or the text of an answer, a turn or a setting.
10. **Named call sites.** Every acting command is called only from its named button (`app/test/call-sites.test.ts`, extended).
11. **Reduce motion** (138a AC-9) and **an older daemon** (a method it lacks shows "this daemon must be updated for this" and no button; H3).

### 2.2 Group P: parity with the console (slices P1-P7)

The 18 rows of 146 §5.4, by slice. "No fallback" marks the six rows that have none after 146 R1.

| Row (146 §5.1) | What | Slice | App method (grant; seat) | Console path reused |
| --: | :-- | :-- | :-- | :-- |
| 19 | Everything the operator owes, not only cards (no fallback): proposals, rules, notes, **every open raised and digest decision** | P1 (list), P2 (answer) | `app.owed_list` (`read`); `app.decision_get` (`private`); `app.decision_resolve`, `app.digest_answer` (`answer`); `app.digest_review` (`review`; seat) | `ratify.list`, `retro.list`, `learn.health`, the decision records; `decision.resolve`, `digest.act` |
| 39 | `/history`, read-only (no fallback) | P1 | `history.view` (`private`) | `history.view` (102 §5.1, S5) |
| 51 | the mission notebook: read (no fallback) | P1 | `app.notes_get` (`private`) | the file `/notes` reads |
| 31 | Start a Council | P2 | `app.council_start` (`control`; seat) | `council.start` |
| 33 | `/follow`, and Choose when a Council asks (no fallback) | P2 | `app.council_follow` (`control`; seat); a Council's choice is a `raised:` decision, answered by `app.decision_resolve` | `council.follow`; `decision.resolve` |
| 36 | `/export`, `/export all` (no fallback) | P4a | `app.export` (`private`; no seat), daemon-built | the console's `exportAll` |
| 51 | the mission notebook: pin (no fallback) | P4a | `app.notes_pin` (`control`; no seat) | the write `/pin` makes |
| 46 | `/resume-host` (no fallback) | P3 | `app.handoff_list` (`read`); `app.handoff_get` (`private`); `app.handoff_resume` (`control`; seat) | `handoff.resume` |
| 34 | `/new` | P3 | `app.session_new` (`control`; seat) | `session.new` |
| 35 | `/context [full]` | P3 | `app.session_context` (`private`) | `session.context` |
| 37 | reopen an earlier mission | P3 | `app.missions_list` (`read`); `app.mission_open` (`control`; seat) | `missions::list`; `mission.open` |
| 52 | `/save` a reply or a file into the knowledge base | P4b | `app.kb_save` (`control`; no seat) | `delphi kb import` (spec 068) |
| 49 | cite a document into the prompt | P4b | none: a checked pointer into D2's composer | `@path` |
| 7 | `/build [--optimistic]` | P5 | `app.build_start` (`control`; seat) | `build.start` |
| 11 | `/quarantine` (unquarantine stays at a terminal) | P5 | `app.agent_quarantine` (`control`; no seat) | `agents.quarantine` |
| 8 | `/resume`, `/pause` after a restart | P6 | `app.recovery_resume` (`control`; seat); `app.recovery_pause` (`control`; no seat) | `recovery.resume`, `recovery.pause` |
| 9 | `/timer` set, list, cancel | P6 | `app.timer_set` (`control`; seat); `timer.list` (`read`, no prompts); `app.timer_cancel` (`control`; no seat) | `timer.*` |
| 3 | a reply as it is written | P7 | none: `delta.frame` from `events.subscribe` (`read`) | the chat deck |
| 26 | `/org`: the read view | P7 | `org.view` (`read`) | `org.view` (026 §7.1) |

**P1: what the operator owes, the history, the notebook (rows 19 list, 39, 51 read).** P1 also adds the `private` grant (section 3, OD-4).

1. **Owed, in L1's needs-you.** Beside the waiting cards, needs-you lists the proposals waiting for `/ratify`, the proposed rules waiting for `/retro`, the staged learn notes, **every open decision an agent raised** (`raise_decision`'s kinds: `spec`, `question`, `council`, `release`, `budget`) and **every open digest item** (the daily digest's claim reviews, staged notes, provisional memory notes, acquisitions and consolidation proposals, and the accept-all card, whose ids are `accept-all-…`). `app.owed_list` under `read` returns each item's kind, id, age, count and a daemon-built fixed label ("decision: release", "proposed rule for builder"); no title, summary or body, since those can quote the operator or an agent. It starts no brief.
2. **Where to act**: an answer button for raised and digest decisions (P2), the review views for rules, held research, proposals and provisional decisions (C1-C3), and for the rest the exact command, as copyable text. **The ids in a copyable command are checked against their form and shell-quoted**; an id that fails the check is shown as "(unusual id: copy from `delphi chat`)" and is never put in a command (AC-5's hostile-id case).
3. The Dock badge and the window title keep counting cards only (138a AC-16).
4. **History** (102 §5.1's operator view), under `private`: the records as `history.view` returns them, drawn inert. With history off it says so. No view of it offers export, copy-to-page, pin or save, and the export excludes it (AC-6).
5. **The notebook, read**, under `private`: `app.notes_get {mission_id}` returns its entries, each with its attribution, taint and `selected_by` (section 2.1 item 7), drawn inert.
6. **Without `private`**, the History, Notebook and decision views say what the grant is and how to give it, and show nothing else.

**P2: decisions and Councils (rows 19 answer, 31, 33).** Depends on H2 and H3.

1. **A generic decision card.** From the owed list, any open raised decision opens a card: `app.decision_get {id}` (`private`; the raised-decision record built without `decision.list`'s brief) returns the daemon-built kind, the title, the summary, the changes, each choice with its label and `reversible`, the recommendation if any, and the daemon's content hash. Every agent-written field is drawn inert and labelled "written by <role>"; the buttons carry the choice number and the choice id only. The click sends `app.decision_resolve {id, choice_id, payload_blake3, conditions?}` (`conditions` typed, at most 500 characters; the nonce is checked by the bridge), checked as `decision.resolve` is: the `raised:` id, the hash, still open, exactly one answer between console and app. A Council's choice (`kind: council`) is a `raised:` decision and uses the same card; the build checks this (section 6, B6).
2. **Digest items** (052 §3.3 and 116 §6). `app.decision_get {id}` takes a digest item's id as `digest:<pick id>`, where `<pick id>` is the id `digest.act` uses (an accept-all card's `accept-all-…`, or a pick's own id), matching `[A-Za-z0-9._-]{1,128}`; the daemon shows one digest pick at a time, as the console's pane does, and refuses an id that is neither the current pick nor an open accept-all card. On main one method, `digest.act`, answers every kind, but the choices do different things (section 6, P11), so the app splits it by effect, each method under exactly one grant:
   - **`app.digest_answer {mission_id, id, choice_id, payload_blake3}`** (`answer`, no seat): a claim review or a staged learn note, with the choices that only record a reading: keep, dismiss, skip.
   - **`app.digest_review {mission_id, id, choice_id, payload_blake3}`** (`review`, **seat-required and fenced at commit**): an acquisition (an accepted one starts the background capture of its sources, `run_accepted_sources`), a consolidation proposal or a provisional memory note (which can move a memory note file, 116 §6), and the accept-all card (leave it, or reject one claim of the batch, which changes validation state; accepting all stays at a terminal, as on main).
   The daemon refuses either method for a pick of the other's kinds, and a choice not listed for that kind. Both are bound by hash; the bridge checks the nonce. The card says which grant an answer needs, and without it shows where to act.
3. **Start a Council:** a form on the Council screen: a typed proposition (1 to 4,000 characters) and the console's tier choice; `app.council_start {proposition, tier?}`. Needs the seat.
4. **Follow:** after a verdict with next steps, "Follow" calls `app.council_follow {option?, again?}` (003 §4.2). Needs the seat.

**P4a: export and pin (rows 36, 51 pin).**

1. **Export, built by the daemon, under `private`.** An export holds the operator's prompts and the replies, which is the same disclosure as history, so `app.export` is under `private`, not `control`. "Export session" and "Export mission" call `app.export {mission_id, scope: "session" | "mission", session?}`, ids only. The daemon builds the Markdown from its own records of **every session of the mission**, including sessions before a reconnect or a restart, passes each item through the label gate at the sink (spec 141), and **excludes** history records, private-scope items (content whose label is `private`: a content label, not the app grant of the same name), anything with no label, and the app key; the document ends with what was left out, by count and reason. It carries no `author: operator` front matter: each part names its author and taint. The bridge writes the daemon's reply, unchanged, into the operator's Downloads folder with mode `0600`, under a name built from the validated mission id and the time only, and shows it with `reveal` (OD-7). No Markdown, label or file name comes from the webview.
2. **Pin:** "Pin" on a finished reply, on a document or a passage in Knowledge, or a page in the Encyclopedia calls `app.notes_pin {mission_id, from, content_blake3?}`: `from` is `{task_id}`, `{pointer, range?}` (the daemon writes the pointer and a hash of what it said, 029 §6), or `{text}` (typed). For a reply or a passage, the hash and the bridge's nonce bind what the view drew. The daemon appends in the console's `/pin` format with control characters removed, plus the source's attribution, its most-tainted level and `selected_by`. **No seat:** a pin is a record of the operator's selection, starts and queues no work, and the console's `/pin` writes the file with no seat check.

**P3: the handoff, sessions, missions (rows 46, 34, 35, 37).**

1. **Resume a host handoff** (no fallback): `app.handoff_list` (`read`) lists the handoffs waiting for the mission's project: ids, host, time, size, no body. The operator opens one: `app.handoff_get {handoff_id}` (`private`) returns its body, its host, its taint, its **`target_agent`** and the daemon's hash over all four. The view draws them all, inert. **There is no default session:** "Resume" is shown only on an opened handoff, and `app.handoff_resume {handoff_id, payload_blake3}` is refused when `handoff_id` is missing (no "latest" fallback) or the hash does not match. The daemon uses the mission's own project folder, never a folder from the app; the task goes to the bound `target_agent` (or, as `handoff.resume` does today, the orchestrator when that role cannot work, which the card says beforehand), and carries the handoff's taint with the host as author (section 6, B3). Needs the seat.
2. **New session:** `app.session_new {}`; the view clears only on `session.started`. Needs the seat.
3. **Context:** `app.session_context {full?}` under `private`: the report quotes the operator's prompts and the replies.
4. **Missions:** `app.missions_list` (`read`: id, last active, open or closed; the title only if it is not operator text, section 6 B5) with "Reopen" calling `app.mission_open {mission_id}`; a held mission is refused (058 §23.2 R4). Needs the seat.

**P4b: save and cite (rows 52, 49).** Cite uses D2's composer (merged, #1011).

1. **Save a reply:** `app.kb_save {task_id, content_blake3}`; the daemon imports the reply through `kb import`'s path with its source's attribution and most-tainted level, labelled `operator-imported summary · not yet checked`, `selected_by` recorded apart. It never raises a trust, validation or taint level (section 6, B1). **A reply can quote the operator's prompts**, and a saved entry is then readable by any key with `read` (`kb.search`, `kb.get`). So the daemon checks the reply against the session's prompts (any run of 40 or more characters in common) and, when it quotes one, labels the entry `private`; B7 confirms that `read`'s knowledge-base reads skip `private` entries for the app, and if they do not, the save is refused with "this reply quotes your prompts; save it at a terminal".
2. **Save a dropped file, taken in Rust:** a file dropped on the window is received by the bridge from the native drop event (`WindowEvent::DragDrop`), never from the webview. The bridge keeps the path and gives the window an opaque drop token with the file's name and size; "Save" sends `app.kb_save {drop_token}` through the bridge, which resolves the token itself (single use, 2 minutes) and passes the path to the daemon. The daemon reads only a regular `.md` file the operator's user owns, not a link, under `kb import`'s size limit, and stores it as `external_untrusted`, attributed to "a file dropped on the app". An exported file dropped back is saved as untrusted, whatever its text claims (AC-23's round trip).
3. **No seat** for either: a save is the operator's selection, queues no work, and its console twin (`delphi kb import`) runs without a console.
4. **Cite:** "Cite in prompt" inserts a pointer chip into D2's composer, not text: the daemon-given pointer, checked against the pointer form (`kb/…` or a knowledge-base path; no whitespace, control or bidirectional characters). It is sent as `@<pointer>`. This is the only non-typed string that reaches the composer (138a §2.2 A2 item 7 amended).

**P5: build and quarantine (rows 7, 11).** `app.build_start {prompt, optimistic}` (the console's `build.start` on the composer's role; `optimistic` an unticked-by-default checkbox; needs the seat). "Quarantine" on a role calls `app.agent_quarantine {role}` (063 §3.2; narrows, no seat). Unquarantine stays at a terminal.

**P6: after a restart, and timers (rows 8, 9).**

1. A restart banner with "Resume" (`app.recovery_resume {task_ids?}`, seat) and "Leave paused" (`app.recovery_pause {}`, no seat), never acting on its own.
2. Timers: `timer.list` under `read` returns each timer's id, role and time, **with its prompt stripped**; the prompt (the operator's typed text) is shown only to a key with `private`, through `app.timer_get {id}`. "Cancel" calls `app.timer_cancel {id}` (no seat); a form calls `app.timer_set` (seat).
3. **A timer set from the app carries the seat's generation.** When it fires, it starts its turn only if that generation still holds the seat, or the seat is free and no other holder has claimed it since; otherwise it is not run and is recorded. **After a daemon restart, a timer set from the app never fires on its own**: it is listed in the restart banner, where the operator resumes or cancels it (AC-2).

**P7: live reply text and the org view (rows 3, 26).** A running task's `delta.frame` text under its row: appended only, at most one draw per animation frame (per 100 ms, no caret animation, under reduce motion), bounded to 20,000 characters, replaced by the finished reply, inert. A read-only Org view (`org.view`); changes stay `delphi bundle`.

### 2.3 Group C: the rows 146 already gave to 138b (slices C1-C3)

**C1: settings that only narrow (rows 10, 41, 43).** A new grant, `settings` (spec 120 §5: "never keys that widen an agent's authority"; OD-3).

1. `app.settings_set {key, value}` accepts, from a fixed list in code (`SETTINGS_FROM_APP`): `reduce_motion` (either value); `pace` **only as a move toward `frugal` from the current value** (`sprint` → `balanced` or `frugal`; `balanced` → `frugal`); every other move, `frugal` → `balanced` included, is refused. `app.session_solo {solo: true}` only. **`role_tier.<role>` is not settable from the app**: a tier change can raise spend or reduce model diversity.
2. **Solo mode and diversity** (063 §3.3): solo mode turns off peer consultations, so it **lowers** the review diversity a task gets. It is allowed from the app because it narrows what agents may do (fewer agents act, no consultation calls), not because it keeps diversity; turning it off stays at a terminal (`delphi chat`, `/solo off`, on main). AC-12's "diversity unchanged" check therefore covers `pace` and `reduce_motion`, and for solo checks only that permissions, budgets and providers are unchanged.
3. **Effective permissions do not widen**, tested: after each allowed change, the effective permissions, `mission_budget_usd` and the other budgets and caps, provider restrictions and Council and review diversity rules read back unchanged (AC-12).
4. Setting proposals are read through `app.setting_proposals` (`private`: a proposal's reason can quote the operator), each with the daemon's hash. `app.settings_accept {id, proposal_blake3}` and `app.settings_dismiss {id}` act only on a proposal whose key and value item 1 allows **as a move from the current value**; any other proposal shows where to act: `delphi chat`, `/settings accept <id>` (added by the 146 amendment, section 2.6).
5. All of C1's methods are on the seat lists, as their console twins are.

**C2: lessons and proposed rules (rows 29, 30).** A new grant, `review` (spec 120 §5; OD-3). Depends on H2.

1. Proposed rules and accepted lessons are read through `app.rules_list` (`private`: rules and lessons can quote the operator), each with its source, its taint and the daemon's hash, drawn inert. "Accept" calls `app.retro_accept {ref, content_blake3, scope?}`: **`scope` may be only the scope the rule was proposed for, or `workspace`** (never wider); the daemon refuses an accept whose rule changed (section 6, B2). "Reject" calls `app.retro_reject {ref}`. Accepted lessons have "Unteach" (`app.lesson_unteach {role, id}`) with their history.
2. **The typed lesson** (138a §10; 137 §5.2 trim 1): a form (role; T, D, and optionally F and G), never pre-filled, sent as `app.lesson_teach {role, text}`: `learn.teach`, accepted at once in the workspace scope, `by: app:<key name>`. The daemon cannot prove the text was typed by the operator (section 1.1); the form, the bridge's nonce and the call-site test are what stand behind "typed".
3. `retro.accept` and `retro.reject` need the seat (their console twins are seat-only). **Unteach and teach need none:** they write one lesson record, start and queue no work, and their console twin (`delphi learn`) runs without a console.

**C3: provisional decisions (row 22) and held research (row 28).** Under `review`; depends on C2.

1. **Row 22, provisional decisions of an optimistic build** (`/decisions`, spec 015): each with its payload hash, "Keep" or "Revert" with an optional typed note, sent as `app.decisions_review {decision_id, payload_blake3, resolution, note?}`, bound as `decisions.review` is. **Under `review` only.** **No seat:** it is an answer about a decision already made, starts and queues no work, and answers need no seat (138a §2.2 item 4).
2. **Row 28, held research** (`/validate`, 058 §14): `app.pending_list {project?}` (`private`: a held entry carries the research topic the operator typed) returns each entry's id, source, taint, summary and the daemon's hash, drawn inert. "Ratify" calls `app.pending_ratify {entry_id, content_blake3, project?}` with an **id**, which the daemon maps to the entry's file; a path (`../` or any `/`) is refused. "Discard" calls `app.pending_discard {entry_id, project?}`. "Run the validator's pass" calls `app.pending_pass {project?}`, which runs inline (section 6, B4) and is fenced at commit like any seat method. Ratifying makes the entry **noted, not validated**. Seat-required, as their console twins are.
3. **Row 27, `/attest`, is not built here** (OD-6): it stays at a terminal through `delphi chat`'s `/attest`, which the 146 amendment adds (section 2.6). Today no terminal command reaches it (section 6, P9).

### 2.4 Group K: card kinds for spec 098 (slices K1, K2)

Off the retirement's critical path. 098 §20.10 makes `app.approval_resolve` accept an answer schema per card kind, checked in `resolve_bound`; this spec draws the card and sends the answer through A2's card view and the bridge's `answer` command, bound by the daemon's payload hash and H2's nonce.

**K1: the `source` card** (098 R4-R8; daemon and answer check 098 A1-S2 and A1-S3). **Requires H2.**

1. **Counts only**: the host in ASCII; for an IDN, its punycode and Unicode forms side by side, the Unicode form marked; pages kept, claims kept, quotes verified, claims contested or disproved, runs. **No page text**; "Show claims" opens them in a separate view labelled "untrusted text", inert.
2. **Three buttons**: Trust this source, Reject, Not now. The answer is `{"choice": "trust", "kind": "<kind>"}`, `{"choice": "reject"}` or `{"choice": "not_now"}` (settled by 098's owner, #1013; OD-8); the bridge refuses any other shape for this kind. The card shows 098's closed list of kinds (028 §10.3) with **no default**; Trust is disabled until one is picked.
3. A2's guard holds; no button is the default or answers on Enter.

**K2: the `fetch_request` card** (098 D1b with D1a's recall queries; daemon 098 A1-S6, which carries S5). Requires H2.

1. **Up to 10 items, of two types**, each marked in words ("web address" or "search query"): a URL, in full and in ASCII, with its host's raw and punycode forms, marked when it has a query string, a fragment or a path over 120 characters; or a recall query the scout proposed, its exact query string (`"<title>" site:<host>`) never shortened silently, and its search provider. All inert with A2's marks.
2. **Every item starts unticked** (#1013).
3. **The answer**: `{"choice": "approve", "selected": [<index>, …]}` (ascending, over the one list) or `{"choice": "decline"}`, built from the ticks, never from a string; "approve" with no tick cannot be sent. An approved item is fetched or sent once, with no redirect followed (098's).
4. Each tick re-arms the 500 ms guard through H2's `guard_rearm {item}` bridge call, which voids the item's nonce and issues a new one.

### 2.5 Group H: hardening and live checks (slices H1-H6)

**H1: the policy, navigation, and inert regressions** (A2 red-team #13). **First, before any new view.**

1. The policy in `app/src-tauri/tauri.conf.json` gains `script-src 'self'`, `object-src 'none'`, `base-uri 'none'`, `form-action 'none'`, `frame-src 'none'`, and `frame-ancestors 'none'` where the injected policy honours it; nothing else loosens.
2. An `on_navigation` guard allows only the app's own origin; new windows are refused; external pages open only through `open_url`.
3. **An inert-rendering regression suite** over every existing view (card, Work, list, Activity, Encyclopedia, DocView, Memory, Mermaid, Council, Team, Settings), with one shared fixture of hostile strings (markup, script, `javascript:` links, bidirectional and control characters, look-alikes), which every later slice's new view joins (AC-22).

**H2: a per-item nonce for every bound act** (A2 red-team #14). Second; P2, P3's handoff, P4a and P4b's reply pins and saves, C1, C2, C3, K1 and K2 depend on it.

1. When a view draws an item that can be acted on, or opens the typed-lesson or settings form, it asks the bridge for a nonce bound to the item's id and the daemon's content hash (or to the form). The bridge keeps 128 random bits in memory with the id, the hash and the time; never on disk or in a log.
2. The bridge refuses the act when the nonce is unknown, used, for another item or hash, past the item's deadline, or **issued less than 500 ms before**; it strips the nonce before the call reaches the daemon. A nonce is used once. `guard_rearm {item}` voids an item's nonce and issues a new one after a layout change (a tick, a "show all").
3. **What it is not:** code running in the main window can ask for a nonce and wait. The nonce makes an act need a drawn item and a wait, and moves the 500 ms guard out of the view's reach; it does not prove a human clicked, and the daemon cannot tell (section 1.1).

**H3: card and list fixes.** Third; P1 depends on it.

1. **Older-daemon wording** (#11): `app.hello`'s reply gains `methods`, the `app.*` methods this daemon serves that the key's grants list; a card on a daemon without `app.approval_resolve` says "update this daemon" whatever the key holds.
2. **Rows that shift** (#9): needs-you, the owed list and the Work view never move a row while the pointer is over the list or within 1 s of a click; new rows wait behind "3 new: show".
3. **Escaped names that fail to open** (A2 re-check P3-1, as reported; its text was not found, so the builder confirms the case first): each openable item carries its raw id beside its escaped display form, and the raw id is what is sent back.

**H4: Stop on a workspace the app is not attached to.** Off the critical path. A running row gets Stop for a key holding `control`; the bridge opens a short-lived connection with the home's key, sends `app.daemon_stop {}` only, claims no seat, and closes. One confirmation naming the count when that workspace's summary shows running tasks (OD-5).

**H5: Linux** (measure and fix from source; OD-9). Off the critical path. X1 on Linux recorded in section 6 with 138a's kill criterion; `nap.rs` a no-op off macOS; no Dock badge call off macOS; the app's tests in Linux CI.

**H6: the live checks and the operator's rehearsal.** On a release carrying 138a and this spec's critical-path slices, the builder writes `docs/guides/app-live-checks.md`, and the operator runs it on the bundled `Delphi.app`:

1. 138a's owed live checks: pairing by `delphi app` gives `answer` and `control` (and offers `private`); a real Red card answered from the app; cancel, Stop all, stop and start a workspace; a real Start through launchd; drive, a console `--take`, Take over; App Nap held while attached; the Dock badge and title as drawn.
2. **A rehearsal of the six no-fallback workflows**, end to end, in the app only, **each of which must pass**: the owed list with **a non-Council raised decision** (a `question` or `release` decision) answered from the generic card (19), a Council choice and Follow (33), a mission export across a reconnect (36), History (39), a host handoff opened and resumed (46), the notebook read and pinned (51).

Each result goes in the named tracker row, with the date, `delphi --version`, the app's version, and whether the key held `private` (and how it got it: the pairing offer or `delphi app grant`). This is the evidence 146 R1 needs (section 2.6).

### 2.6 What spec 146 needs (a separate amendment, one spec per pull request)

This spec depends on an amendment to spec 146, drafted as its own spec pull request (this spec does not edit 146). Its content:

1. **Chat gains three commands**, in a new 146 chat slice that owns them (about 3-5 h, counted in 146, not in section 4's total): `/settings` (show, `set <key> <value>`, `accept <id>`, `dismiss <id>`, `reset <role>`), `/pace sprint|balanced|frugal`, and `/attest` (the console's `xenia.attest.prepare` and `xenia.attest.decide`, with its code). On main none exists in `delphi chat` and no CLI command covers them (section 6, P9).
2. **Row 19 corrected:** it covers not only listing proposals, lesson cards and Council choices, but **answering** every decision an agent raises (`raise_decision`: `spec`, `question`, `council`, `release`, `budget`) and every digest and consolidation item, which today only the console's decisions pane answers (`ui/src/inbox.ts`, through `decision.resolve` and `digest.act`). Closed by P1 and P2.
3. **Rows reclassed:** row 27 `/attest` becomes `terminal` (chat `/attest`); row 41 is covered by C1 for what narrows and by chat `/settings` for the rest; row 43 by C1 for moves toward `frugal` and chat `/pace` for the rest; row 10 by C1 for solo on and chat `/solo off` (on main). Rows 22 and 28 keep their terminal fallbacks (`delphi decisions`, `delphi validation`, both on main) and gain C3.
4. **Row 36:** the multi-session export is the app's, P4a, under `private`.
5. **R1's gate gains:** for every row, evidence (the merged slice, its test and its tracker row), the chat and pty test migration done (146 T1), and a **pass** on each of H6's six rehearsed workflows on the bundled app. 146's one-day app-only trial stays a hard gate. Merged slices alone do not close a row.

## 3. Authority

What changes:

- **Three new grants, a widening beyond `read`, `request`, `answer` and `control`, said here plainly** (OD-3, OD-4):
  - `private`: `history.view`, `app.notes_get`, `app.session_context`, `app.export`, `app.handoff_get`, `app.decision_get`, `app.rules_list`, `app.pending_list`, `app.setting_proposals`, `app.timer_get`. The operator's private records (102 §7 item 2) and every body that can quote the operator. **Named `private`, not `private-read`** as the operator said, only to avoid a clash with the existing `delphi private-read` command (spec 103); the operator confirmed the name on 2026-12-05 ("keep private"; OD-4).
  - `settings`: `app.settings_set` (narrowing moves only), `app.settings_accept`, `app.settings_dismiss`, `app.session_solo` (on only).
  - `review`: `app.retro_accept`, `app.retro_reject`, `app.lesson_unteach`, `app.lesson_teach`, `app.pending_pass`, `app.pending_ratify`, `app.pending_discard`, `app.decisions_review`, `app.digest_review` (acquisitions, consolidation, provisional notes, the accept-all card).
- **Who gets them:** none is given at pairing by code, and **no existing key gains any of them by an upgrade** (spec 120 §5 item 2). `settings` and `review` are given at terminal pairing where the carrier guards the key (138a §2.1 item 1), else by `delphi app grant <name> settings|review`. **`private` is never given by default**: terminal pairing on a proven setup **offers** it with an explicit question whose **default is yes** (the operator at their own terminal; it can be declined), and `delphi app grant <name> private` gives it to any key.
- **`read` gains** `app.owed_list`, `app.handoff_list`, `app.missions_list`, `timer.list` (prompts stripped), `org.view`: no bodies, and none starts anything.
- **`answer` gains** `app.decision_resolve` and `app.digest_answer` (the digest choices that only record a reading).
- **`control` gains** `app.council_start`, `app.council_follow`, `app.notes_pin`, `app.handoff_resume`, `app.session_new`, `app.mission_open`, `app.kb_save`, `app.build_start`, `app.agent_quarantine`, `app.recovery_resume`, `app.recovery_pause`, `app.timer_set`, `app.timer_cancel`.
- **What existing keys inherit** on upgrade: a key holding `read` gains the five lists above; one holding `answer` gains raised decisions and the digest's record-only choices; one holding `control` gains every `control` method above. These are the console's acts on work the key could already drive with `app.task_submit`. A key gains none of the three new grants.
- **One new sink in the app** (the bridge's write of the daemon-built export). **No new process-start site.**

Each new method, by class:

| Method | Grant | Seat | Nonce (bridge) | Class |
| :-- | :-- | :-- | :-- | :-- |
| `app.owed_list`, `app.handoff_list`, `app.missions_list`, `timer.list`, `org.view` | `read` | no | no | list, no bodies |
| `history.view`, `app.notes_get`, `app.session_context`, `app.handoff_get`, `app.decision_get`, `app.rules_list`, `app.pending_list`, `app.setting_proposals`, `app.timer_get` | `private` | no | no | private read, with the daemon's hash where an act follows |
| `app.export` | `private` | no | no | a daemon-built export of private records through the label gate |
| `app.decision_resolve`, `app.digest_answer` | `answer` | no | yes | answer, bound by hash |
| `app.digest_review` | `review` | yes, checked at commit | yes | starts a capture (an acquisition), moves memory (consolidation, a provisional note) or changes validation (the accept-all card's reject), bound by hash |
| `app.council_start`, `app.council_follow`, `app.session_new`, `app.mission_open`, `app.build_start`, `app.recovery_resume`, `app.timer_set` | `control` | yes, from the first release; checked at commit | no | starts or queues work |
| `app.handoff_resume` | `control` | yes | yes | starts work from host content, bound by hash with `target_agent`, taint kept |
| `app.agent_quarantine`, `app.recovery_pause`, `app.timer_cancel` | `control` | no | no | stops or narrows |
| `app.notes_pin`, `app.kb_save` | `control` | no: a record of the operator's selection, no work started or queued, console twins seatless | yes (reply, passage) | selection; attribution and taint kept |
| `app.settings_set`, `app.settings_accept`, `app.settings_dismiss`, `app.session_solo` | `settings` | yes | yes (set, accept) | narrows a setting |
| `app.retro_accept`, `app.retro_reject`, `app.pending_pass`, `app.pending_ratify`, `app.pending_discard` | `review` | yes | yes (accept, ratify) | writes rules or the index, bound by hash |
| `app.lesson_unteach`, `app.lesson_teach` | `review` | no: one lesson record, no work, console twin seatless | yes (teach) | the operator's own lesson |
| `app.decisions_review` | `review` | no: an answer | yes | answer, bound by hash |

How each limit is classed under 137 §2 (138a §3's rows that do not change are not repeated):

| Check | Faces | Class | Test |
| :-- | :-- | :-- | :-- |
| a method's grant on the app socket; the accepted set equals the gate file | a process with the operator's reach | a confirmation, as in 138a | AC-1, AC-3 |
| the grants, the gate file, the key file | an agent with only Delphi's tools, or a seat in either sandbox | **a broker boundary**: no Delphi tool, bridge method or token reaches any method of this spec | AC-1 |
| `private` on every body that can quote the operator, exports included | a key with `read` or `control` and no `private` | **a boundary** | AC-6, AC-9 |
| `SETTINGS_FROM_APP`, moves toward `frugal`, solo on only | the app | **a boundary**: nothing settable from the app widens effective permissions, spend or providers | AC-12 |
| the daemon's content hash of what was shown | an item changed between drawing and the act, or drawn in part | **a boundary**, in the daemon and the view | AC-24 |
| provenance through pin, save, drop, handoff, ingestion | agent, host, page or dropped text becoming "the operator's" | **a boundary**: most-tainted level and author kept; selection is not authorship | AC-23 |
| the export's build, label gate and file mode | private or unlabeled content leaving through Downloads | **a boundary**, in the daemon and at the sink | AC-9 |
| file drops through the native event; ids instead of paths | a webview naming a path | **a boundary**, in the bridge and the daemon | AC-9, AC-13 |
| the nonce and the 500 ms wait, the static call-site test | script in the main window | **hardening, not a boundary**: neither proves operator typing or a human click | AC-17 |
| the navigation guard and the policy | text not typed by the operator | **a boundary**, with 138a AC-5 | AC-16 |

What it may never do:

1. **Raise trust or taint, or launder authorship.** Saved and ratified items are "noted, not validated"; nothing pinned, saved, dropped, resumed or ingested is attributed to the operator or loses its source's most-tainted level.
2. **Turn text not typed into an app form into an act.** Decisions, options, rules, held entries, proposals, handoffs, URLs and hosts are drawn inert; acts send ids, hashes, indices and fixed words.
3. **Accept a method not in the gate file** (AC-3).
4. **Answer from off the machine** (138a §3 item 3).

**Gate paths and bundles.** Every slice that changes `crates/delphi/tests/app_grants.toml` (P1-P7, C1-C3) is merged by the operator at a terminal (spec 094; CONTRIBUTING's list of terminal-merge paths). CONTRIBUTING forbids mixing **gate-changing paths** (`.github/`, the charter, the rubric) with code in a bundle; `app_grants.toml` is a terminal-merge safety ratchet, not one of those, and 138a bundled A1 and C1 with it (#972). So a same-spec bundle of up to five gate-file slices is allowed (OD-2), serialized because most edit `service.rs`, `app_grants.toml` and `Work.tsx`. H5's change to `.github/`, if needed, travels alone.

## 4. Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| S0 | (the spec) | this file, `compiled/`, tracker | (docs) | — | none | the operator's approval |
| H1 | AC-16, AC-22 (suite) | `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/lib.rs` (`on_navigation`), `app/test/inert.test.ts` (shared fixture over every existing view), `app/src-tauri` tests | 200-260 | 3-4 | S0 | red-team read |
| H2 | AC-17 | `app/src-tauri/src/answer.rs`, `app/src-tauri/src/nonce.rs` (new; `guard_rearm`), `app/src-tauri/src/lib.rs`, `crates/delphi-engine/src/egress.rs`, `app/src/screens/Card.tsx`, `app/test/`, `app/src-tauri` tests | 220-280 | 4-5 | H1 | red-team read |
| H3 | AC-18 | `crates/delphi-core/src/server.rs` (`methods` in the hello reply), `app/src-tauri/src/bridge.rs`, `card.ts`, `inert.ts`, `Work.tsx`, `Activity.tsx`, `app/test/` | 220-280 | 3-4 | H1 | none |
| P1 | AC-1, AC-2, AC-5, AC-6 (rows 19 list, 39, 51 read); the `private` grant | `service.rs` (`app.owed_list` with no bodies; `history.view`, `app.notes_get` for the app scope), `app_requests.rs`, `app_keys.rs` (`private`), `app_grants.toml`, `app_grants.rs`, `crates/delphi/src/main.rs` (`app grant` name; the offer at terminal pairing), `app/src/screens/Work.tsx`, `History.tsx` and `Notes.tsx` (new), `app/test/`, `docs/reference/` regenerated | 320-380 | 6-8 | H2, H3 | gate file; red-team read |
| P2 | AC-1, AC-2, AC-7 (rows 19 answer, 31, 33) | `service.rs` (`app.decision_get` without the brief, `app.decision_resolve`, `app.digest_answer` and `app.digest_review` split by kind, `app.council_*`), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src/screens/Council.tsx`, `app/src/screens/Decision.tsx` (new: the generic card), `card.ts`, `answer.rs`, `app/test/` | 360-420 | 7-8 | P1 (P2 adds the `review` grant name if C2 has not, as A1 added `control` before C1) | gate file; red-team read |
| P4a | AC-1, AC-9 (export, pin), AC-23 (pin, export) (rows 36, 51 pin) | `service.rs` (`app.export`, `app.notes_pin`), `crates/delphi-engine/src/export.rs` (new), `app_requests.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src-tauri/src/export.rs` (the write, mode `0600`, the name from the id), `egress.rs`, `Work.tsx`, `Knowledge.tsx`, `app/test/` | 320-380 | 6-8 | P1 | gate file; red-team read |
| P3 | AC-1, AC-2, AC-8, AC-23 (handoff) (rows 46, 34, 35, 37) | `service.rs` (`app.handoff_list`, `app.handoff_get`, `app.handoff_resume`, `app.session_new`, `app.session_context`, `app.missions_list`, `app.mission_open`), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `Work.tsx`, `Missions.tsx` and `Handoff.tsx` (new), `app/test/` | 320-380 | 6-8 | P1 | gate file; red-team read |
| P4b | AC-1, AC-9 (save, drop, cite), AC-23 (save, drop, round trip) (rows 52, 49) | `service.rs` (`app.kb_save`, the prompt-quote check), `app_requests.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/src-tauri/src/drop.rs` (new), `Knowledge.tsx`, `app/src/compose.ts`, `app/test/` | 280-340 | 5-7 | P4a; D2 (merged, #1011) | gate file; red-team read |
| P5 | AC-1, AC-2, AC-10 (rows 7, 11) | `service.rs`, `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `Work.tsx`, `Team.tsx`, `app/test/` | 220-280 | 4-6 | P1 | gate file; red-team read |
| P6 | AC-1, AC-2, AC-10 (rows 8, 9) | `service.rs` (recovery; timers with the seat generation, fenced when they fire, held after a restart; `app.timer_get`), where timers fire in `crates/delphi-engine/src/`, `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `Work.tsx`, `app/test/` | 260-320 | 5-7 | P1 | gate file; red-team read |
| P7 | AC-4, AC-11 (rows 3, 26) | `Work.tsx`, `work.ts`, `Org.tsx` (new), `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `app/test/` | 200-260 | 4-5 | H1 | gate file |
| C1 | AC-1, AC-2, AC-12 (rows 10, 41, 43, narrowing part) | `app_keys.rs` (`settings`), `service.rs` (`SETTINGS_FROM_APP`, moves toward `frugal`, solo on only, `app.setting_proposals`, the effective-permissions test), `app_requests.rs`, `seat.rs`, `app_grants.toml`, `app_grants.rs`, `main.rs`, `Settings.tsx`, `app/test/`, `docs/reference/` | 300-360 | 6-8 | H2, P1 | gate file; red-team read |
| C2 | AC-1, AC-2, AC-13 (rows 29, 30) | `app_keys.rs` (`review`), `service.rs` (`app.rules_list`, `app.retro_*` bound and scope-limited, `app.lesson_*`), `app_requests.rs`, `seat.rs`, `app_grants.toml`, `app_grants.rs`, `main.rs`, `Lessons.tsx` (new), `app/test/`, `docs/reference/` | 300-360 | 6-8 | H2, C1 | gate file; red-team read |
| C3 | AC-1, AC-2, AC-13 (rows 22, 28) | `service.rs` (`app.decisions_review`, `app.pending_list`, `app.pending_*` by id), `app_requests.rs`, `seat.rs`, `app_keys.rs`, `app_grants.toml`, `app_grants.rs`, `Review.tsx` (new), `app/test/` | 280-340 | 5-7 | C2 | gate file; red-team read (with C2's if bundled) |
| H6 | AC-21 | `docs/guides/app-live-checks.md` (new), 138a and 138b tracker rows | (docs) | 3-4, plus the operator's time | the critical-path slices on a release | the operator |
| K1 | AC-14 | `card.ts`, `Card.tsx`, `inert.ts`, `answer.rs`, `app/test/` | 200-260 | 2-3 | H2 | 098 A1-S2 and A1-S3 merged; red-team read |
| K2 | AC-15 | `card.ts`, `Card.tsx`, `answer.rs`, `app/test/` | 240-300 | 4-5 | H2, K1 | 098 A1-S6 merged; red-team read |
| H4 | AC-19 | `app/src-tauri/src/bridge.rs`, `lib.rs`, `Workspaces.tsx`, `app/test/workspaces.test.tsx` | 140-200 | 2-3 | H1 | none |
| H5 | AC-20 | section 6 (X1 on Linux), `nap.rs`, `lib.rs`, `.github/workflows/ci.yml` only if needed (then alone: a gate-changing path) | 80-160 | 3-5 | H1 | a Linux machine with a display |
| | **Total (provisional)** | | | **84-113, plus about 1 h for each of 14 red-team reads** | | |

**The total is provisional** (Council t_0013): 70-99 h in the first draft, 82-110 h after the Council's changes, 83-113 h after the red-team's, and now 84-113 h after its re-check (P2's generic decision card and its split digest methods, P4b's prompt-quote check, P6's restart rule). It is re-estimated after P1 merges, counting the serialized merges of the gate-file slices, the reads and the rehearsal, and the new figure is written into section 4 by an amendment. The 146 chat slice (section 2.6, about 3-5 h) is counted in spec 146.

**Order** (nineteen build slices; why one spec: section 9, OD-1):

1. **Security first:** H1, then H2, then H3.
2. **The six no-fallback workflows:** P1 (19 list, 39, 51 read), P2 (19 answer, 33), P4a (36, 51 pin), P3 (46).
3. **A checkpoint, not a stop** (the strategist's point, folded in): before P4b starts, 138a §2.7's counts go to the operator (the app's share of answers, cards denied on timeout). If 138a §2.7 item 4's tripwire has fired (the app under 25% of answers after two weeks of use), the operator decides whether the rest proceeds; the retirement decision of 146 is the operator's and is not reopened by this spec. **If the operator halts there**, the rows the remaining slices would close (3, 7, 8, 9, 11, 26, 34, 35, 37, 49, 52, and C's rows 10, 22, 28, 29, 30, 41, 43) stay gaps, and 146 R1 stays blocked unless an amendment to 146 reclasses each as `terminal` with a named command.
4. **The rest of parity:** P4b, P5, P6, P7, then C1, C2, C3.
5. **The rehearsal:** H6, when a release carries the above. With the 146 amendment merged and every row's evidence in place, 146 R1 may start.
6. **Off the critical path, any time after their dependencies:** K1 and K2 (after H2 and their 098 slices), H4, H5. Spec 138c is written after 138a §2.7's counts.

**Red-team reads** (about 1 h each, before merge): H1, H2, P1, P2, P4a, P3, P4b, P5, P6, C1, C2, C3 (with C2's if bundled), K1, K2. Fixtures: a raised decision, a Council option, a proposed rule, a held entry, a proposal, a handoff, a host and a URL that each try to become an answer, markup or a setting; an item changed between drawing and the act, and one drawn in part; an agent span calling each new method; a replayed answer and a replayed nonce; a settings move that widens (`frugal` → `balanced`); a webview naming a dropped path or a `../` entry; a private or unlabeled item in an export; a hostile id in a copyable command.

## 5. Acceptance criteria

1. **AC-1 (grants):** each method of section 3 is listed under the grant section 3 names, only there, in `GRANTS` and `app_grants.toml`; a key without that grant is refused; **behaviourally**: a key record written before this spec holds none of `private`, `settings` or `review` after an upgrade; a key revoked, or with the grant removed, between two calls of each new acting method on one open connection is refused at the second; each call writes `app.request` with name, method, ids and outcome and no text; an agent with only Delphi's tools reaches none of them; pairing by code gives none of the three new grants; terminal pairing gives `settings` and `review` only where the carrier guards the key (a named test with the carrier on and off), and offers `private` with an explicit question that defaults to yes and can be declined (a named test: accepting the default gives it, declining does not); pairing by code and an upgrade never give it.
2. **AC-2 (the seat):** every method section 3 marks "yes" is in `seat::SEAT_ONLY` and `seat::FENCED` and is refused without the seat from its first release; **behaviourally**, for each: a console `--take` between the app's call and its commit makes the commit fail with `driver_seat_lost` (`app.pending_pass` included, which runs inline, and `app.digest_review` accepting an acquisition, whose background capture does not start when the commit fails); a timer set from the app does not start its turn when it fires after another holder took the seat; **after a daemon restart, a timer set from the app does not fire on its own** and is listed in the restart banner; every method marked "no" is answered without the seat.
3. **AC-3 (the accepted set equals the gate file):** the set of methods the app socket accepts, read from the dispatch, **equals** the union of `app_grants.toml`'s lists (not a deny list): a method in one and not the other fails the test, either way.
4. **AC-4 (live text):** `delta.frame` text is appended only, at most once per animation frame (per 100 ms, no caret animation, under reduce motion), bounded to its last 20,000 characters with the count of earlier ones, inert, replaced by the finished reply.
5. **AC-5 (owed):** needs-you lists waiting proposals, proposed rules, staged notes, **every open raised decision of each kind** and **every open digest item**, the accept-all card (`accept-all-…`) among them; `app.owed_list` returns kinds, ids, ages, counts and fixed labels only (a fixture whose titles and bodies hold marker text: the marker is absent from the reply) and starts no brief, job or model call; the badge and the title count cards only; a copyable command holds only ids that pass their form check, shell-quoted, and a hostile id (`$(…)`, `;`, a quote, a newline) is never put in a command.
6. **AC-6 (private reads):** every method under `private` is refused to a key without it (with `read`, `answer` and `control` held), and the views say how to grant it; with it, they render inert; History offers no export, copy, pin or save; with history off the view says so and nothing else; the notebook shows each entry's attribution, taint and `selected_by`.
7. **AC-7 (decisions and Councils):** a raised decision of each kind (`spec`, `question`, `council`, `release`, `budget`) and a digest item of each kind (claim review, staged note, provisional note, acquisition, consolidation, the accept-all card) open in the generic card from `app.decision_get` (no brief started; `digest:<pick id>` ids, a pick that is not current refused) and are answered by `app.decision_resolve`, `app.digest_answer` or `app.digest_review`, bound by hash, refused when expired, already answered or changed (the fresh-nonce check is the bridge's, AC-17); `app.digest_answer` refuses an acquisition, consolidation, provisional or accept-all pick and `app.digest_review` refuses a claim review or staged note; `app.digest_review` needs `review` and the seat; of a console and an app answer at once exactly one commits; agent-written fields render inert and a click sends ids only; start and follow are the console's.
8. **AC-8 (handoff, sessions, missions):** `app.handoff_list` returns no body; `app.handoff_get` returns the body, host, taint, `target_agent` and a hash over them; `app.handoff_resume` without `handoff_id`, with a changed hash or a changed `target_agent` is refused (no "latest" fallback); it takes no folder and starts a task for the bound role carrying the handoff's taint with the host as author; `app.session_new` clears the view only on `session.started`; `app.mission_open` refuses a held mission; `app.missions_list` carries no operator text.
9. **AC-9 (export, pin, save, drop, cite):** `app.export` is refused to a key with `control` and no `private`; it takes ids only, is built by the daemon from every session of the mission (a fixture with a reconnect and a restart between sessions: all sessions present), passes the label gate, excludes history, private-scope items (the content label, not the grant) and unlabeled items and the app key, ends with what it left out, and carries no `author: operator`; the bridge writes only the daemon's reply, into Downloads, mode `0600`, named from the validated mission id and the time; `app.notes_pin` and `app.kb_save` bind the reply or passage shown and refuse a changed one; a saved reply that quotes a session prompt is given the `private` content label, making it a private-scope item (or refused, per B7); a dropped file reaches the daemon only through the bridge's native drop token (a webview-supplied path is refused), and only a regular, user-owned `.md` file under the size limit, not a link, is read; cite inserts only a pointer that passes the pointer check.
10. **AC-10 (work controls):** `app.build_start` takes no `target` and starts the console's build with `optimistic` only when ticked; quarantine as the console's, with no unquarantine; the restart banner never acts on its own; timers listed under `read` without their prompts, the prompt only through `app.timer_get` under `private`, set (seat) and cancelled (no seat).
11. **AC-11 (org):** the Org view is `org.view`'s, inert, with no change offered.
12. **AC-12 (settings narrow only):** `app.settings_set` accepts `reduce_motion`, and `pace` only as a move toward `frugal` from the current value; `frugal` → `balanced`, `balanced` → `sprint` and every `role_tier.*` are refused, **from both `app.settings_set` and `app.settings_accept`**; `app.session_solo` accepts `true` only; after each accepted change, effective permissions, `mission_budget_usd` and the other budgets and caps, and provider restrictions read back unchanged, and Council and review diversity too except for solo (section 2.3 C1 item 2); a proposal off the list cannot be accepted or dismissed from the app and says where to act; accept is bound by the proposal's hash.
13. **AC-13 (review):** a rule is accepted only with the hash of the rule drawn, and only into its proposed scope or `workspace` (a wider scope is refused); reject, unteach and teach go through the console's paths; the typed-lesson form is never pre-filled; held research is ratified (noted, not validated) only by entry id with its hash (a `../` or any path is refused), or discarded or passed through the console's paths; a provisional decision is kept or reverted bound by its hash, under `review` only.
14. **AC-14 (`source` card):** counts and the host's forms, no page text; only `{"choice": "trust", "kind": "<kind>"}` from the closed list, `reject` or `not_now`; no kind preselected; Trust cannot be sent without one; no button focused or answering on Enter; refused without H2's nonce.
15. **AC-15 (`fetch_request` card):** at most 10 items, each marked in words as a web address or a search query; URLs in full and ASCII with marks; queries exact and with their provider; every item unticked at first; the answer is ascending indices or `decline`, built from ticks; approve with no tick cannot be sent; each tick calls `guard_rearm` and the next act waits 500 ms.
16. **AC-16 (policy and navigation):** the policy holds the added directives and loosens nothing; navigation away from the app's origin and new windows are refused; external links open only through `open_url`.
17. **AC-17 (nonce):** every act section 3 marks "yes" in the nonce column (decision and digest answers included) is refused by the bridge without a nonce issued for that item and hash, with a used, unknown or other item's nonce, and with one issued under 500 ms before; a nonce works once, is stripped before the daemon call, and is never written to disk or a log.
18. **AC-18 (wording, rows, ids):** an older daemon's card says "update" whatever the key holds; no row moves under the pointer or within 1 s of a click; items whose names hold a bidirectional mark, a control character and a look-alike open.
19. **AC-19 (Stop elsewhere):** Stop on a non-attached running row sends `app.daemon_stop` only on a short-lived connection, claims no seat, and confirms once with the count only when tasks run.
20. **AC-20 (Linux):** X1 on Linux recorded with the kill criterion applied; no macOS-only call fails off macOS; the app's tests run in Linux CI.
21. **AC-21 (live and rehearsal):** each of H6's live checks is recorded in its tracker row with date, versions and outcome, or "not run" with why; **each of the six rehearsed workflows is recorded as a pass**, a non-Council raised decision among them; a fail or "not run" leaves the row open for 146 R1.
22. **AC-22 (every view):** H1's shared hostile fixture renders inert in every existing view and in every view this spec adds; acting commands are called only from their named buttons; nothing moves under reduce motion.
23. **AC-23 (provenance):** an item pinned, saved, dropped or resumed keeps its source's most-tainted, lowest-trust level and its author (role, host, page or "a file dropped on the app"; a dropped file is `external_untrusted`), and records `selected_by: app:<key name>` separately; a later ingestion (a pack, a retrieval, a consolidation) sees the source's level and author, never the operator as author (a fixture of a fetched page pinned and then retrieved); **round trip**: a mission exported, its file dropped back and saved, is stored untrusted and not as the operator's.
24. **AC-24 (what is acted on is what was shown):** every bound item's hash is computed by the daemon and returned with it; the view draws every field the hash covers, or marks each cut, and the act's button stays disabled until a cut item has been shown whole; a test cuts a field, clicks the act, sees it refused, shows all, waits 500 ms, and sees it sent.

## 6. Observed premises and build-time checks

**Read from the code on main (94a21b53), not run:**

| # | Premise | Where |
| :-- | :-- | :-- |
| P1 | every console method a gap row needs exists and needs the console scope | `crates/delphi-engine/src/service.rs` (the dispatch match) |
| P2 | `decision.list` starts a brief for each plain card decision when read | `service.rs` (`decision_list`, `spawn_brief`) |
| P3 | the console writes the notebook itself and runs `delphi kb import` for `/save` | `ui/src/research.ts`, `ui/src/save.ts`, `ui/src/app.tsx` |
| P4 | `handoff.resume` takes the console's `cwd` and sends the task to the envelope's `target_agent`, or the orchestrator; `pending.ratify` takes a `rel`; `decisions.review` is bound by `payload_blake3` | `service.rs` (`handoff_resume`), `ui/src/run.ts`, `ui/src/decisions.ts` |
| P5 | `session.new`, `session.solo`, `settings.*`, `retro.*` and `pending.*` are seat-only for a console; `timer.set` and `timer.cancel` are fenced, not seat-only | `crates/delphi-core/src/seat.rs` |
| P6 | the app's policy has no `script-src`, `object-src`, `base-uri` or `form-action`, and there is no `on_navigation` handler | `app/src-tauri/tauri.conf.json`, `app/src-tauri/src/` |
| P7 | the app's one sink is `export_page`/`print_page` through `page_gate` | `crates/delphi-engine/src/egress.rs` |
| P8 | `app.approval_resolve` takes the four fixed answers; 098's per-kind answers are not built | 098 §20.10; 138a A2's tracker row |
| P9 | `delphi chat` has `/solo` and `/decisions` but no `/settings`, `/pace` or `/attest`; there is no `delphi settings`, and `delphi xenia` has no attest subcommand; `delphi decisions`, `delphi validation`, `delphi retro` exist | `crates/delphi/src/chat.rs`; `delphi help` with a scratch home |
| P10 | agents raise decisions with `raise_decision` (kinds `spec`, `question`, `council`, `release`, `budget`); `decision.resolve` answers only `raised:` ids; digest items are answered by `digest.act`; today only the console's decisions pane answers either | `crates/delphi-engine/src/tools.rs` (`raise_decision`), `service.rs` (`decision_resolve`, `digest_act`), `ui/src/inbox.ts` |
| P11 | `digest.act` answers every digest kind in one method: an accepted acquisition starts `run_accepted_sources` in the background (`acquire_decided`); a consolidation proposal is acted on by `consolidate::act`; a provisional note marked wrong moves its file; an `accept-all-…` card can reject one claim of a batch (`accept_all::act`); claim reviews and staged notes record a reading | `service.rs` (`digest_act`, `acquire_decided`) |

**Build-time checks** (each done and written into the named slice's tracker row before that slice's code):

- **B1 (P4b; also P4a):** the trust tier and taint `delphi kb import` gives an imported reply today, and whether the notebook's frontmatter lets a pinned reply be read later as the operator's. AC-23 is written to the answer.
- **B2 (C2, C3):** whether `retro.accept` and `pending.ratify` already bind the content they accept inside the engine; if not, C2 and C3 add the binding, not only the app's hash.
- **B3 (P3):** the taint and the author a task started by `handoff.resume` carries today.
- **B4 (answered):** `pending.pass` runs inline: `service.rs`'s `pending_pass` calls `run_pass` in a blocking task and returns what moved; it queues no work, so its fence is the call's own commit (AC-2). How a timer's turn starts when it fires is P6's to read before its code.
- **B5 (P1, P3):** whether a mission's title or a decision's label is operator text; if so, it moves under `private` or is shown as an id.
- **B6 (P2):** that a Council's request for a choice is a `raised:` decision of kind `council` on main, (consolidation proposals are digest picks, P11); the generic card is written to the answer.
- **B7 (P4b):** whether the app's `read` knowledge-base reads (`kb.search`, `kb.get`) skip private-scope entries (the `private` content label); if not, a reply quoting a prompt is refused, not saved.

## 7. Verification plan

| Criterion | Test or check |
| :-- | :-- |
| AC-1 | `crates/delphi/tests/app_grants.rs`; `app_keys::tests::spec_138b_ac_1_each_method_is_under_its_grant_only`; `app_keys::tests::spec_138b_ac_1_an_old_key_record_gains_no_new_grant_on_upgrade`; `app_keys::tests::spec_138b_ac_1_pairing_offers_private_only_on_an_explicit_yes`; `app_keys::tests::spec_138b_ac_1_settings_and_review_at_pairing_only_where_the_carrier_guards_the_key`; `crates/delphi-engine/tests/app_socket.rs::spec_138b_ac_1_a_revoke_between_two_calls_refuses_the_second` (each new acting method); `service::tests::spec_138b_ac_1_every_new_act_writes_app_request_without_text`; `daemon.rs::spec_138a_ac_6_an_agent_with_only_delphi_tools_reaches_no_app_method` (extended) |
| AC-2 | `seat::tests::spec_138b_ac_2_new_app_methods_are_on_the_seat_lists`; `app_socket.rs::spec_138b_ac_2_a_take_between_call_and_commit_fails_each_seat_method`; `service::tests::spec_138b_ac_2_a_timer_set_from_the_app_does_not_fire_for_a_lost_seat`; `service::tests::spec_138b_ac_2_after_a_restart_an_app_timer_waits_in_the_banner`; `app_socket.rs::spec_138b_ac_2_a_take_before_commit_stops_an_accepted_acquisition_from_capturing` |
| AC-3 | `app_socket.rs::spec_138b_ac_3_the_accepted_set_equals_the_gate_file` |
| AC-4 | `app/test/work.test.ts::spec 138b AC-4 …`; `app/test/motion.test.tsx::spec 138b AC-4 …` |
| AC-5 | `service::tests::spec_138b_ac_5_owed_list_carries_no_body_lists_every_raised_and_digest_decision_and_starts_no_brief`; `app/test/work.test.ts::spec 138b AC-5 …`; `app/test/work.test.ts::spec 138b AC-5 a hostile id never reaches a copyable command` |
| AC-6 | `app_socket.rs::spec_138b_ac_6_every_private_method_needs_private`; `app/test/history.test.tsx::spec 138b AC-6 …`; `app/test/notes.test.tsx::spec 138b AC-6 …` |
| AC-7 | `service::tests::spec_138b_ac_7_each_raised_kind_and_each_digest_kind_are_answered_bound`; `service::tests::spec_138b_ac_7_digest_answer_and_digest_review_refuse_each_others_kinds`; `app_socket.rs::spec_138b_ac_7_digest_review_needs_review_and_the_seat`; `service::tests::spec_138b_ac_7_decision_get_starts_no_brief`; `service::tests::spec_138b_ac_7_of_a_console_and_an_app_answer_exactly_one_commits` (20 rounds); `app/test/decision.test.tsx::spec 138b AC-7 …` |
| AC-8 | `service::tests::spec_138b_ac_8_handoff_resume_needs_an_id_binds_target_agent_takes_no_folder_and_keeps_taint`; `service::tests::spec_138b_ac_8_session_and_mission_twins`; `app/test/handoff.test.tsx::spec 138b AC-8 resume only on an opened handoff` |
| AC-9 | `app_socket.rs::spec_138b_ac_9_export_is_refused_to_control_without_private`; `crates/delphi-engine` `export::tests::spec_138b_ac_9_every_session_across_a_reconnect_and_a_restart`; `export::tests::spec_138b_ac_9_private_unlabeled_history_and_key_are_excluded_and_no_operator_author`; `app/src-tauri` `export::tests::spec_138b_ac_9_the_file_is_0600_and_named_from_the_id`; `service::tests::spec_138b_ac_9_pin_and_save_refuse_a_changed_item`; `service::tests::spec_138b_ac_9_a_reply_quoting_a_prompt_is_labelled_private`; `drop::tests::spec_138b_ac_9_a_path_from_the_webview_is_refused`; `drop::tests::spec_138b_ac_9_only_a_regular_owned_md_file_under_the_limit`; `app/test/compose.test.ts::spec 138b AC-9 cite inserts a checked pointer only` |
| AC-10 | `service::tests::spec_138b_ac_10_*`; `app/test/work.test.ts::spec 138b AC-10 the restart banner never acts on its own` |
| AC-11 | `app/test/org.test.tsx::spec 138b AC-11 …` |
| AC-12 | `service::tests::spec_138b_ac_12_pace_moves_only_toward_frugal_from_set_and_accept`; `service::tests::spec_138b_ac_12_role_tier_and_solo_off_are_refused`; `service::tests::spec_138b_ac_12_permissions_mission_budget_usd_providers_and_diversity_do_not_change`; `app/test/settings.test.tsx::spec 138b AC-12 …` |
| AC-13 | `service::tests::spec_138b_ac_13_a_changed_rule_or_held_entry_is_refused`; `service::tests::spec_138b_ac_13_retro_accept_scope_is_the_proposed_one_or_workspace`; `service::tests::spec_138b_ac_13_pending_ratify_takes_an_id_and_refuses_a_path`; `service::tests::spec_138b_ac_13_review_twins_are_the_consoles`; `app/test/lessons.test.tsx::spec 138b AC-13 the form is never pre-filled` |
| AC-14 | `app/test/card.test.ts::spec 138b AC-14 …`; `answer::tests::spec_138b_ac_14_a_source_answer_has_only_its_shape_and_trust_needs_a_kind` |
| AC-15 | `app/test/card.test.ts::spec 138b AC-15 every item starts unticked and urls and queries are marked as such`; `…AC-15 a query item shows its exact string and its provider inert`; `answer::tests::spec_138b_ac_15_a_fetch_request_answer_is_ascending_indices_or_decline`; `nonce::tests::spec_138b_ac_15_a_tick_rearms_the_guard` |
| AC-16 | `answer::tests::spec_138b_ac_16_the_policy_has_the_added_directives`; `tests::spec_138b_ac_16_navigation_away_and_new_windows_are_refused` |
| AC-17 | `nonce::tests::spec_138b_ac_17_an_act_needs_a_fresh_nonce_for_its_item_used_once`; `nonce::tests::spec_138b_ac_17_a_nonce_under_500_ms_is_refused`; `nonce::tests::spec_138b_ac_17_the_nonce_is_stripped_and_never_reaches_disk_or_a_log`; `nonce::tests::spec_138b_ac_17_a_decision_or_digest_answer_without_a_fresh_nonce_is_refused` |
| AC-18 | `app_socket.rs::spec_138b_ac_18_hello_lists_the_methods_the_key_may_call_here`; `app/test/card.test.ts::spec 138b AC-18 …`; `app/test/rows.test.tsx::spec 138b AC-18 …`; `app/test/open.test.tsx::spec 138b AC-18 …` |
| AC-19 | `bridge::tests::spec_138b_ac_19_stop_elsewhere_sends_daemon_stop_only_and_claims_no_seat`; `app/test/workspaces.test.tsx::spec 138b AC-19 …` |
| AC-20 | section 6 read in H5's pull request; `nap::tests::spec_138b_ac_20_nap_is_a_no_op_off_macos`; the Linux CI log |
| AC-21 | the tracker rows of 138a (A1, A2, L1, W1, D2) and of this spec's H6, each rehearsed workflow marked pass |
| AC-22 | `app/test/inert.test.ts::spec 138b AC-22 the shared hostile fixture is inert in every view`; `app/test/call-sites.test.ts`; `app/test/motion.test.tsx::spec 138b AC-22 …` |
| AC-23 | `service::tests::spec_138b_ac_23_pin_save_drop_and_resume_keep_the_most_tainted_level_and_author`; `service::tests::spec_138b_ac_23_a_pinned_fetched_page_is_retrieved_with_its_taint_not_as_the_operators`; `service::tests::spec_138b_ac_23_export_drop_save_round_trip_stays_untrusted` |
| AC-24 | `app/test/bind.test.tsx::spec 138b AC-24 a cut item cannot be acted on until shown whole`; `service::tests::spec_138b_ac_24_every_bound_item_carries_the_daemons_hash` |
| Gates | `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `cargo run -q --locked -p delphi -- lint --repo .`, the app's `npm test` and `cargo test` in `app/src-tauri` |

## 8. What is not verified

1. **The methods and parameters of section 2** were read from `service.rs`, `tools.rs` and `ui/src`, not called. The engine facts of section 6 (B1-B3, B5-B7) are checked at build time, not here.
2. **The A2 re-check's P3-1** reached this draft as a one-line summary; its text was not found. H3's builder confirms the case first.
3. **Spec 098's payloads** are not built (A1-S2, S3, S6); K1 and K2 follow 098's settled shapes (#1013).
4. **Whether `frame-ancestors` holds** in the injected policy, on macOS and Linux.
5. **The hours** are provisional (section 4).
6. **That `private` adds little friction.** OD-4's revisit line says what would show otherwise.
7. **That the app is the interface in use** (138a §2.7's counts; the checkpoint of section 4).

## 9. Decisions for the operator

**Decided 2026-12-05.** The operator's words, verbatim: "for 138b and 1015 follow the current recommendations". OD-1 to OD-3, OD-5 to OD-7, OD-9 and OD-10 take their recommendations. **OD-4 was reopened and re-decided the same day**, after Council t_0013, in the operator's words as given (the stray closing quotation mark is theirs [sic]): "reopen OD-4 with a private-read grant, fold in the Council's changes" but if it introduces undue friction we'll roll back this change too". OD-8 was settled by spec 098's owner (#1013, merged).

- **OD-1, decided:** split by readiness: 138b holds P, C, K and H; the rest of 138a §10 goes to spec 138c (section 10). Nineteen slices exceed spec 133 §2.3's guidance of about eight; one spec because 146 OD-8 asked for the remaining parity work as "one spec and one decision about its order", and K and H edit A2's files.
- **OD-2, decided:** P, C, K and H do not wait for 138a §2.7's counts; 138c does, with its tripwire; the counts are shown to the operator at section 4's checkpoint. Gate-file slices merge as same-spec bundles of up to five (section 3 explains why CONTRIBUTING allows it).
- **OD-3, decided:** new grants `settings` and `review`, each with a red-team read, given at terminal pairing where the carrier guards the key, never by code, and never by upgrade. No `curate`.
- **OD-4, re-decided:** a new explicit grant for the operator's private records: history, the notebook, the context report, the export, and every body that can quote the operator (section 3). **Named `private`** rather than the operator's "private-read", only so it does not read as the existing `delphi private-read` command (spec 103); the operator confirmed the name ("keep private"). No existing key and no key paired by code gets it; terminal pairing on a proven setup offers it with an explicit question that **defaults to yes** and can be declined; `delphi app grant <name> private` gives it. **Settled by the operator, 2026-12-05 ("B, keep private, approve 138b"):** the offer defaults to yes ("B"), and the name `private` stands ("keep private"). Lists under `read` carry no bodies. **Revisit if friction:** if the operator has to re-pair or re-grant to read History, the notebook or a decision more than about once a week, or `delphi app log --stats` shows `private` refusals **from views the operator opened** recurring (more than about five a week; background refreshes are not counted), the operator may roll these methods back, **into `control`** (not `read`), by an amendment, as their words allow.
- **OD-5, decided:** Stop on a non-attached workspace confirms once with the count only when tasks run; pin and save are under `control`.
- **OD-6, decided:** `/attest` stays at a terminal, through chat `/attest`, which the 146 amendment adds (section 2.6).
- **OD-7, decided:** the export is written to Downloads and shown with `reveal`; no plugin. (Its content is built by the daemon and it is under `private`, section 2.2 P4a.)
- **OD-8, settled by spec 098's owner** (PR #1013, merged): the trust answer carries `kind`, checked against a closed list with no default; every `fetch_request` item starts unticked; S6 follows no redirects.
- **OD-9, decided:** Linux is measured and fixed only (H5).
- **OD-10, decided:** a review before approval. Council t_0013 read the first draft, a red-team seat read the full amended text, and a re-check followed (section 11); the operator then approved the spec ("B, keep private, approve 138b").

The original questions, with the recommendations as first proposed:

| OD | Question | Recommendation (as first proposed) | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | 138a §10 listed about 45-65 h of richer controls for 138b, and spec 146 added 18 gap rows. Keep all of it in one spec, or split? | Split by readiness: P, C, K and H here; 138a §10's enrichments to a spec 138c after the counts. | proposed: yes | none |
| OD-2 | 138a §10 said 138b is written after Cut 2 and two weeks of 138a §2.7's counts. Build 138b before the counts? | Yes for P, C, K and H; no for 138c. Bundle gate-file slices. | proposed: yes | P, C |
| OD-3 | Settings and the review acts need authority the four grants do not give. Two new grants as spec 120 §5 foresaw, or fold them into `control`? | Two new grants, `settings` and `review`, at terminal pairing on the carrier condition, never by code. | proposed: yes | C1-C3 |
| OD-4 | History records and the mission notebook are the operator's private records. Under `read` (which pairing by code also gives) or only for a key holding `control`? | First proposed: under `read`. Re-decided after Council t_0013: a new grant (above). | proposed: yes | P1-P4b, C1-C3 |
| OD-5 | Stop on a workspace the app is not attached to: confirm or not? And pin and save: under `control`, or the `review` grant? | Confirm once with the count only when tasks run; pin and save under `control`. | proposed: yes | H4, P4a, P4b |
| OD-6 | `/attest` (146 row 27): build it in the app, or keep it at a terminal? | Keep it at a terminal, by a 146 amendment (with chat `/attest`, which does not exist yet). | proposed: yes | 146 R1 |
| OD-7 | Where does Export write: Downloads with no plugin, or a save dialog? | Downloads, then `reveal`. | proposed: yes | P4a |
| OD-8 | Spec 098's shapes: the `kind` in a trust answer, and whether any `fetch_request` item starts ticked. | Settled by spec 098's owner (#1013, merged). | — | none |
| OD-9 | Linux: measure and fix only, or release the app on Linux? | Measure and fix only. | proposed: yes | H5 |
| OD-10 | Approve this spec, and with what review? | A cross-family review before approval, then the operator's approval. | — | all |

## 10. Deferred to spec 138c

Written after 138a §2.7's counts (the forecast is checked on 2027-01-15), with 138a §2.7 item 4's tripwire. Off the retirement's critical path. None is built or approved here.

| Item | From | Hours (guess) |
| :-- | :-- | --: |
| Spike X2: OS notifications from the unsigned app, with 138a §10's kill criterion | 138a §10 | 2-3 |
| Notifications for a waiting card (the Tauri plugin amends spec 111 §2), shaped by X2 | 138a §10; 136 §3.7 item 4 | 6-9 |
| An activity feed of what agents did since the operator last looked, with undo where an act has one | 138a §10 (plan E1) | 8-12 |
| Batch answers: one tier, one origin, never Red | 138a §10 (plan E2) | 5-7 |
| "What this will execute" on merge and run cards | 138a §10 (plan E4) | 5-7 |
| Per-project trust profiles and the merge classifier, if the counts show merge cards are the friction | 138a §10 (plan 4.3, 4.7, E3) | 4-6 |
| **Subtotal** | | **30-44** |

## 11. Review

**First draft, 2026-12-05**, by the architect seat in a Claude Code session, from spec 138a, spec 146 §2.1 and §5, spec 098 §20.3 and §20.10 and its build plan, the 138a tracker rows, and pull requests #989-#992, #1010 and #1011.

**Council t_0013, 2026-12-05** (record: `missions/2026-12-03-app-control-plane-138a/councils/002-council-review-of-spec-138b.md`). Seats: architect (claude) and strategist (openai); the red-team seat (gemini) abstained with an empty finish. Both answering seats: approve with named changes (option B). Both read a truncated copy. Folded in, at the operator's word: the new grant for private records (OD-4); daemon-built exports; provenance through pin, save and handoff; native drops; hashes of what was shown; `app.decisions_review` under `review` only; narrowing-only settings; H2's nonce on settings, review and the typed lesson, with the statement that it proves no human act; behavioural grant and seat tests; H1 and H2 first and P4 split; the 146 dependency (section 2.6); K, H4, H5 and 138c off the retirement path; provisional hours; the investigator's checks as B1-B7. Not folded in: the architect's alternative of History and the notebook under `control` (the operator chose a new grant).

**Red-team read of the full text at ded0c990, 2026-12-05** (single seat; verdict "do not approve", two P0s). Folded in:

- **P0, export under `control` got around the private grant:** `app.export` moved under `private`; AC-9 refuses it to a key with `control` and no `private`.
- **P0, raised and digest decisions would lose their only answer surface at 146 R1:** the owed list lists every open raised and digest decision; a generic decision card (`app.decision_get`, `app.decision_resolve`, `app.digest_act`) answers any of them, Council choices included (B6 checks they are `raised:`); a non-Council raised decision is in H6's rehearsal; 146 row 19 corrected (section 2.6).
- **P1:** "most-tainted, lowest-trust level" everywhere; the body-reading methods named, each with one grant, a gate-file row and an AC, bodies that can quote the operator under `private`; `pace` only toward `frugal`, from set and accept; AC-3 is an equality with the gate file; AC-24 (the daemon's hash, the whole item drawn before acting); dropped files `external_untrusted`, no `author: operator` in exports, the round-trip fixture; the handoff's `target_agent` bound and drawn, no fallback without an id.
- **P2:** H3 moved beside H2; seatless pins, saves, lessons and review answers justified; AC-21 requires a pass; OD-4's rollback target is `control` and its signal counts only refusals from opened views; the grant named `private` (the operator's word, renamed for clarity, revertible); solo mode against diversity stated; `retro_accept`'s scope limited; bundling against CONTRIBUTING explained; red-team reads added for H1, P5 and P6; ids in copyable commands checked and quoted; `pending_ratify` by id; `timer.list` without prompts; the timer fence across a restart; a saved reply quoting prompts labelled `private`; B4 answered (`run_pass` inline).
- **P3:** the front matter's count of engine facts; the operator's stray quotation mark marked [sic]; `build_start` without `target`; the bridge checks and strips the nonce; `guard_rearm` defined in H2 for K2; `mission_budget_usd` named; a named carrier-condition test; the export file `0600`, named from a validated id; the 146 chat slice's hours (about 3-5 h, counted in 146); the strategist's tripwire folded in as section 4's checkpoint.

**Not folded in:** the 146 amendment itself is not drafted in this pull request (one spec per pull request); section 2.6 states its content as a dependency.

**Red-team re-check of 46bd83f9, 2026-12-05** ("approve once one P1 is fixed"). Folded in: `digest.act` split by effect into `app.digest_answer` (`answer`: claim reviews and staged notes, record-only choices) and `app.digest_review` (`review`, seat-required and fenced: acquisitions, which start a capture; consolidation and provisional notes, which move memory; the accept-all card's reject, which changes validation), with 116 §6 and 052 §3.3 in the Amends line and the `accept-all-…` card named; `private` required for five of the six no-fallback rows, recorded in H6; the engine-facts count; "private-scope items" for the content label; AC-7's nonce case moved to the bridge's AC-17 test; what a halt at the checkpoint leaves; the digest id form for `app.decision_get`. **Settled by the operator** ("B, keep private, approve 138b"): the `private` offer at terminal pairing defaults to yes; the name `private` stands; the spec is approved.

**Review trail:** Council t_0013 (first draft) → red-team read of the full text at ded0c990 → red-team re-check of 46bd83f9 → the operator's approval, 2026-12-05: "B, keep private, approve 138b".

## 12. Amendment 138b-A1 (operator, 2026-12-06): the five corrections spec 146 §12.7 lists (erratum)

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "1028 is approved please merge it"` (#1028 is this amendment's pull request; the words were relayed to the drafting session by the coordinator of the operator's host session). OQ-A1-1 and OQ-A1-3 are resolved; OQ-A1-2 is left open (§12.6). Drafted by a builder session on 2026-12-05, at the request of the operator's host session, to carry out spec 146 §12.7, whose OQ-6 the operator decided ("1020 decisions as recommended", 2026-12-05): 138b is corrected by an erratum, sent as its own pull request on 138b after the 146 amendment. No Council or Panel has read it. Spec 138b keeps its status and its original `approved_by`. The text of sections 1 to 11 is not edited in this pull request: each item below says what the named text reads as once this amendment is approved, and where they differ this section's text governs. It holds exactly the five items of 146 §12.7 and nothing else.

### 12.1 Why

Spec 146's amendment 146-A1 (146 §12) read main at 8913ed0c and found five places where 138b's text misstates what is on main or what 138b itself orders. 146 did not edit 138b (one spec per pull request) and listed the five in its §12.7. Two would misdirect a builder (the `/attest` and `delphi validation` fallbacks), two misstate 138b's own order and grants (the checkpoint's rows, `private` on row 33), and one names the function C1 must share with chat. 146 OQ-6 records that the corrections change no 138b slice; item 5 is the one exception, stated below.

### 12.2 The corrections

1. **Chat `/attest` is the key-fact check, not the Xenia signing card** (146 §12.7 item 1; 146 §12.1 item 3).
   - **The change.** §2.6 item 1's words "and `/attest` (the console's `xenia.attest.prepare` and `xenia.attest.decide`, with its code). On main none exists in `delphi chat` and no CLI command covers them" read: "and `/attest` (the console's `/attest`, which is `delphi kb attest --list [<page-id>]` and `delphi kb attest --yes|--no <claim-id>`: the key-fact check). On main none of the three exists in `delphi chat`; `delphi kb attest` covers `/attest` at a terminal, and no CLI command covers `/settings` or `/pace`." §6 P9 reads: "`delphi chat` has `/solo` and `/decisions` but no `/settings`, `/pace` or `/attest`; there is no `delphi settings`; the console's `/attest` is `delphi kb attest` (on main); `xenia.attest.prepare` and `xenia.attest.decide` are the steward's signing card, reached by the console's `/xenia` (146 row 25, `terminal: delphi xenia`), not by `/attest`; `delphi decisions`, `delphi validation`, `delphi retro` exist", with `ui/src/save.ts` (`attestCommand`) and `crates/delphi-engine/src/kb_extract.rs` (`attest_cmd`) added to its "Where".
   - **Lands in:** no slice; this text only. 138b builds nothing for row 27 (OD-6; §2.3 C3 item 3), and the chat command is 146's slice A1-C3 (146 §12.5 item 4).
   - **Slices' files, hours, criteria, red-team reads:** none changed.
   - **Gate paths:** none.
2. **Row 28's terminal fallback is chat `/validate`, not `delphi validation`** (146 §12.7 item 2; 146 §12.1 item 4).
   - **The change.** §2.6 item 3's last sentence reads: "Row 22 keeps its terminal fallback (`delphi decisions`, on main); row 28's is chat `/validate`, which 146's slice A1-C3 adds (`delphi validation` works on validated facts and the claim queue and does not reach held research); both gain C3."
   - **Lands in:** no slice; this text only. C3 (§2.3 item 2) is unchanged; chat `/validate` is 146's A1-C3 (146 §12.5 item 5).
   - **Slices' files, hours, criteria, red-team reads:** none changed.
   - **Gate paths:** none.
3. **A halt at the checkpoint does not leave rows 34, 35 and 37 open** (146 §12.7 item 3; 146 §12.4 item 1).
   - **The change.** In §4 item 3, the rows a halt leaves open read: "(3, 7, 8, 9, 11, 26, 49, 52, and C's rows 10, 22, 28, 29, 30, 41, 43)". P3, which closes rows 34, 35 and 37 with row 46, comes before the checkpoint (§4 item 2).
   - **Lands in:** no slice; this text only. §4's order is unchanged.
   - **Slices' files, hours, criteria, red-team reads:** none changed.
   - **Gate paths:** none.
4. **`private` is needed for six of the six no-fallback rows** (146 §12.7 item 4; 146 §12.3 item 2).
   - **The change.** §1's paragraph opens: "**The `private` grant is required for all six no-fallback rows** (19, 33, 36, 39, 46, 51: the decision bodies, a Council's choice, the export, History, the handoff body and the notebook). Row 33's Follow works without it, but its Choose opens the Council's decision through `app.decision_get`, which is under `private` (§2.2 P2 item 1)." The rest of the paragraph stands. H6 (§2.5) gains, after item 2: "All six need `private`, row 33's Choose included; the tracker row records whether the key held it, as below." (H6's own text never gave a count; the "five of six" it recorded came from §1 and §11's note of the red-team re-check, which stays as the record of that read.)
   - **Lands in:** no build slice; H6's guide (`docs/guides/app-live-checks.md`) says it when H6 writes it. P2 already puts `app.decision_get` under `private`; no grant moves.
   - **Slices' files, hours, criteria, red-team reads:** none changed. AC-21 already requires a pass on each of the six; 146 §12.3 item 2 adds, on 146's side, that a run with `private: no` leaves the row open.
   - **Gate paths:** none. `app_grants.toml` gains nothing from this item: P2 lists `app.decision_get` under `private` as already designed.
5. **C1 names `settings_narrow::allowed` as the one function behind `SETTINGS_FROM_APP`, shared with chat** (146 §12.7 item 5; 146 §12.5 item 3).
   - **The change.** §2.3 C1 item 1 gains: "`SETTINGS_FROM_APP` is `settings_narrow::allowed(current, key, value)` in `crates/delphi-core` (spec 146 §12.5 item 3): the one function that decides which settings move narrows, shared with `delphi chat`'s `/settings` and `/pace` (146 slice A1-C3). It allows `reduce_motion` (either value), `pace` toward `frugal` from the current value, and `solo` on, and refuses every other move and any key it does not list. Whichever of C1 and 146 A1-C3 lands first writes it; the other uses it."
   - **Lands in:** C1.
   - **Slices' files, hours, criteria, red-team reads:** **C1's files change**: `crates/delphi-core/src/settings_narrow.rs` (new, unless 146 A1-C3 wrote it first) joins C1's row in §4, and `SETTINGS_FROM_APP` in `service.rs` calls it rather than holding its own list. C1's hours (6-8) and lines are unchanged: the check was already C1's, and only its home moves. AC-12 is unchanged; 146's AC-15 checks that the two callers share the function. C1's red-team read is unchanged in count and reads the shared function as part of C1's boundary (§3's `SETTINGS_FROM_APP` row).
   - **Gate paths:** none added by this item. C1 already changes `app_grants.toml` for its own methods (§4); this item adds nothing to it or to `merge-gates.toml`.

### 12.3 Against what is built and being built

- **H1 (built, #1022):** none of the five touches the policy, the navigation guard or the inert suite. No conflict.
- **H2 (§2.5, being built):** none touches the nonce, `guard_rearm` or the bridge. Item 5 changes where C1's settings check lives, not the settings form's nonce, which H2 issues as designed. No conflict.
- **146 A1-C3 (not built; tracker `146/A1-C3.md`):** item 5 makes C1 and A1-C3 share one file; whichever lands second must use it, not write a second copy. An ordering note, not a conflict.

### 12.4 Slice

| Slice | Content | Hours |
| :-- | :-- | --: |
| A1-S0 | this section and `compiled/`; no tracker file, since it builds nothing and moves no slice's state | under 1 |

No build slice is added. C1's row in §4 gains one file (item 5); section 4's total is unchanged.

### 12.5 Acceptance criteria

- **AC-A1-1.** `delphi specs compile` and `delphi lint --repo .` pass with this section.
- **AC-A1-2.** When C1 is built, its tracker row names `settings_narrow::allowed` as the function behind `SETTINGS_FROM_APP`, and `service.rs` holds no second list of keys settable from the app (C1's red-team read and 146's AC-15).

### 12.6 Decisions

**Decided** by the operator on 2026-12-06 ("1028 is approved please merge it").

- **OQ-A1-1: approved as written (2026-12-06).**
- **OQ-A1-2: left open at approval; not adopted.** The row-27 sentence of §2.3 C3 item 3 is a candidate for a later erratum. **Resolved by 138b-A2 (§13, 2026-12-06),** which corrects that sentence as recommended here.
- **OQ-A1-3: resolved as recommended at approval:** §§1-11 stay as written, §12 governs.

The questions as they were put:

- **OQ-A1-1. Approve as written?** Recommend yes: four items correct text only, and the fifth moves C1's check into a shared function at no added cost.
- **OQ-A1-2. §2.3 C3 item 3's last sentence.** It says of row 27 "Today no terminal command reaches it (section 6, P9)". With item 1, `delphi kb attest` reaches it at a terminal. 146 §12.7 does not list this sentence, so this amendment does not change it. Recommend reading it, on approval, as "Today `delphi chat` has no `/attest`; `delphi kb attest` is its terminal command (section 6, P9)". Alternative: leave it to a later erratum.
- **OQ-A1-3. Folding the text in.** Recommend that sections 1 to 11 stay as they are and this section governs where they differ, as spec 094's amendments do. Alternative: once approved, a follow-up pull request edits §1, §2.3, §2.5, §2.6, §4 and §6 in place.

## 13. Amendment 138b-A2 (operator, 2026-12-06): row 27's terminal command (erratum)

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "2 yes fix it. 3 follow your recommendation."` (item 2 of those words, which approves this fix; relayed to the drafting session by the orchestrator of the operator's host session). It resolves OQ-A1-2 (§12.6). Drafted by a builder session on 2026-12-06. No Council or Panel has read it. Spec 138b keeps its status and its original `approved_by`. As in §12, the text of sections 1 to 11 is not edited: the item below says what the named text reads as, and where they differ this section's text governs.

### 13.1 Why

§12.2 item 1 (138b-A1) corrected what chat `/attest` is: the console's `/attest` is the key-fact check, `delphi kb attest --list [<page-id>]` and `delphi kb attest --yes|--no <claim-id>`, which is on main. §2.3 C3 item 3 still ends "Today no terminal command reaches it (section 6, P9)" of row 27, which item 1 made untrue: `delphi kb attest` reaches it at a terminal. 146 §12.7 did not list the sentence, so 138b-A1 left it open as OQ-A1-2.

### 13.2 The correction

1. **§2.3 C3 item 3's last sentence** reads: "Today `delphi chat` has no `/attest`; `delphi kb attest` is its terminal command (section 6, P9, as corrected by §12.2 item 1)." The rest of the item stands: row 27 is not built in 138b (OD-6), and chat `/attest` is 146's slice A1-C3 (146 §12.5 item 4).
   - **Lands in:** no slice; this text only.
   - **Slices' files, hours, criteria, red-team reads:** none changed.
   - **Gate paths:** none.

### 13.3 Slice

No slice is added or changed, and no tracker file is written: this section builds nothing and moves no slice's state.

## 14. Amendment 138b-A3 (operator, 2026-12-06): K1's "Show claims" deferred, and links to rejected hosts marked

**Status: approved.** `approved_by: operator (2026-12-06)  # on the operator's words, "merge #1045, #1046 and #1047, approve and merge 1048"`, recorded by the orchestrator session that holds the operator's turn. Drafted on 2026-12-06 by the orchestrator session that holds the operator's turn, after slice K1 (#1047) was built and red-team read. As in §12 and §13, sections 1 to 11 are not edited: where they differ, this section's text governs once it is approved.

### 14.1 Why

1. **"Show claims" (§2.4 K1 item 1) cannot be built in K1.** The daemon has no read that lists a source card's claims. Spec 098-A1 S3 (#1041) shipped `sources.cards` and `sources.blocked` only. Adding a read also needs an app-grant row, which is a gate path (`crates/delphi/tests/app_grants.toml`) and is merged on its own at a terminal, as #1042 was. K1 was built without it, and its tracker file says so. The red-team read of #1047 flagged the gap as spec drift.
2. **Links to rejected hosts.** 098-A1 S3 refuses every fetch from a rejected host and its subdomains, but the app still draws links to them like any other link. On 2026-12-06 the orchestrator and the 098-A1 builder agreed that the app should mark such links. S3 shipped the read for it (`sources.blocked` → `{hosts, covers_subdomains}`), and #1042 granted it under `read`.

### 14.2 The changes

1. **K1 item 1 ("Show claims") moves to a new slice, K1b.** K1 is complete without it. K1b adds a "Show claims" view that opens a source card's claims in their own view, drawn as untrusted text (inert, H1's suite). It reads a daemon method that spec 098 adds. The 098-A1 builder proposed `sources.claims {host}` → `{claims:[{id, text, status, source_url}], total}`, capped and paged; that spec's own amendment fixes the shape.
   - **Blocked by:** the daemon read on main, and its app-grant row merged at a terminal.
   - **Red-team read:** required, because it draws text from outside.
   - **Estimate:** 2-3 h.
2. **A new slice, K3, marks links to rejected hosts.** Wherever the app draws an outside link (Rich, card links, the Encyclopedia, DocView), a link whose host is in `sources.blocked` (or is a subdomain of a listed host) is drawn with a "rejected source" mark. `open_url` asks once before opening it. The list is read once per attach and again on a source event. A failure to read it marks nothing and is shown in the view's footer; it never blocks a link silently.
   - **Files:** `app/src/inert.ts` or a new `app/src/blocked.ts`, `Rich.tsx`, `app/src-tauri/src/lib.rs` (`open_url`'s confirmation), `app/test/`.
   - **Depends on:** H1 and K1.
   - **Blocked by:** none; `sources.blocked` is already granted.
   - **Red-team read:** required.
   - **Estimate:** 2-3 h.
3. **§4's table and totals** gain K1b (2-3 h) and K3 (2-3 h), off the critical path, like K1 and K2.

### 14.3 What it changes

- **Hours:** +4-6 h in all.
- **Criteria:** AC-14's "Show claims" part moves to K1b. K3 gets one new criterion: a link to a rejected host, or a subdomain of one, is marked and asks before opening, and a link to any other host is drawn as before.
- **Gate paths:** none here. K1b's grant row is a separate terminal PR in spec 098's work.

## 15. Amendment 138b-A4 (operator, 2026-12-07): P2's typed-note length and the record-only choices (erratum)

**Status: approved.** `approved_by: operator (2026-12-07)  # on the operator's words, "keep the review approval silent, merge 1069, and approve and merge 1070, 1068 is merged. what's remaining?"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). The same words confirm that `review` stays given at terminal pairing without a question, as §3 says. Drafted on 2026-12-06 by the orchestrator session that holds the operator's turn, after slice P2 (#1068) was built and its red-team read found the text and the code disagreeing on two points. As in §12 to §14, sections 1 to 11 are not edited: where they differ, this section's text governs once approved.

### 15.1 The corrections

1. **§2.2 P2 item 1, `conditions`:** reads "typed, at most **400** characters", not 500.
   - **Why:** the daemon keeps at most 400 characters of a raised decision's note (`decision_raised`'s `NOTE_MAX`, the same bound the console uses), so a 500-character limit would be cut silently.
   - **P2:** caps the note at 400 in the bridge and the window.
2. **§2.2 P2 item 2, `app.digest_answer`:** its choices read "the choices that only record a reading: keep and dismiss". `skip` is dropped.
   - **Why:** no record-only digest item offers `skip`. Claim reviews offer keep, check, confirm and dismiss; staged notes offer keep, check, promote and dismiss.
   - **Where `skip` lives:** only on the acquisition and on the accept-all card ("leave them"). Both are effectful and sit under `app.digest_review` (`review`), where the app already offers them.

### 15.2 What it changes

- **Slices, hours, criteria, red-team reads and gate paths:** no slice, hours, red-team read or gate path changes.
- **AC-7:** reads with the 400-character bound.

## 16. Amendment 138b-A5 (operator, 2026-12-07): P3 and P4a as built, stricter than the text (erratum)

**Status: approved.** `approved_by: operator (2026-12-07)  # on the operator's words, "merge 1083, approve and merge 1081 and 1082"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-07 by the orchestrator session that holds the operator's turn, after P3 (#1072) and P4a (#1071) were built, red-team read and merged. Their builds bind more than §2.2 and §3 wrote, on red-team advice. As in §12 to §15, sections 1 to 11 are not edited: where they differ, this section's text governs once approved.

### 16.1 The corrections

1. **§2.2 P3 item 2, new session:**
   - **Was:** `app.session_new {}`.
   - **Reads:** `app.session_new {session_blake3}`, the daemon's hash of the session that was drawn, refused when it has changed.
   - **Nonce:** the act takes H2's nonce bound to that session.
2. **§2.2 P3 item 4, reopen a mission:**
   - **Was:** `app.mission_open {mission_id}`.
   - **Reads:** `app.mission_open {mission_id, payload_blake3}`, the daemon's hash of the mission row that was drawn.
   - **Nonce:** the act takes H2's nonce bound to that row.
3. **§2.2 P4a item 1, export:** "Export session" and "Export mission" take H2's nonce (a form nonce, `export`) before the call.
4. **§3's table:** the nonce column reads "yes" for `app.session_new`, `app.mission_open` and `app.export`.
5. **§2.2 P4a item 2, pins:** in P4a, a pin is of a whole reply (bound to the reply's `output_blake3`) or a whole document (bound to `kb.get`'s hash). Passage pins, Encyclopedia-page pins and typed-text pins are **not built**. The red-team read found a typed pin with no form behind it to be a P1. They move to a later slice, with an app form, each needing its own red-team read.

### 16.2 What it changes

- **Behaviour:** none. The text now matches the merged code. Each change binds an act more tightly to what was drawn.
- **Slices and hours:** no slice or hours change.
- **Criteria:** AC-8 and AC-9 read with the bindings above.
- **Gate paths:** none.

## 17. Amendment 138b-A6 (operator, 2026-12-12): P6 narrowed to the restart banner for tasks, and bound to what was drawn (erratum)

**Status: approved.** `approved_by: operator (2026-12-12)  # "138b-A6 is approved merge 1132"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-11 by the orchestrator session that holds the operator's turn. It records two things:
- the operator's decision while P6 (#1129) was in review: "drop timers entirely for now — we can revisit later but for now let's just not worry about them", carried into spec 146 by amendment 146-A4 (§15 there, approved and merged in #1130);
- the bindings P6 was built with on the advice of the cross-family red-team reads (asks `t_0001` and `t_0002`, 2026-12-11).

As in §12 to §16, sections 1 to 11 are not edited: where they differ, this section's text governs.

### 17.1 The corrections

1. **§2.2 P6, items 2 and 3 (timers, and the seat-generation fence) are not built.** The app sets, lists, cancels and reads no timer. Its key holds no timer method: `app.timer_set`, `app.timer_cancel` and `app.timer_get` are not added, and `timer.list` is not added to `read`. Timers set at a terminal keep the daemon's existing behaviour. Row 9 is `terminal` (146-A4).
2. **§2.2 P6 item 1, Resume.**
   - **Was:** `app.recovery_resume {task_ids?}`.
   - **Reads:** `app.recovery_resume {payload_blake3, task_ids?}`.
     - `payload_blake3` is the daemon's hash of the banner as drawn: the mission, and each held task's id, role and planned action, built from one snapshot of the recovery state.
     - The daemon checks the hash and the selected ids and reserves those tasks, under the recovery lock, with the seat fence held for the whole act. A banner that has changed is refused (`BANNER_CHANGED`) with nothing reserved.
     - `task_ids` must be every task drawn (`ALL_DRAWN`): no subset, and no "resume all" default when it is absent. Task ids have the daemon's form (`t_` and digits).
     - After the reservation, a `recovery.resumed {task_ids, by: app:<key name>}` event is recorded, and then the tasks are launched. Both steps run in one task that the caller going away cannot stop: no task is launched without its record, and none is left recorded and not launched. If the record fails, the reservation is released and the act is refused (`NOT_RECORDED`). If the outcome is in doubt (the record's commit task was lost, or the worker failed after recording), the answer is `IN_DOUBT`. That is logged, the tasks stay reserved and are not started, and the banner does not offer them again: there is no blind retry. Clearing such tasks after a check is a terminal act (chat `/resume`, or a daemon restart).
     - The act takes H2's nonce bound to the banner hash, with the 500 ms guard. A banner whose rows are cut, or whose text is shortened in the view, disarms Resume until it has been shown whole (AC-24).
3. **§2.2 P6 item 1, Leave paused:** `app.recovery_pause {mission_id}` is bound to the mission drawn (refused `MISSION_CHANGED` otherwise), needs no seat and no nonce, and is offered to a key with `control` whether or not it holds the seat.
4. **The banner's view (AC-18, H3):**
   - The slot reserves its height before the first read, and the list scrolls in a bounded area.
   - Rows are held steady while the pointer is over them and for 1 s after a click.
   - What is drawn and armed belongs to one read generation. A new bridge, a connection change (the bridge's `epoch`), or a mission, key or workspace change starts a new one. Nothing is armed until that generation's own read returns.
   - A method the daemon lacks is replaced by an "update the daemon" notice in the control's place, with the same geometry.
   - More than 64 tasks offer no Resume; the banner points to chat `/resume`.
5. **No timer text reaches an app key without `private`.** Events and observe views for the app's scope drop a timer's note and a timer-woken task's prompt.
6. **App snapshots carry no timers.** `session.snapshot` gives a caller other than the console no timer collection (146-A4: the app lists none). The console's reply is unchanged.
7. **§3's table:**
   - Row 9's app methods are struck.
   - Row 8's nonce column reads "yes" for `app.recovery_resume` and "no" for `app.recovery_pause`.
8. **§4, P6's row:** it closes AC-1, AC-2 and AC-10 for row 8 only. Its files no longer include where timers fire in `crates/delphi-engine/src/`.
9. **Criteria:**
   - AC-2's sentences on timers (a timer set from the app after another holder took the seat; a timer after a daemon restart) do not apply.
   - AC-10 reads: "the restart banner never acts on its own".
   - Its timer sentences are struck.

### 17.2 What it changes

- **Behaviour:** the app has no timers (the operator's decision). Resume and Leave paused are bound more tightly than §2.2 wrote.
- **Slices and hours:** P6 shrinks. No slice is added.
- **Gate paths:** none in this text. P6 itself still changes `app_grants.toml` and merges at a terminal.
- **Revisiting timers in the app** is a later amendment, with a decided rule for what a timer does when the seat changes hands, including the app's own reconnect.

### 17.3 Review

Six cross-family red-team reads of #1129, all on 2026-12-11. Each was the OpenAI family (`gpt-6.2-sol`), read-only, with no tools, on the operator's yes ("please do run red team passes").

| Read | What it read | Found | Outcome |
| :-- | :-- | :-- | :-- |
| `t_0001` | authority code | P0: the banner's rows and hash came from two reads of the recovery state | fixed |
| `t_0002` | views and records | P0: rows moved under the pointer (AC-18); a ledger edit that cited the wrong evidence | both fixed |
| `t_0003` | re-read of the authority code | no P0 | — |
| `t_0004` | re-read of the views | P0: an expanded list was cut back under the pointer on refresh | fixed |
| `t_0005` | the round-3 fixes | no P0; P1 checks | — |
| `t_0006` | the final round | no P0, no P1 | — |

- **t_0003's P1s** (record before launch; Pause's mission) were fixed, and §17.1 records them.
- **t_0005's P1 checks:** two needed a fix: a record with no launch on cancellation, and a connection epoch. The other two already held.
- **t_0006's P2s:** shortened row text disarms Resume (AC-24), and a panicking worker is handled. These go into the final commit.
- **Not verified:** each read worked from diff excerpts and did not check main, and nothing has run live (138b H6).



## 18. Amendment 138b-A7 (operator, 2026-12-12): P4b as built, and rows 40 and 53 brought into the app (P8, P9)

**Status: approved.** `approved_by: operator (2026-12-12)  # "1139 and 1140 are approved, merge them. 1137 has conflicts — get it ready and i'll merge it"`, recorded by the orchestrator session that holds the operator's turn (135 §20.3). Drafted on 2026-12-12 by the orchestrator session that holds the operator's turn. It records three of the operator's decisions, given that day in one turn ("1. go with b, 2. follow your recommendation, 3. in the app please, following the prototype layout, 4. merge 1136 and 1138 when ready"):
- **Item 1, "go with b":** a dropped file's path is taken from a local client running as the operator's own user (§18.1 item 1).
- **Item 3, "in the app please, following the prototype layout":** rows 40 and 53 of spec 146 §5.1 are brought into the app by two new slices (§18.2). Item 2 (row 12) is spec 146's and is recorded there (the 146 amendment of pull request #1140).

It also records how P4b (#1137) was built, on the advice of the cross-family red-team reads (asks `t_0007` to `t_0011`, 2026-12-12).

As in §12 to §17, sections 1 to 11 are not edited: where they differ, this section's text governs.

### 18.1 P4b as built (erratum)

1. **Who may hand the daemon a dropped file's path** (§2.1 rule 1, §3, AC-9).
   - **Was:** only the bridge, from a native drop.
   - **Reads:** the daemon takes `{drop_path, drop_blake3}` on `app.kb_save` only on its app socket.
     - That socket is a Unix socket, and it drops any peer whose uid is not the daemon's before a key is proven. No relay, remote or other-scope path reaches `app.kb_save`.
     - So a drop path comes from a local process of the operator's own user holding a paired key with `control` (the operator's choice "b", 2026-12-12).
     - **What this does and does not widen.**
       - Such a process gains no new reach into the operating system: it could already read the file, or import it with `delphi kb import`.
       - But it gains an app route to the knowledge base that no longer proves a native drop happened. That is accepted here, and recorded in §3 and AC-9.
       - Everything else still holds:
         - the bridge refuses a path from the window;
         - the daemon's file checks and the binding to the dropped bytes;
         - the reply, export and cite checks.
     - A source test pins the socket's shape: `app_save::tests::spec_138b_a_drop_path_is_taken_only_on_the_local_same_uid_app_socket`.
     - A key kind marking the app's own key (option "a") is not built. Building it later is a separate slice that changes the pairing record.
2. **What the window sends, and what the bridge binds.**
   - The window sends `app.kb_save` only `{drop_token}`, or a reply's `{from, task_id, content_blake3, mission, nonce}`. The bridge refuses any other field, a path included.
   - At the native drop, the bridge:
     - refuses a path that is not UTF-8, without lossy conversion;
     - requires the canonical path to equal the path;
     - opens the file through each folder with `openat` and `O_NOFOLLOW`, and the file with `O_NOFOLLOW | O_NONBLOCK`;
     - requires a regular file with one link, owned by the user, of at most 2 MB;
     - reads it and binds the token to its canonical path and the BLAKE3 hash of its bytes.
   - A token works once and lives 2 minutes. A drop holds at most 16 files, and the bridge holds at most 32 tokens; past that it refuses the drop rather than evicting an older one.
   - The daemon repeats every check, opens the same way, hashes the bytes it read, refuses unless they match `drop_blake3`, and imports exactly those bytes, never reopening by name. The `app.request` record says `{from: "drop"}` and never the path.
3. **Not a boundary here: Tauri shows the window a dropped path.** Tauri's own window manager (2.12.5) emits `tauri://drag-drop` with full paths on every native drop, and `core:event:default` lets a script listen.
   - The app's window code does not listen; a static test, `app/test/call-sites.test.ts`, enforces that.
   - No command takes a path from the window, so §3's boundary holds. The window *can learn* where a dropped file lives; it cannot have it read.
   - Closing this needs `dragDropEnabled: false`, which also stops the native event, or a capability change. Both are out of scope.
4. **Stricter than §2.2 P4b:**
   1. A reply whose label is private, or that has no label, is refused whatever grants the key holds (the saved entry would be readable under `read`).
   2. A reply that quotes more of a held source than may be kept is refused, as a pin is.
   3. A reply that quotes any of the operator's own words in the mission's log is refused, not only a task's prompt. A quote is a shared run of 40 characters, with whitespace collapsed. The words checked are:
      - every `task.created` prompt;
      - timer notes;
      - approval reasons;
      - decision notes and conditions;
      - setting quotes and reasons;
      - mission notes;
      - `operator.shell` commands.

      B7 is answered no: the app's `kb.search` and `kb.get` do not skip private entries.
   4. The same text saved again keeps the most tainted `source_taint` of every selection of it. A page first imported at a terminal counts as `external_untrusted`.
      - The page is rewritten, with its prior copy archived first, to name this selection.
      - The earlier taint's author is kept apart as `taint_source_author` and `taint_source_selected_by`.
      - The trust fields never change.
5. **The save's nonce** is H2's, bound to a `save:<mission>:<task>` item, so a pin's nonce (`reply:`) cannot be spent as a save's.
6. **The stored label** is `delphi kb import`'s existing wording, `summary · operator-imported · external_unvalidated`. B1 is answered as follows: a save keeps `kb import`'s trust fields (`external_untrusted`, `validation: none`, `inclusion: ratified`). In place of `operator-import` it names the role, or "a file dropped on the app", and adds `source_taint` and `selected_by: app:<key name>`.
7. **The cite is a chip** beside the composer, as §2.2 P4b says. At most 8 go with a turn, and the button says when the limit refuses one. Spec 151's `insertAtCursor` is not used.
8. **Files.** The code is in the following files, not those §4's row lists:
   - `crates/delphi-engine/src/app_save.rs` (new);
   - `app/src-tauri/src/drop.rs` (new);
   - `app/src/drop.ts` and `app/src/cites.ts` (new);
   - the save, drop and cite views in `app/src/screens/Pin.tsx`, shown on Knowledge.

   `app.kb_save` is in `control`, with no seat.

### 18.2 Rows 40 and 53 in the app: slices P8 and P9

The operator decided on 2026-12-12 that the app should do these rows, "following the prototype layout". The layout is spec 151's prototype (`specs/assets/151-app-control-evolution/app-evolution-prototype.html`), as amended by 151-A1 to 151-A3. Each new method follows §2.1. A row that a method serves is drawn inert, and holds its place while it loads (AC-18).

**P8: Settings shows each role's settings (row 40, `/settings`).**
1. **The read:** a new method, `app.settings_get {}`, under `read`, with no seat. It is the twin of `settings.get` (chat `/settings` show). It returns the same fields:
   - each role's shipped tier and its override;
   - the pace, and the token budget (tokens, never money);
   - the proposals waiting for a yes.

   For proposals, it returns their **count only**, to every key: no title, text or quote. Under §2.1 rule 3, a body that can quote the operator's words belongs under `private` through its own read method. That is C1's `app.setting_proposals`, which is not built, since proposals are answered at a terminal (146-A3). A test puts a marker in a proposal's text, quote and title, and finds none of them in the reply, for `read` alone and for `read` with `review`.
   The method is a read: it starts nothing and writes nothing (§2.1 rule 5).
2. **The view:** Settings fills the rows that 151-A3 §11.3 item 2 leaves reading "set at a terminal", in the tabs §2.5 of spec 151 gives them:
   - role tiers, overrides, pace and budget under `Routing & Quotas`;
   - reduce motion under `Workspace & Theme`, as the bridge's `reduce_motion` flag, read-only.

   **Settings still changes nothing.** Each row names the terminal command that changes it (`/settings`, `/pace`, `/budget`; `◆` through `/ratify`). Rows 10, 41 and 43 stay at a terminal (146-A3). A proposal is answered at a terminal.
3. **Money:** P8's new fields are tokens, never dollars. The existing budget display (`team.ts`, from `session.snapshot`) is left as it is, pending spec 151's OD-7.

**P9: research, a new question and a cancel (row 53, `/research`).**
1. **Ask:** the Research front page (spec 151 §2.3 item 1) offers `Research this` beside its search.
   - It sends `app.research_ask {topic}`, without `follows`. The daemon already accepts that, and it is typed text in an app form (§2.1 rule 1).
   - It is under `request`: no new grant, and the same checks as `/research <topic>`.
   - **A new question starts work, so it follows §2.1 rule 4:** it is on `seat::SEAT_ONLY` and `seat::FENCED`, refused without the seat, and its generation is checked at commit under the seat's lock (AC-2).
     - **On main today, neither `app.research_ask` nor `app.research_continue` is on either list** (`delphi-core/src/seat.rs`), though both start a research run. This gap predates this spec, from spec 120.
     - P9 adds both methods, in every form (a new question, an expansion with `follows`, and a continue), to `SEAT_ONLY` and `FENCED`.
     - Tests: each of the three refused without the seat, and each refused when the seat is taken over before the commit.
   - The content checks on an expansion of existing content stay as they are. A typed question does not pass them.
2. **Cancel:** a new method, `app.research_cancel {run_id}`, under `request`, with no seat and no nonce. It is the twin of `research.cancel` (chat `/research cancel`).
   - It stops only the run named, checked against its form and against the key's mission at the point of stopping. There is no "current run" fallback. It is refused when the run is not running, or belongs to another mission.
   - Like chat `/research cancel`, a key may stop any running research of its mission, including a run started by another key or at a terminal. A stop never confirms, as 138a's stops don't.
   - **The running list:** a new read, `app.research_running {}`, under `read`. It returns each run's id, age and state, and a daemon-built fixed label. It does not return the topic, which is the operator's typed text (§2.1 rule 3).
   - The front page draws that list with each row's `Cancel`. Rows hold steady under the pointer (AC-18).
3. **Old daemons:** the daemon advertises the new form of a question (a feature `research_ask.topic` in the method list it already sends). Where it lacks the feature, or either new method, the control is replaced by an "update the daemon" notice of the same size (H3). A method name alone is not proof that the new form is supported.

**What existing keys gain (§3's table gains these rows):**

| Method | Grant | Seat | Nonce | What a key that already holds the grant gains |
| :-- | :-- | :-- | :-- | :-- |
| `app.settings_get` | `read` | no | no | the values `/settings` shows, and a count of waiting proposals; no proposal text |
| `app.research_running` | `read` | no | no | the ids, ages and states of its mission's running research; no topic |
| `app.research_cancel` | `request` | no | no | stopping any running research of its mission, by its exact id |
| `app.research_ask`, `app.research_continue` | `request` (unchanged) | **now yes** (fenced) | no | nothing: they lose the unfenced start |

- **Tests** pin:
  - each method refused without its grant, and refused after the grant is revoked;
  - a cancel of an exact run;
  - refusal of a run of another mission, and of a run already finished;
  - the absence of topics from `app.research_running` and from the `app.request` record.
- **The P4b edit to §3 and AC-9** changes only the clause about where a drop path may come from. The rest still holds:
  - the bridge refuses a path from the window;
  - only `.md` files are taken;
  - the daemon's file checks;
  - the binding to the dropped bytes;
  - the reply, export and cite checks.

**For both slices:**
- **Owner:** each changes `app_grants.toml` and merges at a terminal, with a red-team read first.
- **Ordering:** each screen is owned by spec 151's session. A slice is built after 151's work on that screen has merged (S7-fix and S9 touch Settings), and that session is told before the build starts.
- **Rows:**
  - Row 40 closes by P8, with a test that draws each role's settings from `app.settings_get`.
  - Row 53 closes by P9, with tests of a new question, a cancel and the existing expansion (`app.research_ask` with `follows`, and `app.research_continue`).
  - Spec 146 records both rows as owned by 138b (the 146 amendment of pull request #1140).

### 18.3 What it changes

- **Behaviour:**
  - P4b's boundary is stated as built (§18.1 item 1).
  - The app gains a read of settings, a list of running research and a research cancel.
  - The existing research methods become seat-fenced.
- **Slices and hours:** P8 is about 4-6 h, and P9 about 4-6 h. Each is one reviewed slice.
- **Gate paths:** none in this text. P4b, P8 and P9 each change `app_grants.toml` and merge at a terminal.
- **Criteria:** for P4b, AC-9 reads "a drop path is taken only from a local client of the operator's own user, bound to the dropped bytes; the window never names a path". §3's row for `app.kb_save` says the same. P8 and P9 each close AC-1 for their row.

### 18.4 Review

A cross-family red-team read of the draft (ask `t_0012`, 2026-12-12; OpenAI family, `gpt-6.2-sol`, read-only with no tools) found two P0s, which this text now answers:
- P8 would have shown proposal quotes to a key holding `review`. It now returns their count only.
- P9's new question did not state the seat rule. It now does, with tests.

Its P1s are answered in:
- §18.1 item 1 (what option b widens);
- P9's cancel and running list;
- the feature check for old daemons;
- the scope of "no dollars";
- row 53's evidence.

A re-read (ask `t_0013`) found **no P0**. Its P1s are answered here:
- **The expansion path:** checked on main, where neither research method is fenced. P9 fences every form.
- **What existing keys gain:** the table above, with its tests.

Its P2s on clause-specific edits and on row 12's test are answered in the same table and in the 146 amendment of pull request #1140.

## 19. Amendment 138b-A8 (2026-12-13): the screen pass from the operator's app review, and ratification in the app

**Status: approved** by the operator on 2026-12-13 (PR #1192), in their words: "i approve 138b-A8, merge 1192". They answered a question that asked for approval of this section as summarized with the recommendations of OD-A8-1 to OD-A8-3 accepted (§19.15). The cross-family read of this text (t_0005, `request_review`) had not returned when they approved; the approval stands on the operator's words, and the read is folded in as an erratum if it reports. R1 to R4 still wait for the charter amendment to GOVERNANCE §5.7 (§19.9). Written by the architect in the host session that holds the operator's turn, from a live, screen-by-screen review of the app with the operator on 2026-12-13. Under `specs/153` it needs a cross-family `red-team` read before approval; reads of the design (t_0001 to t_0003) are folded in (§19.13), and a read of this text is recorded there. The operator's words that this section rests on, verbatim (role IDs in brackets where the operator used a theme name, REV-ARCH-05):

1. On ratification: "ratification should happen in the app too once trust is established"; "last change for this round is getting ratification working in the settings"; Settings is edit and ratify in place, holding back only grants and pairing ("nothing else").
2. On Decisions: "make the decision clear, concise [...] what's true if we move forward and what's true if we don't. the controls [...] right there in the app and outcome should be clear".
3. On Work Output and History: "most of the 'work output' is actually history [...] work output should be for the documents created as part of the goal [...] that frees all the history elements to flow into history [...] timeline and see evolution of the project, not just a weird sampling of operator prompts".
4. On Councils: "make sure we can feedback/answer/choose in app or in a host session as we do today".
5. On the screens: the interactive prototype is the reference.

**Amends:** §2.1 item 4 (the seat rule: no app method takes the seat, `specs/138a` §13.2 item 3), §3 (a new grant, `ratify`; new reads), §2.2 rows 10, 41 and 43 (settings that widen, now in the app under `ratify`), `specs/138a` §13.7 AC-12's refusal of `ratify.apply`, `settings.set` and `mission.rewind` (now reachable only as the `app.ratify_*` methods below, under `ratify`), 138b-A7 §18.2 P8's "Settings still changes nothing", and spec 151-A1's binding to the first prototype for the screens this section changes (§19.2).
**Depends on:** a charter amendment to GOVERNANCE §5.7 and `specs/006` §3.1 naming the app as a place where the operator ratifies (a gate path, drafted separately and merged by the operator at a terminal). Slices R1 to R4 do not start until it is merged. The screen slices (V1 to V7) do not depend on it.
**Not here:** the Library (the Research screen, renamed; `specs/097`'s own amendment), host artifact capture (an amendment of `specs/070` and `specs/142`), relays of host sessions by the `messenger` role in Chat (the Xenia local-tier spec), the composer, engagement and cache (`specs/138a` §13 and §14).

### 19.1 Why

The operator reviewed seventeen screens. The Chat, Decisions, Councils, Work Output, History, Agents & Skills and Settings screens show ids, metadata and boilerplate where a decision should be; Work Output is mostly history; History is a sample of prompts, not a timeline; Settings names terminal commands for every change. The operator wants the app to be where they decide and understand, with only pairing, grants and gate-path merges left to a terminal.

### 19.2 The screen reference

For every screen this section changes, the reference is `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html` (pull request #1188, 2026-12-13). Spec 151-A1's binding to the first prototype stays for every screen this section does not change. Where v2 and this text differ, this text governs. v2's fixture data (names, counts, themed names) is illustration, not requirement.

### 19.3 Every screen (slice V7)

1. **The sidebar:** Chat, Decisions, Councils; Library, Work Output; History, Agents & Skills; then Settings. Missions and Handoffs leave the sidebar (they are in History, §19.7). "Research" is renamed "Library"; its pages are `specs/097`'s.
2. **The title bar:** the six branding dots and the workspace name stay. The workspace switcher is as wide as the name; its menu lists each workspace with a status dot and ⌘1 to ⌘9. The connection shows a dot and "Connected"; a click opens a popover with the pairing id, the daemon's version, the workspace and "Updating…" while a refresh runs. No text is cut off at a window 1,024 px wide.
3. **Filters** are segmented controls.
4. **Plain words.** No raw error codes (`kb_empty` reads "The knowledge base had nothing on this yet"); ids, hashes and timestamps sit behind a "Details" toggle on the item, never in its first lines.

### 19.4 Chat (slice V7)

1. A reply is rendered once (never its raw Markdown beside it), clamped with "Show more". Pin to notebook, Save and Copy move to a ⋯ menu on the reply (the existing `app.notes_pin` and `app.kb_save`).
2. A short thread anchors to the bottom. "Stop all" is a plain button.
3. The segmented control: Replies only (the default), All activity, Tool calls, Recorded changes, and All relays (empty until the Xenia local-tier spec).
4. Only a daemon-minted card carries buttons. Text from any agent, relay or host is drawn inert (§2.1 item 9) and never becomes a control.

### 19.5 Decisions (slices V1, V2)

1. **A keyboard inbox:** a list on the left, the open item on the right; ↑ and ↓ move; one key per answer; after an answer the next item opens; an empty inbox reads "Nothing needs you".
2. **Each item shows, in order:** a one-line summary, labelled as the proposing role's; then two lines, **"If you accept: …"** and **"If you don't: …"**; then the controls; then, after the answer, what happened. Ids, metadata and "where it is answered" text are behind Details.
   - For a kind whose effects are fixed in code (a digest entry, a lesson, a setting proposal, a held research entry), the daemon writes both lines from the kind and the item (V1 adds them to `app.decision_get` and `app.owed_list` as `if_accept` and `if_decline`, computed, never agent text).
   - For a raised decision, the proposer supplies `summary`, `if_accept` and `if_decline` when it raises it (new optional fields of the existing raise, each at most 200 characters); they are drawn inert, labelled "<role> says", and covered by the item's hash (§2.1 item 6). A raised decision without them shows its title and options as today.
3. **Answers:** digest entries offer Accept, Edit, Drop and Defer (the existing `app.digest_answer` and `app.digest_review`); lessons offer Keep, Drop and Mark in one click (the existing `app.lesson_*` and `app.retro_*`, under `review`, slice C2); a grouped item ("staged learn notes") expands into one row each with "Keep all", which sends one bound answer per row.
4. **Defer is a snooze:** Later today, Tomorrow, Until I'm back. A new method, `app.decision_snooze {id, hash, until}` under `answer`, records the snooze in the daemon, so host sessions and the app agree; "Until I'm back" ends at the operator's next turn in any client. A snooze hides the item and changes nothing else: it never answers, expires or delays any work; a Red card is never snoozable. The timer that brings the item back is a presentation timer (`specs/138a` §13.4 item 5).
5. **Items from host sessions** carry a tag naming the session (`claude-code · <thread name>`), from the record's existing host field.
6. **Notifications:** only Red cards and decisions that block a running task raise a system notification; its text is the kind and the role, never the item's text.
7. **Answered items** leave the inbox and are found in History (§19.7).
8. **A terminal command** appears only for pairing, grants or a gate-path merge, as one copyable line.

### 19.6 Councils (slice V3)

1. **The front page** lists every Council across missions: its question, its state (running, awaiting your choice, ruled) and its ruling in one line.
2. **"New Council"** opens one sheet, also reachable from Chat with the thread attached as a removable excerpt (at most `specs/131`'s context limit, cut from the oldest end with a mark): a question box, the seats as badges (`architect`, `red-team`, `strategist` by default; add or remove), Council or Panel, the tier in plain words (Usual, Quicker, Deeper), the daemon's token estimate, and Start, disabled until there is a question. Start is the one confirmation; it calls the existing `app.council_start`.
3. **A running Council** shows each seat's badge with working dots and a one-line progress note built in code from its step events (as `specs/138a` §13.4 item 3), and the rounds.
4. **The ruling card:** the recommendation; each seat's stance in one line; the minority report verbatim (drawn inert); "If you choose <option>: …" for each option, from the record; the choose buttons; "Read the deliberation" folded. A choice made in a host session first shows "Chosen in <session> at <time>" and no buttons; the first choice wins, by the record's existing one-answer check.

### 19.7 History (slices V5, R3)

1. **One vertical timeline**, zoomed by Day, Week or Month, grouped into chapters (a mission, an epic or a spec build).
2. **Milestones are its backbone:** spec approvals, merges, releases, Council rulings, decisions answered, lessons accepted, research completed, deliverables made. A new read, `app.history_timeline {zoom, before?, limit}` under `read`, returns milestones with their kind, time, chapter and a title drawn from the record (no bodies, no operator text).
3. **Session summaries** are three lines, Asked, Did, Left open; **operator prompts** fold inside the moment they started. Both can quote the operator, so they come from `history.view` under `private` (§3), and a key without `private` sees the milestone only.
4. **Missions** are chapters; **handoffs** are moments with Resume (the existing `app.handoff_resume`).
5. **"Rewind to here"** on a moment of a mission, under `ratify` (§19.9 item 5).
6. One quiet header mark ("All 7 records verified", from the existing integrity check); local relative times; ids behind Details. A plain chat turn never carries a merge or done tag.

### 19.8 Work Output (slice V4) and Agents & Skills (slice V6)

**Work Output** holds deliverables only: documents, reports, one-pagers, decks, HTML and other artifacts, designs, images, and specs.
1. A new read, `app.outputs_list {group?, before?}` under `read`, lists files the workspace's tasks wrote that `delphi_core::artifact::classify` places in `Artifact`, plus `specs/` files grouped by area. Research records, Council records, status files and Markdown notes are not listed (they are in the Library or History).
2. **A card** shows a preview and the document's own title. Images and PDFs preview as images; an HTML artifact previews in a sandboxed frame with scripts, forms, navigation and network off (a CSP of `default-src 'none'; img-src data:; style-src 'unsafe-inline'`); a deck shows its first slide when the format allows, else its title.
3. **"Made for"** links the card to the moment in History whose operator prompt started the task that wrote it (from the daemon's prompt log, `specs/070`); the prompt's text is shown only under `private`.
4. **Specs are grouped by area** (App, Daemon, Plugin & hosts, Knowledge, Governance, Other), with approved and draft pills and an "All specs" view. The area is a fixed map in code from a spec's number range and title words, listed in V4's pull request.
5. Items made in host sessions carry the session tag (they appear once host capture exists).

**Agents & Skills:**
1. The roster is grouped Working now and Available. A role's status is a line built in code from its current task's step events, never the operator's prompt; "No seat in this mission" and "not served yet" are removed.
2. **An agent's page** leads with who the role is (its manifest's persona core), what it is doing and what it has learned (its accepted lessons, readable); tier, turn budget, write scopes and tools are behind Details.
3. **Skills** are clickable; a skill page shows what it does, which roles use it and when it was last used (from the manifest and the existing skill-use events).
4. **The scout's fetch failures** are shown as one health line per host ("9 of 15 runs found nothing at <host> this month"), aggregated from its failure notes, not as a list of lessons.

### 19.9 Settings and ratification in the app (slices R1 to R4)

1. **A new grant, `ratify`.** It is given **only** by `delphi app grant <name> ratify` at a terminal: never at pairing (terminal or code), never by upgrade, never by default. `delphi doctor` warns when a host carrier on the machine cannot deny an agent `<home>/app/**`, where the key lives. Its methods:
   - `app.ratify_preview {kind, target, proposed}`: `kind` is `setting` (a `config.toml` key), `file` (an in-place edit of a governed file: GOVERNANCE.md, REVIEW.md, SPEC.md, the heuristics, an agent, skill or theme manifest) or `rewind` (a mission to an event). The daemon computes the change and returns the full diff, the lines "What changes if you apply this", whether it is **Red** (item 3), a `preview_id`, and a hash binding the home, the workspace, the method, the kind, the target, the base (the `ratified.lock` hash for settings and files, the mission's last event for a rewind), the post-state, and the `preview_id`. A preview expires after ten minutes. It writes nothing.
   - `app.ratify_apply {preview_id, hash}`: the daemon recomputes the base; if anything moved, it is refused `ratify_stale` and the app shows the new preview. Otherwise it applies the change through the console's own engine path (`/ratify`, `settings.set`, `mission.rewind`), with `by: "app:<key name>"`, through §2.1 item 6's dispatch and H2's nonce.
2. **Settings, edit in place.** Every row of Settings is editable where a `setting` or `file` preview exists; the operator changes a value, sees the daemon's diff and "What changes if you apply this", and clicks Apply. C1's narrowing moves under `settings` stay as they are; a move that widens goes through `ratify`.
3. **Red changes.** The Red class is a closed list in code (`RED_TARGETS`): charter-class files (GOVERNANCE.md, REVIEW.md, SPEC.md, the heuristics) and every key or file that widens what agents can reach: the daemon's environment and PATH, `[harness.*]` `command`, path, `env_allow` and native sandbox keys, endpoints and any `base_url`, hooks, relay allowlists, `[seats]` caps, permissions, and the write scopes and tools of an agent or skill manifest. A Red preview shows the **full, unshortened** diff, a Red banner "Widens what agents can reach", and Apply with a 500 ms guard after the diff is drawn and no default focus. It is **the same single click**: there is no second dialog, no daemon dialog, and no extra confirmation of any kind (GOVERNANCE §5.13; `specs/138a` §1.1).
4. **What stays at a terminal:** pairing, grants and gate-path merges. **Secrets** never pass through the app: a key whose value the redactor classes as a secret is shown masked and has no Apply; it is set at a terminal. `specs/` files are not editable in the app (they follow the spec flow).
5. **"Rewind to here"** in History is a `rewind` preview: the diff is the list of events and tasks that would be undone; Apply calls `mission.rewind`.
6. **Agents' staged proposals stay apart.** A proposal an agent staged for ratification is answered under `review` (`app.pending_ratify`, slice C3), never through `app.ratify_apply`; an in-place edit is never turned into a proposal, nor a proposal into an in-place edit.
7. **In Delphi's own repository** (the workspace's repository holds `merge-gates.toml`), a `file` change to a path that file lists, or to a charter-class file, is never written in place. Apply writes it to a new local branch `ratify/<preview_id>` in a fresh worktree, commits it with the operator's key name as the reason, and the card reads "Apply opens a draft pull request": see OD-A8-1 for who pushes it. The operator merges it as any gate-path change, at a terminal.

### 19.10 Authority

1. **New authority, said plainly:** the `ratify` grant lets a key holder change settings, governed files and missions that until now only a terminal could. It is given only at a terminal, by name.
2. **What it is, under 137 §2:** for a process with the operator's reach, the grant, the preview, the hash and the Red styling are **confirmations, not boundaries**: such a process can read the key, echo the hash and apply. The diff, the Red banner and the 500 ms guard are hardening against a mistaken click, never a defence (GOVERNANCE §5.13). The **broker boundary** stays: no Delphi tool, bridge method or token gives an agent with only Delphi's tools any `app.ratify_*` method (AC-1's test, extended).
3. **The other new methods** (`app.history_timeline`, `app.outputs_list` under `read`; `app.decision_snooze` under `answer`) read or record a presentation state: none starts work, writes a rule, or changes trust, taint or tier.
4. **No method of this section takes the seat** (`specs/138a` §13.2 item 3). Order and staleness are kept by the daemon's hash of what was shown (§2.1 item 6) and, for ratification, by the base check at apply.
5. **New process-start sites:** none in the app. In the daemon, the core-repository path (§19.9 item 7) uses the engine's existing git worktree code; whether pushing is a new site is OD-A8-1.

### 19.11 Acceptance criteria

25. **AC-25 (the grant):** `ratify` is given only by `delphi app grant <name> ratify`; terminal pairing, code pairing and an upgrade give it to no key; a key without it is refused every `app.ratify_*` method; `delphi doctor` warns on a carrier that cannot deny `<home>/app/**` (fixture).
26. **AC-26 (preview and apply):** a preview writes nothing (a byte check of the workspace and home); apply with a hash from a different home, workspace, method, kind, target, base or post-state is refused; a change to `ratified.lock` or the mission between preview and apply is refused `ratify_stale`; an expired preview is refused; a successful apply is the same engine event as the console's, with `by: app:<key name>`.
27. **AC-27 (Red):** every target in `RED_TARGETS` previews as Red; each fixture of the list (a `base_url`, a harness `command`, an `env_allow` entry, a hook, a relay allowlist entry, GOVERNANCE.md, a manifest write scope) is Red; the view shows the whole projected diff (§20.2 item 5: every changed key, none collapsed), no default focus, and Apply refuses within 500 ms of the diff's draw; no Red apply raises any dialog (a test that counts dialogs and windows).
28. **AC-28 (held back):** a secret-classed key has no Apply and its value never reaches the app (a byte check of the bridge's traffic); a `specs/` path previews as refused; pairing and grant methods do not exist on the app socket; `app.pending_ratify` and `app.ratify_apply` refuse each other's targets.
29. **AC-29 (the core repository):** in a fixture repository holding `merge-gates.toml`, a `file` apply to a listed path or a charter-class file leaves the working tree byte-identical and creates the branch `ratify/<preview_id>` with exactly the previewed diff.
30. **AC-30 (Decisions):** for each fixed-effect kind, `if_accept` and `if_decline` come from code and match fixtures; a raised decision's supplied lines are drawn inert, labelled, at most 200 characters, and covered by the hash (a changed line refuses the answer); a snooze hides an item and changes no other state; a Red card cannot be snoozed; a notification carries the kind and role only.
31. **AC-31 (History):** `app.history_timeline` returns no operator text and no bodies (a byte check against fixture prompts); a key without `private` sees milestones and no Asked/Did/Left open; a rewind is reachable only under `ratify`.
32. **AC-32 (Work Output):** `app.outputs_list` lists exactly the fixture's `Artifact`-class files and specs, and no research, Council or status record; the HTML preview frame runs no script, loads no network resource and cannot navigate (fixtures with each); each spec fixture lands in its area.
33. **AC-33 (screens):** each changed screen matches v2's layout in a side-by-side capture recorded in its slice's pull request; no text is cut off at 1,024 px; under reduce motion nothing animates (138a AC-9); every new string not typed by the operator passes the inert fixtures (§2.1 item 9).

### 19.12 Slices and effort

Ordered by impact for the operator.

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A8-S0 | (this section) | this file, `compiled/`, tracker | (docs) | — | none | the operator's approval |
| V1 | AC-30 (daemon) | `service.rs` (`if_accept`/`if_decline` by kind, the raise's optional fields, `app.decision_snooze`, notifications' source events), `app_keys.rs`, `app_grants.toml`, tests | 260-340 | 7-9 | A8-S0 | gate file |
| V2 | AC-30 (app), AC-33 (Decisions) | `app/src/screens/Decisions.tsx` (keyboard inbox), `card.ts`, the notification bridge, `app/test/` | 300-380 | 9-13 | V1 | none |
| R1 | AC-25, AC-26, AC-27 (daemon), AC-28 | `app_keys.rs` (`ratify`), `service.rs` (`app.ratify_preview`, `app.ratify_apply`, `RED_TARGETS`), `app_grants.toml`, `main.rs` (`app grant … ratify`), `doctor.rs`, tests | 380-460 | 10-13 | A8-S0 | the charter amendment; gate file; red-team read |
| R2 | AC-27 (app), AC-33 (Settings) | `app/src/screens/Settings.tsx` (edit in place, the diff, Red), `app/test/` | 260-340 | 7-9 | R1 | none |
| V5 | AC-31 (timeline), AC-33 (History) | `service.rs` (`app.history_timeline`), `app_grants.toml`, `app/src/screens/History.tsx` (timeline, chapters, zoom), sidebar, `app/test/` | 380-460 | 12-16 | A8-S0 | gate file |
| R3 | AC-31 (rewind) | `service.rs` (the `rewind` kind), `History.tsx` ("Rewind to here"), tests | 140-200 | 3-5 | R1, V5 | red-team read |
| V4 | AC-32, AC-33 (Work Output) | `service.rs` (`app.outputs_list`, the area map), `app_grants.toml`, `app/src/screens/Output.tsx`, the preview frame, `app/test/` | 340-420 | 10-14 | A8-S0 | gate file |
| V3 | AC-33 (Councils) | `app/src/screens/Council.tsx` (front page, sheet, live seats, ruling card), `Work.tsx` (open from Chat), the estimate read if B-A8-2 finds none, `app/test/` | 380-460 | 13-18 | A8-S0 | none |
| V6 | AC-33 (Agents & Skills) | `Team.tsx`, a skill page, the scout health aggregate, `app/test/` | 260-340 | 8-12 | A8-S0 | none |
| V7 | AC-33 (Chat, title bar, sidebar) | `Work.tsx`, `Activity.tsx`, the title bar, the switcher, the popover, `app/test/` | 220-300 | 6-8 | A8-S0 | none |
| R4 | AC-29 | `service.rs` (the core-repository path), tests | 160-220 | 4-6 | R1 | OD-A8-1; red-team read |
| | **Total** | | | **89-123, plus about 1 h for each of 4 red-team reads (R1, R3, R4, and V1's raise fields)** | | |

Build-time checks:
- **B-A8-1 (V1):** whether the raise path already accepts extra fields; if not, V1 adds them with a schema change and regenerates `schemas/`.
- **B-A8-2 (V3):** whether the daemon already returns a Council token estimate before Start; if not, V3 adds a read `app.council_estimate` under `read`.
- **B-A8-3 (R3):** whether `mission.rewind` already reports what it undoes before acting; if not, R3 adds a dry run to the engine path.

Gate paths: V1, R1, V5 and V4 change `app_grants.toml` and merge at a terminal (§3). No slice touches the charter; the charter amendment is its own pull request.

### 19.13 Review

The cross-family read of this text, t_0005 (`request_review`, `red-team` seat), had not returned when the operator approved; `ask_family` in diff mode failed at once (os error 35). Its findings, if it reports, are folded in as an erratum. The design's reads, all by `ask_family`, `red-team` seat, gemini-4-carbon-medium, 2026-12-13, verdict **changes**, are folded in: from t_0002, no daemon dialog and the same click for Red changes (P0-1); the grant never given at pairing and the doctor warning (P0-3); stating plainly that no in-app step is a boundary against a process with the operator's reach (P0-2); uniform Red treatment of hooks, harness keys, relay allowlists and manifests (P0-2); proposals kept apart from in-place edits, no raw secrets, `command` and `base_url` as Red (P1); gate-path files never edited in place in Delphi's own repository (P1); the hash's fields (P1); named `app.*` methods through §2.1 item 6's dispatch, placed in 138b (P2). From t_0003: only daemon-minted cards act in Chat (P0-3).

### 19.14 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| Ratify only at a terminal | Settings shows terminal commands, as today | the operator's decision of 2026-12-13: ratification in the app once trust is established |
| A second confirmation for Red changes | a dialog or a typed word before a Red apply | GOVERNANCE §5.13 forbids presenting a local confirmation as a defence; the operator chose the same click with a Red, unshortened diff |
| Fold `ratify` into `settings` | one grant for every settings change | a key paired for narrowing moves would silently gain widening ones; `ratify` is given only by name at a terminal |

Simpler alternative considered: ratification only at a terminal; rejected above.

### 19.15 Decisions for the operator

- **OD-A8-1: who pushes a core-repository ratification.** (a) The daemon pushes the branch and opens a draft pull request with `gh`, counted as a new process-start site in the daemon; (b) the app shows one copyable command that pushes it and opens the pull request. Recommendation: (b) for now: it adds no process-start site, and a gate-path change ends at a terminal anyway; revisit with (a) if the extra step proves a burden.
- **OD-A8-2: the scout's failure notes.** Recommendation: show them aggregated as health (V6) and stop recording a fetch failure as a lesson in the learning pipeline, in a separate amendment of `specs/006`.
- **OD-A8-3: "Until I'm back".** Recommendation: it ends at the operator's next turn in any client (the app, a console or a host session).

### 19.16 Erratum 138b-A8-E1 (2026-12-13): §19.9 matches GOVERNANCE §5.7 v0.10

**Status: approved** by the operator on 2026-12-13 (PR #1200): "1200 is approved and merge 138b arratum PRs as ready". Written by the architect after the cross-family read of the charter amendment (t_0009, Gemini, verdict *changes*) changed GOVERNANCE §5.7's text, which the operator approved on 2026-12-13 ("keep the three as decided, approve 1195"). This erratum makes §19.9 say what that text says; it adds no authority.

1. **§19.9 item 3, `RED_TARGETS`** also holds the relay's step-up setting (`[relay] step_up`) and every file of a skill (its scripts included), and any governed file the list does not name is treated as Red.
2. **§19.9 item 1:** a `ratify` method that arrives from a connection not on this machine as the operator's own OS user is refused (GOVERNANCE §5.4, §5.7); an app ratification, a grant and its removal are each written to the daemon's audit log; a preview is used once; a `/retro` batch is applied whole or not at all; operator `deny` hooks (GOVERNANCE §5.11) run before `app.ratify_apply` as before `/ratify`.
3. **§19.9 item 7:** `ratified.lock` advances only to what has merged on the base branch or shipped in a signed release, never to the `ratify/<preview_id>` branch.
4. **Criteria (added to slice R1):** AC-R1-E1 a `[relay] step_up` change and a skill script change preview as Red; an unlisted governed file previews as Red; a second `app.ratify_apply` with the same `preview_id` is refused; a batch with one stale member applies nothing; a `deny` hook refuses an app ratification; each act appears in the audit log.

Options considered: none; the charter's text decides. Simpler alternative considered: none.

### 19.17 Erratum 138b-A8-E2 (2026-12-14): V1, V2 and R1 as built

**Status: approved** by the operator on 2026-12-14 (PR #1215), in their words: "1214 and 1215 are approved as erratta specs" and "138a erratum and 138b erratum approved", recorded by the architect in the host session that holds the operator's turn (135 §20.3). The cross-family read of this revised text (t_0019) had not returned when they approved; the approval stands on the operator's words, and the read is folded in as an erratum if it reports. Written by the architect on 2026-12-14 from what the builds of V1 (#1211), V2 (#1213) and R1 (#1212) found, R1's after a cross-family `red-team` read of its diff (t_0012, Gemini, verdict *changes*, all seven findings fixed in #1212). An erratum corrects wording and records decisions; it does not lower an acceptance criterion. Where the code falls short of a criterion or of §19's text, the item below is an **open deviation**: the criterion or text stands, unmet, and a fix is owed (listed at the end). Items 16 to 20 record protections R1 added; they narrow what the app may do. Nothing here grants an act or a reader §19 does not.

**Corrections and decisions:**

1. **§19.12, slices that change a grant.** A slice that adds a method to a grant changes `crates/delphi/tests/app_grants.toml`, which `merge-gates.toml` lists, and the test `crates/delphi/tests/app_grants.rs` holds that file equal to the grants in code, so the two cannot go in separate pull requests. Such a slice (V1 and R1 so far) carries the file with its code and is merged at the operator's terminal; this settles §19.12 against the rule that gate paths are not mixed with code.
2. **§19.5 item 2, `summary`.** The raise already requires `summary` (at most 400 characters); it is not new. Only `if_accept` and `if_decline` are new, optional, at most 200 characters each, stored and covered by the item's hash only when given, so an older decision keeps its hash.
3. **§19.5 item 4, snooze lengths.** "Later today" is 4 hours and "Tomorrow" is 24 hours, from the moment of the snooze. "Until I'm back" ends at the operator's next typed turn in the app, a console or a host session.
4. **§19.5 item 6, "blocks a running task".** No kind of item the daemon serves today blocks a running task, so today only Red items notify. When a blocking kind is added, it notifies.
5. **§19.12, V1's files** include the app bridge's method table (`app/src-tauri/src/client.rs`): the bridge's test holds its answer list equal to the daemon's.
6. **§19.5 item 1, keys.** 1 to 9 answer with the item's choices; z opens the snooze menu, then l (later today), t (tomorrow) or b (until I'm back). Both go through the 500 ms guard and the nonce; Enter never answers. Approval cards, Red included, stay click-only (`specs/138a` §2.1, no answer by surprise).
7. **§19.5 item 8, terminal commands.** Provisional decisions, rules, proposals and notes still show a terminal command, behind Details, until in-app methods for them exist (item 10).
8. **What a preview records.** AC-26 says a preview writes nothing, by a byte check of the workspace and home; AC-1's "each call writes `app.request`" covers the methods of section 3, not the ratify methods of §19. So a successful `app.ratify_preview` writes nothing, `app.request` included; a refused preview and every apply write one `app.request`.
9. **§19.9, the `setting` kind** covers the ratified blocks of `config.toml` only, not the overrides store `settings.set` writes; such a target is refused `ratify_unsupported`. **`SPEC.md`**, called charter-class in §19.9 item 3, is not pinned in `ratified.lock`, so a preview of it is refused as not governed.

**Open deviations (the criterion or text stands, unmet, fix owed):**

10. **§19.5 item 3, per-kind controls.** Edit on a digest entry, Keep, Drop and Mark on a lesson, and "Keep all" on staged notes need the `app.lesson_*` and `app.retro_*` methods of slice C2, which are not built. Until then the inbox offers the choices `app.decision_get` gives, picked by number.
11. **§19.5 item 2, held research.** Its "If you accept / If you don't" lines exist in code, but neither `app.owed_list` nor `app.decision_get` lists held research, so the inbox does not show it.
12. **§19.5 item 5, the host tag.** Neither `app.decision_get` nor `app.owed_list` returns the record's host field, so the app draws no tag.
13. **§19.5 item 6, a system notification.** The app has no notification permission or plugin. A Red item bounces the Dock icon while the window is out of sight; no notification with the kind and role is shown. AC-30's clause (a notification carries the kind and the role only) holds for what is sent, but §19.5 item 6's notification is not raised. How to raise it (a new dependency, or the system API from a bundled app) is the operator's decision, not taken.
14. **AC-33, the side-by-side capture.** V2 changed the Decisions screen and its pull request records no side-by-side capture against v2. AC-33 is unmet for V2.
15. **AC-R1-E1, the `/retro` batch clause** ("a batch with one stale member applies nothing", §19.16 item 2). Neither R1 method takes a batch, so R1 does not meet that clause; it stands, and is met by the slice that adds a batch form (C2 or C3). `app.pending_ratify` (C3) does not exist yet, so AC-28's clause that it and `app.ratify_apply` refuse each other's targets is unmet until C3.

**Protections R1 added after the read (they narrow; §19.9 reads with them):**

16. **A preview belongs to the key that asked.** The binding hash (version 2) also binds the app key's name, and the stored preview keeps it: another key's apply is refused `ratify_unknown` and does not use the preview up. Previews are held by the daemon's engine. A failure to record or reload after a change has been written is reported as applied, with a warning.
17. **Paths.** A target whose path from the workspace or home down to the served file, the edit path, the ratified copy, `ratified.lock` or `config.toml` passes through a symbolic link is refused, and so is a name that differs only in letter case from a pinned name or a name on disk. This is checked at preview, at apply, and again under the scope's ratification lock, where the full base (`ratified.lock` and the live bytes) and `config.toml`'s previous contents are checked again before the write and any rollback. A file preview over an edit nobody ratified is refused `ratify_pending`.
18. **Secrets by name.** A setting whose name, or any part of its path, is `api_key`, `token`, `secret` or `password`, or ends in `_key`, `_token`, `_secret` or `_password`, is a secret whatever its value: masked, with no Apply. The check for secrets in a diff reads only added and removed lines.
19. **One plain value.** A setting target names a key inside a block (at least two parts); a whole block (`relay`, `hooks`) is refused, and so is an inline table at any depth, inside a list too, each `ratify_unsupported`.
20. **The manifest exception fails closed.** An agent manifest change counts as not Red only when the engine's own manifest reader reads both versions and their frontmatter is equal; a byte-order mark, a carriage return, a frontmatter line starting `---` or `...`, a missing delimiter or a manifest the reader refuses makes it Red, and every operator-scope (`op:`) manifest, agent or theme, is Red. The local-peer check needs a process id above 0, runs only for app connections, and its refusal carries `reason: "ratify_not_local"`.

**Fixes owed (each a candidate pull request):**

- G1. The per-kind controls, with `app.lesson_*` and `app.retro_*` (slice C2) (item 10).
- G2. List held research in `app.owed_list` and `app.decision_get` with its lines (item 11).
- G3. Serve the host field in `app.owed_list` and `app.decision_get`, and draw the tag (item 12).
- G4. Raise a system notification for Red items, once the operator chooses how (item 13).
- G5. Record V2's side-by-side capture against v2 in a follow-up pull request (item 14).
- G6. The `/retro` batch form and `app.pending_ratify` (C2 or C3), meeting AC-R1-E1's batch clause and AC-28's clause (item 15).

Options considered: none; this records the code as merged and what it owes. Simpler alternative considered: leave the text as written; rejected, because builders read the spec and items 1, 8 and 15 differed from it.

## 20. Amendment 138b-A9 (approved 2026-12-15): Settings serves config.toml: a masked read, quota meters, live keys in the app, and the sources made to agree

**Status: approved** by the operator on 2026-12-15, verbatim: "1253 is approved with your suggestions." The suggestions taken are the recommended answers in the decisions table below: OD-A9-1 (a), pin `[validator]` with the lowering-only live rule; OD-A9-2, `mission_budget_usd` is shown only until a token-denominated mission budget exists; OD-A9-3, not now. Recorded in the session that holds the operator's turn (135 §20.3). **The cross-family red-team read is done** (verdict: hold all eight build slices; one P0, three P1, one P2). Erratum 138b-A9-E2 (§20.15) is approved by the operator on 2026-12-16 (PR #1271, at `2ccf3d5c`), in their words: "approve specs … 138b-A9 (#1271), …" (one line that approved eleven amendments at once; the rest of it names the others), after the cross-family `red-team` read (gpt-6.2-sol) of that head cleared it. It answers every finding, and it governs where it differs from §20.1 to §20.14. The operator's standing words of 2026-12-16 apply to every choice E2 makes: "choose the lower friction / higher capability options for any outstanding choices". The bounds are no loss of capability against `main`, no new step on the default path, and Settings editable from the app wherever that is safe. **Layout:** until A9-S0 commits the reworked prototype (§20.15 item 8), §20.5's written layout governs. The file now at that path (#1188) decides nothing that §20.5 states. **Erratum 138b-A9-E4 (§20.17) is approved** by the operator on 2026-12-18 (PR #1298, at `f50cf20b5`), verbatim: "approve 138b-A9-E4", after the cross-family `red-team` read (gpt-6.2-sol) of that head returned CLEAR. Recorded in the session that holds the operator's turn (135 §20.3). For slice A9-W0 it governs §20.5 and AC-45 where they differ.

**The operator's words (2026-12-15, verbatim):**
1. "please draft any specs to cover gaps"
2. On the layout: "follow the config.toml flow plus keep any tabs you feel are useful. we can reorganize later."

**Amends:**
- §19.9 items 2 and 3 and erratum E2 item 9: the `setting` kind also covers a closed list of live (unratified) keys (§20.3, §20.5).
- §19.9 item 3's wording on `[harness.*] command` and "permissions" (§20.6).
- §19.9 item 6: an agent's staged change needs `review` and `ratify` (erratum §20.7).
- §20.5 and AC-45, for slice A9-W0: the journal's intent, one outcome per journal, committed reloads and the start gate (erratum E4, §20.17, approved 2026-12-18).
- §18.2 P8's "Settings still changes nothing", already superseded by §19.9 for ratified keys, now superseded for the live keys of §20.5 too.
- `specs/151`:
  - §2.5: the layout (§20.5);
  - §9.3 and §12.3's not-wired entries "quota meters (`specs/149`)" and "the `[connectors.*]` read", which this section serves;
  - §11.3 item 2, "Settings shows and never changes", for every row §20.5 makes editable.

**Depends on:** nothing unbuilt. The `ratify` grant and its two methods are built (R1, #1212; R2). C1's `settings` grant is not built and is not needed here (OD-A9-3).

**Not here:**
- The operator's own file `$DELPHI_HOME/operator/config.toml` (`logging.*`), which no agent reads or changes.
- `context/sources/trusted.toml` and `operator/trusted-sources.toml`.
- Environment variables.
- The overrides store (`local/settings.toml`) beyond what C1 already says.
- `Run delphi doctor` from the app.
- A meter refresh from the app.

**Why an amendment of 138b, not of 151 and not a new spec.**
- 138b owns every app method, the grants (§2.1, §3), C1, P8's `app.settings_get` and ratification in the app (§19.9). Most of this section is new methods and a change to the `setting` kind.
- The erratum (§20.7) belongs in 138b too. Putting everything in one file keeps the pull request to one spec (`AGENTS.md`).
- 151 owns the screen's layout. This section amends 151 §2.5 from here, as §19.2 amended 151-A1's binding.
- A new spec would split one design across three files: 138b's rules would govern its methods, while its text would sit elsewhere.

### 20.1 What is true on `main` today (verified at `4a3bf18f`)

1. **Which keys are ratified** is decided in code.
   - `delphi_core::lock::ACCESS_KEYS` lists 14 whole tables: `endpoints`, `access`, `auth`, `harness`, `connectors`, `exec`, `relay`, `hooks`, `update`, `search`, `library`, `grades`, `daemon` and `bridge`.
   - `PINNED_KEYS` adds two single keys: `seats.spread` and `routing.max_cost_class`.
   - Every other key of `config.toml` is live: it is read from the file and never ratified.
2. **The app writes `config.toml` only through `app.ratify_preview {kind: "setting", target, proposed}` and `app.ratify_apply {preview_id, hash}`**, under `ratify`.
   - `setting_target` (`crates/delphi-engine/src/app_ratify.rs`) refuses, each as `ratify_unsupported`:
     - a key outside the ratified tables and the two pinned keys;
     - a whole table;
     - a value that is or holds a table.
   - `is_red` returns `true` for every `setting`.
   - A key whose name, or a part of its path, marks a secret is masked and has no Apply (E2 item 18).
   - The apply writes `config.toml` with `toml_edit` and advances the ratified copy and its pin.
3. **No read serves this workspace's configuration values to the app.** `app.settings_get` (`read`, P8) serves role tiers, the pace, token use, the Council's token ceiling and a count of proposals. The Settings tab names eight rows with no value, each marked "set at a terminal":
   - `routing.assignment`, `routing.enable_dynamic_scaling`, `routing.cross_provider_builder_critic` and `routing.single_call_harness`;
   - `routing.emergency_endpoint`;
   - the budget cap (`budget.mission_budget_usd`);
   - `[theme] name` and `[privacy] default_mode`.
4. **No read serves quota meters to the app.** Spec 149's slices Q1 to Q3 are built. The cache is `<workspace>/local/quota.json` (`crates/delphi-engine/src/quota.rs`), read by `delphi quota`. `bridge.preflight` (`jobs`) answers only whether a job would be admitted.
5. **`HarnessProfile` has no `command` field** and is `deny_unknown_fields` (`crates/delphi-adapter/src/config.rs`). `RED_TARGETS` nevertheless lists `harness.*.command`, and the app's free-form key field suggests `harness.claude.command`. `RED_TARGETS` also lists `permissions` and `permissions.**`, which name no table of `config.toml`. Neither can be previewed today: `harness.<cli>.command` would not load (no Apply), and `permissions.*` is outside the ratified tables.
6. **The schema's description** (`schemas/config.schema.json`) names six ratified tables: `[[endpoints]]`, `[access]`, `[auth.*]`, `[connectors.*]`, `[harness.*]` and `[exec]`.
   - `docs/reference/config.md` marks `[validator]` with ◆, but `validator` is not in `ACCESS_KEYS`.
   - It marks only `[library.acquire]` with ◆, but the whole `[library]` table is pinned.
   - It leaves `[bridge.*]` unmarked, although that table is pinned (`specs/154` E1).
   - Spec 040 §15.1 calls `[validator] mode` "a ratified setting".
7. **Keys the code reads but the reference files omit:**
   - `routing.checkpoint_model` and `routing.checkpoint_wait_sec` (`boot.rs`): absent from the schema, the docs and the example;
   - `harness.subscription_budget_tokens`: absent from the docs and the example;
   - `access.role_family.<role>`, `access.primary`, `access.failover` and `access.on_weaker`: absent from the schema, and named in the docs only in passing or not at all;
   - `models.catalog.<id>.reduced` and `.lineage`: absent from all three files.
   - The example also omits `[relay]`, `[hooks]`, `[away]`, `[session]`, `[optimistic]` and `[hosts]`.
8. **Grants at pairing:** `PAIRING_GRANTS` is `read` and `request`, and `CODE_GRANTS` is `read` (`crates/delphi-core/src/app_keys.rs`). So a key paired by code holds `read` and nothing else.
9. **Found by E2 (verified at `0f04ebdd`):**
   - R1's `setting` apply (`app_ratify.rs` `write_locked`) writes `config.toml` through `lock::write_atomic` under the ratify scope lock only. It takes neither registry lock and does not check `local/relink.journal.json`, so it is outside 058 §23.2 R6 / A11's one writer (`registry_lock::update_config`), which `ratify::add_connector` already uses.
   - `routing.enable_dynamic_scaling` and `routing.cross_provider_builder_critic` are read by no code (`config.rs`: "Other keys in the table … are not read here"). They exist only in the example file.
   - `fact_mode::read_latch` returns ceiling `ratify` when no latch file exists, and `ValidatorMode`'s default is `advisory`.

### 20.2 B1: a read of this workspace's configuration (`app.config_get`)

1. **A new read, `app.config_get {}`, under `read`.** No new grant (§2.1 item 2).
   - It takes no parameter and writes nothing, `app.request` included (as E2 item 8 says of a preview).
   - It starts no model call, no job and no process (§2.1 item 5).
   - It is added to `app_keys.rs` (its own read list, as `OWED_READS`), to `app_grants.toml` (a gate path) and to the bridge's method table and read words.
2. **What it returns:** one row per entry of the key inventory (§20.15 item 6), plus the set entries of each list of tables. Every value passes through its key's **projection** (item 3) before the reply is built. Each row has:
   - `key` (dotted; an operator-named segment is replaced as item 4 says) and `section`;
   - `value`, `in_effect` and `default`, each projected the same way;
   - `in_effect`: the value the engine is actually using, taken from the merged policy the daemon loaded (for `[validator]`, `fact_mode`'s effective value, §20.15 item 5). It is never the ratified copy's text alone. When the effective value differs from the file's, the row adds `held_by`: `ratify`, `migration`, `latch` or `promote`;
   - `pending`: whether the projected file value differs from the projected ratified value. A difference that lies entirely beneath the projection is not shown per row;
   - `class` and `edit` (§20.15 item 3), and `takes_effect` (B-A9-1).
   - The reply also carries `ratified_pending` (one boolean for the whole file: the ratified blocks hold an unratified edit, which `ratify_pending` already discloses) and `reply_hash`, a hash of the projected reply only. A change that only an opaque value sees changes neither the hash nor any `pending`.
   - A set key that is not in the inventory goes under `unknown`. With `read` only, the reply gives just their count. With `private`, it gives their names. It never gives their values.
3. **Projections are an allowlist.** Every inventory entry names one projection, and an entry without one is `opaque`.
   - `bool`, `number`: the value.
   - `enum`: the value when it is in the closed set in code; otherwise `invalid`, with none of its bytes.
   - `ident` (model ids, role, family and harness names): the value when it is 1 to 128 characters of `[A-Za-z0-9._:/@-]` and the redactor leaves it unchanged; otherwise `set`.
   - `url`: scheme, host and port only. A path, query, fragment or user-info is replaced by `…`.
   - `credential_ref`: the scheme only. The variable name of an `env:` reference is added only with `private`. A `command:` argument is never shown.
   - `personal`: `withheld` with an item count under `read`. With `private`, the items are returned after the redactor; an item the redactor changes is returned as `masked`.
   - `count`: the number of entries.
   - `opaque`: `set` or `not set`, under every grant. Opaque covers:
     - every secret-named key;
     - every `exec.env.<VAR>` value and every `daemon` environment value;
     - every `endpoints[].headers.<name>` value and every `auth.<name>.authorization_params.<k>` value;
     - every free-text string the inventory does not type;
     - every unknown key.
   - The redactor still runs over every string that a projection returns, as the last step.
4. **Operator-named segments are personal.**
   - These segments are the operator's own names, and the reply gives each one as an ordinal (`connector 1`) unless the key holds `private`: `connectors.<name>`, `auth.<name>`, `endpoints[].name`, `exec.env.<VAR>`, `headers.<name>`, `authorization_params.<k>`, `models.catalog.<id>` and `host.models.<host>`.
   - A segment taken from a closed set in code (`harness.<cli>`, `search.<engine>`, `models.<family>`) is shown as it is.
   - The `personal` keys are §20.2's list plus `handling.company_wide_recipients`, every field of `[[handling.path]]` (`kind`, `under`, `traits`) and `workspace.isolated`'s path forms, if the parser has any.
   - The method reads the calling key's grants again at the call, as `app.pending_ratify` reads `ratify`.
5. **The same policy applies to every byte the daemon sends the app.** The daemon applies it before a reply leaves for the bridge. Nothing in the app removes anything. It covers the rows (`value`, `in_effect`, `default`, `pending`, `unknown`, the list entries), `app.quota_get`, and every part of `app.ratify_preview` and `app.ratify_apply`: targets, diffs, summaries, errors, warnings, notices and receipts. R1 is covered too, not only the new methods.
   - **Target.** The key path is returned with §20.2 item 4's ordinals.
   - **Diff.** A `setting` preview carries one line per changed key, and never the file's context lines:
     - the key path, then its old and new values, each projected by the key's class (item 3). A withheld old value is `withheld`, and an opaque value is `set`, `not set` or `changed`;
     - the unchanged lines appear only as a count: "N other lines unchanged".

     The daemon never returns the proposed value as typed. The app draws its own field's contents beside the projection, labelled "you typed". The daemon's lines are the only authority for what will change. A preview whose change touches any key besides its target (a parse-level side effect) lists that key as well. This projected diff is "the whole diff" of AC-27 and §19.9 item 3: every changed key appears and none is collapsed.
   - **Summary.** The summary is built from the same projected lines.
   - **Errors.** An error is a code (`ratify_refused`, `ratify_unsupported`, `ratify_terminal`, `ratify_stale`, `ratify_busy`, `ratify_pending`, `ratify_rollback_failed`, `config_invalid`), plus at most the projected key path and the line number. The parser's message is not sent, not even masked or truncated. It goes only to the daemon's local log.
   - **Warnings and notices.** Each warning or notice comes from a fixed template in code, filled only with codes, projected key paths and counts. Free text from a parser, a file or a subprocess is not sent.
   - **Receipt.** `app.ratify_apply` returns `{applied, red, reply_hash, warnings}`. `reply_hash` is keyed (the next bullet), and the raw `ratified.lock` pin is not sent. The app reads no pin from this reply today (verified for `app/src`).
   - **Binding hashes.** The preview's binding hash and `reply_hash` are keyed with a key the daemon draws at start (BLAKE3 keyed mode), so neither can be tested against a guess. Two files that differ only in an opaque value give the same `reply_hash` (AC-46).
   - **Secret entry stays at the terminal.** A target that is secret-named, or whose proposed value the redactor's credential patterns match, gets no Apply. The reply names the key and says "enter this at the terminal" without repeating the value. This is R1's behaviour today, extended to the value's shape.
     - A non-secret `exec.env.<VAR>` value stays app-writable and write-only, as it is on `main`.
     - A `credential_ref` (`keychain:`, `env:`, `command:`) is a reference, not a secret, and stays app-editable.
   - **The fence is at run time, not in merge order.** A9-PX0 adds the feature `ratify_preview.projected` to `app_keys::FEATURES`, so that `app.hello`'s `methods` lists it beside `app.ratify_preview` (§18.2 P9 item 3, the same mechanism as `research_ask.topic`). A daemon that lists it promises item 5 for every `setting` preview and apply reply.
     - The app sends no `setting` preview without it, free-form R1 included. `RatifySettings`, the named rows and the free-form field all show R1's existing same-size notice instead: "This daemon must be updated to change settings from the app: `delphi update`, then restart it" (H3).
     - The bridge enforces the same rule on its own. `Bridge::ratify_call` refuses an `app.ratify_preview` whose `kind` is `setting` before sending anything, unless the connection's `hello` listed `ratify_preview.projected`. The window can't get around this.
     - A `file` preview is unchanged. It diffs a governed file, not `config.toml`, and it keeps working against every daemon that serves it today.
6. **Never the raw file.** The `config.toml` tab's TOML view is built by the app from the projected rows, is labelled "masked view, not the file", and has no comments.

### 20.3 B2: the eight rows named without a value

None of the eight is ratified. Under §20.15 item 3, four become editable from the app as live keys, two are shown as read by nothing, and two are shown only.

| Key | From the app | Red | Why |
| :-- | :-- | :-- | :-- |
| `theme.name` | yes, any installed pack | no | display only (GOVERNANCE §5.8) |
| `privacy.default_mode` | yes, the parser's closed set | no | the session's default mode; widens no reach, trust or cap |
| `routing.assignment` | yes, `static` or `discovered` | no | always under `max_cost_class` and the caps |
| `routing.single_call_harness` | yes | widening only | `on` lets a harness CLI serve a single call; turning it `off` is plain |
| `routing.emergency_endpoint` / `emergency_model` | yes, one key at a time when both are set; setting or clearing the pair is done at a terminal | **yes** | names where the emergency record goes; the parser refuses one without the other, so a one-key preview from nothing has no Apply |
| `routing.enable_dynamic_scaling` | shown: "this daemon does not read this key" | n/a | read by no code (§20.1 item 9) |
| `routing.cross_provider_builder_critic` | shown: "this daemon does not read this key" | n/a | the same; `[H-007]` is enforced elsewhere, not by this key |
| `budget.mission_budget_usd` | **shown only**; a direct preview is refused `ratify_terminal` | n/a | OD-A9-2 |

A row shows its projected value. "Set at a terminal" is removed wherever an edit exists. The duplicate `max_cost_class ◆` line is removed.

### 20.4 B3: quota meters in the app (`app.quota_get`)

1. **A new read, `app.quota_get {}`, under `read`.** It is added to `app_grants.toml` (a gate path). It returns:
   - Each carrier's last `Meter` from `local/quota.json` (spec 149 §3):
     - carrier, windows (name, scope, used fraction or `unknown`, `resets_at`, `reached`), `read_at`, age, and `stale` (older than `[quota] max_age_secs`);
     - the source: `oauth`, `gh`, `agy usage`, `codex app-server` or `from last run`;
     - the plan label, vendor text drawn inert and never branched on (spec 051).
   - Each harness CLI's **`quota_source`**, read from the ratified copy (where it takes effect), with the file value and `pending` as in §20.2.
   - `[quota] routing`, `avoid_above` and `max_age_secs`, in effect.
   - The `[bridge.limits]` ledger's use against each cap: calls and tokens for the day, and for the window with the window's end **when the ledger can give them** (B-A9-4). When it cannot, the window fields are `unavailable`, never `0`, and the reply says `window: "unavailable"`. These are counts only, from `bridge/ledger.jsonl`.
2. **It reads only the cache and the ledger.** It never refreshes a meter, starts a process, touches the network or reads a credential store. The daemon's own ten-minute refresh is unchanged.
   - A missing or unreadable meter is `unknown`, never empty (149 AC-5).
   - A field not in 149 §3's shape is dropped. The cache already holds no token, account id or email (149 §4, item 5).
   - Every string in the reply passes §20.2 item 3's projection; the plan label is `ident` or `set`.
3. **`quota_source` is surfaced and edited as a row** of the `[harness.<cli>]` group and of Routing & Quotas: `claude` takes `oauth` or `off`, and `copilot` takes `gh` or `off`.
   - It is a ratified key, so it goes through `ratify` and is Red.
   - The row says what the opt-in does, in the words of 149 §4, item 2: it reads the CLI's own login token for one request, to one host.

### 20.5 B4: every other key, by `config.toml` section

**Layout.** This text decides layout. Once A9-S0 commits the prototype of §20.15 item 8, that prototype decides what this text leaves open, and this text wins where they differ. Settings has five tabs, in this order: **Connectors & CLIs** (Settings opens here), **Routing & Quotas**, **Workspace & Appearance**, **config.toml** and **Terminal-Only & Charter**.
- **Visible rows.** The screen draws the set V: every row of `app.config_get` whose class is not `hidden` and whose entry is not `inert`; plus every `inert` row whose key is set; plus every `hidden` row whose key is set, under a folded "Removed keys" line in the config.toml tab.
- **Exactly once.** Each row of V is drawn exactly once on the whole screen: in the tab the prototype places it, otherwise in the config.toml tab.
- **The filter.** The config.toml tab's filter searches all of V. A hit drawn in another tab shows as a one-line pointer to that tab, never as a second row.
- **Section order.** The config.toml tab follows the section order of `crates/delphi/config.example.toml`.
- **Terminal-Only & Charter** lists each terminal line with a Copy button. Its charter edit is slice R4's, and it is drawn disabled ("not in this build") until R4 is built.
- **One row component.** Every tab draws the same component, so a key looks and acts the same wherever it appears.
- **An older daemon.** When `app.config_get` or `app.quota_get` is not served (`method_not_found`), the screen keeps what P8 and C1 already draw: role tiers, the pace, token use, the Council's token ceiling, the proposal count, Appearance and reduce motion. In place of values it shows one line, "this daemon does not serve configuration values yet". It never draws a blank tab and never a zero.

**The inventory and its classes.** One table in code, `settings_class::INVENTORY`, is backed by the parsers (§20.15 item 6). Each entry holds the key's path pattern, projection, class, `edit` rule and `takes_effect`.
- **Classes:**
  - `editable`: the app may preview and apply it;
  - `shown`: drawn, never previewed;
  - `terminal`: drawn with the one line that sets it;
  - `hidden`: removed or ignored;
  - `inert`: read by no code.
- **Edit rule.** An `editable` entry names its allowed values and, for each transition, whether it is `plain` (not Red) or `red`. A transition the table marks narrowing is plain, and one it marks widening is Red. A transition not named is refused.
- **Closed, and fail-closed.** A path not in the table, and every key added later, is `shown` until a spec names it. Red is confirmation, not authorization; the edit rule is the authorization.
- **Enforced in the daemon.** `setting_target` looks every `app.ratify_preview` and `app.ratify_apply` up in the table, whichever screen or caller sent it, and refuses:
  - `ratify_terminal` (with the line that sets it) for `terminal`, and for any transition the table sends to a terminal;
  - `ratify_unsupported` for `shown`, `hidden`, `inert` and unknown paths;
  - the existing no-Apply for a secret-named key.
  - The apply checks the transition again against the value it reads under the locks.
- **Ratified keys.** Every key of the ratified tables that the inventory names stays `editable` and Red, exactly as R1 serves it today. A key R1 accepts today and the parser does not read had no effect, so it is not a capability lost.
- **No second write route.** C1 gains no `config.toml` route (OD-A9-3).

**What an app write to `config.toml` does (R1's ratified keys and the live keys alike).**
- The preview writes nothing.
- The apply follows the one writer protocol (058 §23.2 R6 / A11):
  - take `registry_lock::lock_registries`, then the ratify scope lock, in that order (154 §4.2);
  - refuse `ratify_busy`, naming the journal, while `local/relink.journal.json` exists;
  - read the file fresh under the locks, and check the binding base (its live bytes included) and the transition;
  - **commit as one unit**, with the locks held throughout:
    1. **Publish the journal durably.** Write `local/ratify.commit.json.tmp` exclusively, mode 0600, holding each target file's path, its bytes before the change (or "absent"), and the BLAKE3 of its bytes after the change (or "absent"). Fsync it, rename it to `local/ratify.commit.json` without replacing an existing file (`renameat2(RENAME_NOREPLACE)` on Linux, `renamex_np(RENAME_EXCL)` on macOS), then fsync `local/`. A journal that is visible is therefore always complete. Nothing else is written until both fsyncs have returned. The daemon never serves this file.
    2. **Write the data.** Write `config.toml` through `registry_lock::write_config`, then the ratified copy and `ratified.lock` through `ratify::apply_locked`. Each goes to a temporary file in the same directory, which is fsynced, renamed over the target, and then its directory is fsynced.
    3. **Commit.** Remove the journal, then fsync `local/`. **This is the commit point.** `applied` is sent only after the directory fsync has returned.
       - **If the unlink succeeds but the fsync of `local/` fails**, the journal's removal is not durable: after a power loss the journal can reappear. The daemon goes through these steps in order, keeping the locks held:
         1. **It retries the fsync of `local/`**, three times in total. If one succeeds, it reads the targets. When no journal is visible and every target equals its "after" hash, the commit point is reached and the reply is `applied`.
         2. **Otherwise it publishes the undo record again, before restoring any file.** The record is built from the copy held in memory and published as in step 1: a temporary file, fsync, a rename that can't replace, then an fsync of `local/`. When both fsyncs have returned, it rolls back as below, and the reply is the refusal `ratify_commit_failed` ("before").
         3. **If the record can't be shown to be durable again** (any of those calls fails), the reply is **`ratify_indeterminate`**. This is not a refusal. It carries only the projected key paths (§20.2 item 5) and says "the change to <key> may or may not be in effect; Delphi is settling it". A republication that failed after its rename leaves the journal **visible**, and the retries below handle that case.
       - **The indeterminate state:**
         - a doctor problem is raised, and every app write is refused `ratify_busy`, naming it;
         - the undo record stays in memory, together with the **phase**:
           - `commit_unsynced`: the data written, the journal unlinked;
           - `rollback_unsynced`: the files restored, the journal unlinked;
           - `keep_current_unsynced`: the operator kept the current files in `RatifyJournal`, and the journal was unlinked. This phase is held on disk by `ratify.keep.json`, as described below, not in memory alone.
           - `keep_current_final_unlink`: `ratify.keep.json` and the journal are both unlinked, but the fsync of `local/` after the last unlink has not returned. This phase is held in memory only (`RatifyJournal`, below).
         - **The retry.** Every 5 s, the daemon takes the writer locks, **reads the state first** (is a journal visible, and is each target "before", "after" or "other"?), and only then acts:
           - **A journal is visible** (a republication that got as far as its rename, whatever the phase): the daemon fsyncs the journal and `local/`, then rolls back as below. The outcome is never `applied` while a journal is visible.
           - **No journal is visible, and every target matches the phase** ("after" for `commit_unsynced`, "before" for `rollback_unsynced`): the daemon fsyncs `local/`. When that returns, the files are read once more, and the outcome is settled.
           - **No journal is visible, and the phase is `commit_unsynced`, but the fsync fails again:** the daemon publishes the record again (step 2's method) and continues on the next attempt.
           - **Any target is "other":** nothing is restored. The case goes to start-up recovery's "matches neither" path (`RatifyJournal`).
         - **Settled means verified and durable.** `ratify.resolved {outcome: "applied"}` is emitted only when no journal is visible, an fsync of `local/` has returned after the last journal operation, and every target equals its "after" hash. `not_applied` means the same with every target equal to its "before" bytes. Each emits once, with the projected key paths, clears the doctor problem and lifts the fence. The operator has nothing to do.
         - if the daemon exits first, the start-up recovery below settles it.
  - **On any error before the commit point**, still under the same locks, the restore uses the same ordering:
    - restore each file from the journal by temporary file, fsync, rename and directory fsync; a file that was "absent" is removed, then its directory fsynced;
    - only then remove the journal and fsync `local/`;
    - only then send the original refusal.
    - If the journal's unlink succeeds but the fsync of `local/` fails, the files are already "before" and fsynced, so the refusal stands. The journal's removal is not durable, though, so app writes are refused `ratify_busy` and a doctor problem is raised. The daemon retries the fsync of `local/` in the background every 5 s, and lifts the fence on the first success. A journal that reappears after a power loss restores nothing (start-up recovery, below).

    Rollback errors are never discarded. If a restore fails:
    - the journal stays;
    - the reply is `ratify_rollback_failed` with the projected key paths;
    - a doctor problem is raised;
    - every app write is refused `ratify_busy` (naming the journal) until the restore succeeds.
  - A leftover `ratify.commit.json.tmp` or `ratify.keep.json.tmp` is removed first, and `local/` fsynced. An existing `ratify.keep.json` is handled by the `keep_current_unsynced` retry before the journal comparison below. A rename that didn't happen published nothing. **At start**, before any config is served and under the same locks, a daemon that finds `ratify.commit.json` first compares each target file with the journal:
    - **every file equals its "after" hash:** the change was applied. The daemon removes the journal, fsyncs `local/`, and emits `ratify.resolved {outcome: "applied"}`;
    - **every file equals its "after" hash or its "before" bytes:** the daemon restores from the journal in the same order (files, then removal of the journal, then the directory fsync), and emits `ratify.recovered`, as below;
    - **any file matches neither:** some other writer committed after the journal's removal, which became visible but not durable. The daemon restores nothing and keeps the journal. It raises a doctor problem naming the files, and refuses app writes `ratify_busy` until the `delphi doctor --fix` remedy `RatifyJournal` settles it (OD-A9-12):
      - it shows each target file's current state: "before", "after" or "other";
      - it offers one choice: keep the current files and discard the journal (the default), or restore "before" from the journal;
      - **the choice is bound to what was shown:** a digest of the journal's BLAKE3 and each target's identity and state. Before restoring or discarding anything, the remedy takes the writer locks and recomputes that digest. Then:
        - **if it differs** (a target changed, or the journal was settled or replaced), nothing is done, the remedy shows the new states, and it asks again;
        - **if the journal is gone,** it says "already settled" and does nothing.
      - **Restore "before"** follows the rollback's ordering, then removes the journal and fsyncs `local/`. If that fsync fails, the phase is `rollback_unsynced`, under V5-1's retry.
      - **Keep current (the default)** never restores anything. Under the writer locks, after the digest check above:
        1. **Record the choice durably.** Write `local/ratify.keep.json.tmp` (mode 0600), holding the journal's BLAKE3 and each target's identity `(device, inode, ctime in nanoseconds, size, BLAKE3)` as the operator confirmed it. Fsync it, rename it to `ratify.keep.json` without replacing an existing file, and fsync `local/`. If any of these calls fails, the remedy does nothing else: the journal stays, the remedy says "not yet durable; nothing was changed", and the remedy can be run again.
        2. Unlink the journal, then fsync `local/`.
        3. Unlink `ratify.keep.json`, then fsync `local/`. The choice is settled: `ratify.resolved {outcome: "kept"}` is emitted, the doctor problem is cleared, and the fence lifts.

        If the fsync in step 2 fails, the remedy says "kept; Delphi is finishing it". The phase is `keep_current_unsynced`, and the daemon finishes it. If the fsync in step 3 fails, the remedy says the same, and the phase is `keep_current_final_unlink` (below). The operator runs nothing again.
      - **The `keep_current_unsynced` retry.** Every 5 s, and at start, while `ratify.keep.json` exists, the daemon takes the writer locks and reads the state first. **It never restores a file.**
        - **A journal is visible.** This only happens after a power loss brought it back. If its BLAKE3 and every target's identity equal the bound ones in `ratify.keep.json`, the daemon unlinks the journal and continues below. Otherwise the binding doesn't hold, the daemon removes nothing, and `RatifyJournal` asks again, showing the new states.
        - **No journal is visible.** The daemon fsyncs `local/`. When that returns, it unlinks `ratify.keep.json` and fsyncs `local/`. When that returns, the choice is settled as in step 3.
        - **A target has changed since the choice was made** (a later writer), while no journal is visible: the choice already took effect, so the retry still makes the removal durable. It restores nothing.
        - **The final unlink's fsync fails** (in step 3, or in this retry): `ratify.keep.json` is gone and no journal is visible, but the removal is not durable. The daemon holds the phase `keep_current_final_unlink` in memory. The write fence stays raised, and every 5 s the daemon retries the fsync of `local/` alone, even though both markers are gone, until one returns. Only then is the choice settled as in step 3. If the daemon restarts first, a `ratify.keep.json` that reappears is handled by this retry (`keep_current_unsynced`), from disk.
        - App writes stay refused `ratify_busy` while `ratify.keep.json` or the journal exists, and while the phase is `keep_current_final_unlink`.
      - like every `doctor --fix` remedy it runs only at a terminal. The app shows only the doctor problem.

    So a journal that comes back after a power loss never overwrites a later commit. It emits a `ratify.recovered` notice: "the change to <key> was interrupted and not applied". A journal that can't be parsed is kept, a doctor problem is raised, and app writes are refused `ratify_busy`.
  - A relink, a `delphi bridge setup` or any other writer refuses or waits while the journal exists, exactly as an app apply does for `relink.journal.json`.
- A live-key apply **never advances the pin**, and the ratified blocks stay byte-identical (AC-38).
- An apply is refused `ratify_pending` while the ratified blocks hold an edit nobody ratified. `[validator]` while it is held by migration does not count as such an edit (§20.15 item 5).
- **Project paths.** No app write touches `projects.json`, a `.delphi-project` marker or a session's project pin. `workspace.projects` stays `terminal` (`delphi project register`, `delphi project relink`).
- **The probe.** `bridge.copilot.probed = probe` keeps the effect of R1's free edit (Copilot becomes eligible for single calls, `route.rs`, `harness_single.rs`) and replaces the hand-typed fingerprint with the check it stands for.
  - The preview is Red. It says: "runs the Copilot probe: three calls through the bridge, a few of your plan's requests. On a pass, `[bridge.copilot] probed` is set to this program's fingerprint."
  - The apply runs the probe `delphi bridge setup copilot` runs: `harness_single::probe(Cli::Copilot, program, model, token, &roots(home), &[ws_dir], Some(&copilot_cache_dir(home)), 120 s)`, the three-call probe with the bridge's launch recipe, with no lock held.
    - Its inputs are resolved the same way the CLI resolves them:
      - `program` is the installed Copilot program the bridge launches;
      - `model` is `copilot_probe_model`'s rule: the first model of an allowed `copilot` harness endpoint;
      - `token` is `[bridge.copilot] credential`, a reference resolved inside the daemon and placed only in the child's environment.
    - The report is saved for the doctor (`ProbeReport::save`), exactly as the CLI saves it.
    - The verdict is one function, `ProbeReport::verdict() -> Option<fingerprint>`: `Some` only when every check passed and a fingerprint was taken. It moves out of `bridge_cmd::bridge_probe`'s `match`, so the CLI and the daemon share both the probe and the verdict.
    - `capabilities::probe_copilot_l1` (the one-call Council probe) is not used here.
    - A probe with no credential reference, or one that names no readable token, fails with `probe_no_token` before any call is made.
  - On a pass, the daemon commits the computed fingerprint through the one writer, into a fresh read of the file, and changes only `[bridge.copilot] probed`.
  - On a fail, it writes nothing, and the notice is `probe.failed` with the failed check's code as `reason`.
  - The apply replies at once with `{accepted: <id>, state: "probing"}`. It never says `applied`: that word is sent only after a commit point (§20.5, the commit). The outcome arrives as one notice: `probe.applied`, `probe.failed {reason}`, `probe.superseded` or `probe.inputs_changed`. `reason` is one of:
    - a probe check's code;
    - `probe_no_token`;
    - `ratify_pending`.

    The row's `in_effect` changes on the next read.
  - **A probe is a ticket.** At acceptance the daemon keeps, in memory and never sent:
    - a ticket number;
    - the **probe generation**, captured under the locks at acceptance, **after the baseline below**;
    - the bytes of `[bridge.copilot]` `credential` and `probed`;
    - the resolved `program` with its fingerprint;
    - the `model`.

    **The probe generation** lives in `local/probe.generation`, mode 0600, never served. It holds `{generation, config_identity}`, where `config_identity` is the `(device, inode, ctime in nanoseconds, size, BLAKE3)` of the `config.toml` that the last generation-aware write left. A missing file reads as `{0, none}`.
    - **The baseline, at an app probe's acceptance.** Under the writer locks, before the ticket is made:
      1. **Reconcile.** The daemon reads `local/probe.generation`.
         - If `config_identity` is `none` (no file yet), there is nothing to reconcile: no writer has been tracked.
         - If it differs from the current `config.toml`, an unaware write happened **before** this acceptance, so the counter is advanced by one. That supersedes any older ticket, but not this one.
      2. **Advance for the acceptance**, as below.
      3. **Record durably** `{generation, config_identity = the current config.toml's identity}`: a temporary file, fsync, rename, then an fsync of `local/`.
      4. **Capture** the recorded generation in the ticket.

      If step 3 fails, the probe is refused at acceptance with `probe_generation_unwritable`, before any call is made, and a doctor problem is raised. So the first probe, and any probe after an editor's change, starts from the file as it is. Only a write after acceptance can supersede it.
    - **Every generation-aware write** goes through `registry_lock::write_config` (the one writer), which is the only code that changes the counter, apart from the same-value Copilot case below. Under the locks, it does the following in order:
      1. compares the current `config.toml` with `config_identity`. If they differ, a writer that doesn't know the generation (a pre-V4 binary, or an editor) has written since, and the counter is advanced;
      2. advances the counter if its own write is one of the cases below;
      3. writes the config;
      4. records the new file's identity.

    Each of the following advances it by one, under the writer locks, **before** its own config write:
    - accepting an app probe;
    - an app `clear`;
    - a CLI `delphi bridge setup copilot`;
    - any other writer's write to `[bridge.copilot]` `probed` or `credential` (the writers in AC-45's audit table).

    It advances **even when the value written equals the one already there**. A crash between the config write and recording its identity reads as a write by an unaware writer at the next check, which again only supersedes. The new value goes to a temporary file, which is fsynced, renamed, and then `local/` is fsynced. The counter is advanced before the config write (step 2 before step 3), so this fails safe: a crash between the counter's write and the config write can only supersede a probe, never let a stale one commit. Because the counter lives on disk and every writer advances it, it works across processes, unlike a ticket held in memory.

    **The operation's intent.** The locked update path (`registry_lock::update_config` and the callers listed in AC-45's audit table) takes the operation's intent with the change: `copilot` for each of the cases above (accepting an app probe, an app `clear`, a CLI `delphi bridge setup copilot`, and every other write to `[bridge.copilot]` `probed` or `credential`), and `other` for everything else.
    - **A `copilot` operation advances the counter durably even when its new text equals the file's,** so that `update_config` skips the write (`registry_lock.rs:128`). Under the same locks, steps 1, 2 and 4 above run without step 3: the counter advances, and `{generation, config_identity}` is recorded by temporary file, fsync, rename and an fsync of `local/`.
    - **An `other` operation that changes nothing** leaves the counter, the recorded identity and any ticket alone.
    - **What file identity can't see.** An older binary that changes nothing on disk (it skips the write, as `update_config` does) leaves no trace, so the identity check can't detect it. An older binary that writes identical bytes does change the identity (a new inode for a rename, a new ctime for an in-place write), so it is caught at the next check.
  - **At commit**, under the locks and against a fresh read, the fingerprint is written only when all of the following hold:
    - the ticket is still current, and the probe generation read fresh under the locks equals the ticket's;
    - the current `config.toml` equals the recorded `config_identity`, so every write since acceptance was generation-aware. Otherwise the generation is advanced and the notice is `probe.superseded`. An unaware write is caught whether it happened last or was followed by an aware one, because the aware write's step 1 advances the generation first.
    - `credential` and `probed` are byte-equal to what was kept;
    - the installed program's fingerprint equals the probe's.

    Otherwise nothing is written and the notice names why (`probe.superseded`, `probe.inputs_changed`). A generation that has moved gives `probe.superseded`. A `probe.generation` that can't be read or parsed also gives `probe.superseded`, raises a doctor problem, and writes nothing. An unrelated edit, to another key or another block, doesn't stop the commit. Ratified edits that nobody has ratified do stop it.
    - At acceptance, the probe is refused `ratify_pending`, as every apply is, before any call is made.
    - At commit, such an edit that arrived during the probe gives `probe.failed {reason: "ratify_pending"}` and writes nothing. The notice says "ratify the pending change, then probe again".
  - `clear` removes the key through the one writer.
  - **Mixed writers are a release condition of A9-PB0.**
    - Every writer of `config.toml` in AC-45's audit table must reach the file only through `registry_lock::write_config`.
    - A writer that can't do so, and every binary built before A9-PB0, is covered by the identity check, not by its own cooperation. No version check is relied on.
    - PB0 does not merge without AC-51's fixture of a pre-V4 CLI.
  - It uses no new method and no grant change: it goes through `app.ratify_preview` and `app.ratify_apply` under `ratify`, so it needs no terminal merge.
- **Parity with the base.** The parser-backed inventory (AC-42) lists every key that the base's `setting_target` accepts: every key inside the `ACCESS_KEYS` blocks and the `PINNED_KEYS`. Each such key must be one of the following:
  - editable in A9 with the same effect;
  - reached by a named guarded flow with the same effect (today only the probe);
  - listed in `PARITY_EXCEPTIONS`, in code, each entry with a reason. The list is empty at E2.

  A key the base can apply that A9 refuses, with no entry in either place, fails the build (AC-51).
- **Workspaces.** A preview is bound to its workspace. An apply arriving after the asking connection has switched workspace is refused `ratify_stale`. The app drops rows and previews on a switch.
- The preview says whether the change takes effect now or at the next daemon start. A post-state that would not load has no Apply.

**The overrides store (C1)** stays as C1 says: `reduce_motion`, and `pace` only toward `frugal`, under `settings`, writing `local/settings.toml`. No `config.toml` key moves into the overrides store. A role's tier stays at a terminal (C1 item 1). Whether plain live keys should also be reachable under C1's `settings` grant, so that a key without `ratify` may change them, is OD-A9-3.

**The editable list.** These are the only live keys the app may edit. Every other live key is `shown`, unless the list below of non-editable keys names it otherwise. "↓" means narrowing (plain) and "↑" means widening (Red); a key marked "Red" is Red both ways. `private` is needed only where a value must be seen; an edit under `ratify` alone sees the old value as `withheld`.

| Key | Values | Edit |
| :-- | :-- | :-- |
| `theme.name` | installed packs | plain |
| `theme.persona` | `off`, `core`, `theme` | plain |
| `privacy.default_mode` | parser's set | plain |
| `privacy.identifiers` | list (personal) | Red |
| `tui.frame_rate_hz`, `tui.hide_bibliographies` | parser's range, bool | plain (B-A9-6) |
| `events.thinking_retention_days` | parser's range | plain |
| `hitl.approval_timeout_sec`, `away.approval_park_max_sec` | parser's range | plain (an unanswered card is still denied) |
| `agents.interactive`, `agents.fleet` | roles, parser's set | plain |
| `agents.enabled` | roles | Red (removing a reviewer lowers review) |
| `models.<family>.<tier>` | `ident` | plain |
| `models.catalog.<id>.*` | typed | Red |
| `routing.assignment` | `static`, `discovered` | plain |
| `routing.pool.order`, `routing.targets.<role>` | `ident` | plain (under `max_cost_class` and the caps) |
| `routing.reserve.<role>` | number | Red (a removed or lowered share is Red too) |
| `routing.single_call_harness`, `_timeout_secs`, `_parallel` | typed | ↓ plain, ↑ Red |
| `routing.emergency_endpoint`, `routing.emergency_model` | a local endpoint, `ident` | Red, only when both are set |
| `budget.council_budget_tokens`, `budget.council_budget_usd`, `budget.per_watch_max_wakes_per_day` | number | ↓ plain, ↑ Red |
| `mcp.badge_style`, `badge_mode`, `badge_ascii`, `max_packs_per_task`, `max_packs_per_session`, `command_skills` | typed | plain |
| `mcp.enabled` | bool | Red |
| `mcp.session_hooks` | bool | `false` Red; `true` terminal |
| `mcp.allow_remote` | bool | `false` plain; `true` refused |
| `retrieval.auto`, `start_passages`, `start_chars`, `turn_chars`, `use_boost`, `dispute_penalty`, `confidence_weight`, `eval_every_days` | parser's range | plain |
| `rag.max_pointer_results` | number | plain |
| `rag.exclude_untrusted_by_default` | bool | `true` plain; `false` Red |
| `projects.own_project_boost` | number | plain |
| `projects.research_sharing` | `workspace`, `project` | `project` plain; `workspace` Red |
| `memory.digest_daily` | number | plain |
| `memory.provisional`, `memory.consolidate`, `memory.consolidate_tokens` | typed | Red |
| `quota.routing`, `quota.avoid_above`, `quota.max_age_secs` | typed | plain (149 §5) |
| `learning.capture`, `max_notes`, `triggers`, `retro_min_tasks` | typed | plain (engine clamps) |
| `learning.exposure_randomization` | bool | Red |
| `history.paste_chars`, `budget_mb`, `retention_days`, `timeline` | typed | plain |
| `history.to_models` | parser's set | Red |
| `history.enabled` | bool | `false` Red; `true` terminal |
| `handling.org_domains`, `list_addresses`, `company_wide_recipients`, `internal_remotes` | personal | Red |
| `forge.review_commands`, `forge.tools.<harness>.read` | typed | Red |
| `workspace.isolated` | bool | Red |
| `research.<named Red keys of A9 row 31>` | typed | Red |
| `bridge.copilot.probed` | `probe` (runs the probe), `clear` | Red both ways, as R1 today. `probe` runs the probe; on a pass the daemon writes the fingerprint of the installed program. A typed fingerprint is refused `ratify_unsupported`, with a pointer to `probe` (§20.5, the probe). |
| every ratified key (◆, incl. `[validator]`, `seats.spread`, `routing.max_cost_class`, `harness.<cli>.quota_source`) | as R1 | Red, as R1 today |
| `exec.env.<VAR>` | `opaque` | Red; write-only (the value is never read back) |

**Not editable from the app:**
- `terminal`: `workspace.projects`, `workspace.untrusted_paths`, `workspace.name`, `agents.forbidden`, `budget.on_budget_exhausted`, `exec.env` as a table, `[[endpoints]]`, `[[hooks.*]]`, `[[handling.path]]`, `[grades]` in table form, `rag.engine`, `[federation]`, a secret value.
- `shown`: `budget.mission_budget_usd` (OD-A9-2), and every live key in a "rest" of A9's former table that is not listed above (`[council]`, `[loop]`, `[forge]`'s other keys, `[session]`, `[research]`'s other keys, `[host.models.*]`, `routing.tuning.*`, `routing.registry`, `routing.evidence_enough`), until erratum E3 names them (§20.15 item 9).
- `hidden`: a removed or ignored key. It is not drawn, except under the folded "Removed keys" line of the config.toml tab when the file still sets it.
- `inert`: `routing.enable_dynamic_scaling`, `routing.cross_provider_builder_critic`, and any other key the inventory test finds read by nothing.

Sections keep the example file's order. Rows 40 to 45 move with A9-T1's example blocks.

### 20.6 The sources made to agree

Each item states the intended truth. Slice A9-T1 builds items 1 and 3 to 7, A9-T2 builds item 2's validator half, and A9-TX0 builds item 8 (§20.16).

1. **The ratified set** is the 14 tables of `ACCESS_KEYS` plus the two keys of `PINNED_KEYS`, plus `[validator]` if OD-A9-1 is (a). Three places must agree with the code:
   - the schema's description, which today lists 6 of the 14;
   - the docs' ◆ marks: `[bridge.*]` gains them and the "Research" heading loses its ◆, because only `[search]` is pinned;
   - the example's ratified-table comments.

   A test in `cargo test -p delphi --test docs` fails when any of the three disagrees with `ACCESS_KEYS` or `PINNED_KEYS`.
2. **`[library]` and `[validator]`.**
   - **`[library]`: the code is right.** The whole table stays pinned: `private_to_models`, `pages.external`, the handover caps and the token budgets each widen reach or spend. The docs mark every `[library]` key with ◆. Un-pinning `[library.pages]` was considered and rejected, because it would widen.
   - **`[validator]`: the docs and spec 040 §15.1 are right, and the code is wrong** (OD-A9-1 (a), approved). `validator` joins `ACCESS_KEYS`.
     - **Effective policy.** `fact_mode` computes it as one function, which every reader uses:
       - `mode`: the lowest of the live value, the ceiling and the latch, then **PROMOTE as the final gate**: if the result is `ratify` and `promoted()` (§15.4) is not yes, the mode is `advisory`. This is `fact_mode::effective` as on `main`. Neither adoption nor the snapshot bypasses it.
       - `weak_sources`: the narrower of the live value and the ceiling;
       - `background`: on only when both say so;
       - sources: the ceiling's.
     - **The ceiling** is the ratified copy's `[validator]` when it has one, and otherwise the migration snapshot.
     - **The migration snapshot.** On the first start of a daemon that pins `[validator]` in a workspace whose ratified copy has none, the daemon writes the snapshot once: `local/validator.migration.json`, created exclusively and daemon-only. It holds the live `[validator]` exactly as it was then in effect: the file's values, or the defaults where the file sets none. Its hash is recorded in `ratified.lock` as `validator_migration`.
       - So nothing is suspended at the upgrade. A workspace on `off` stays `off`. Existing sources, `weak_sources` and background jobs keep working as they were.
       - The daemon emits one `validator.migrated` notice naming the values held.
     - **A later live raise** above the ceiling has no effect until it is ratified. It is reported: `config_get` gives `held_by: "migration"` or `"ratify"`, and the ratify list shows the difference as a pending item.
     - **A live lowering** below the ceiling takes effect at once (the lowering-only live rule of OD-A9-1 (a)).
     - **Adoption is explicit.** `/ratify`, or the app's ratify list under `ratify`, shows the item "adopt [validator]". The daemon never copies the block into the ratified copy by itself, and no other ratified apply carries it. Until it is adopted, `[validator]` while it equals the snapshot does not count as an unratified edit (no `ratify_pending` for other keys).
       - On adoption, the snapshot is retired, and its `ratified.lock` entry with it.
     - **Tampering.** A snapshot missing or altered while its `ratified.lock` entry stands fails safe: ceiling `off`, the narrowest `weak_sources`, no background job and no sources, with a `delphi doctor` problem. This is a confirmation under GOVERNANCE §5.13, not a defence.
     - The snapshot survives a restart, and it is re-read on every start.
3. **`harness.<cli>.command` does not exist.** Delphi starts a CLI by its name, or by `[harness.<cli>] path`.
   - `RED_TARGETS` keeps `harness.*.command` as a reserved name, so a future key of that name is Red from its first day, with a comment saying no such key exists today.
   - §19.9 item 3 reads "`path`, `env_allow` and native sandbox keys", and AC-27's harness fixture becomes `harness.<cli>.path`.
   - The app's key field suggests `harness.claude.path`.
   - Red never shrinks: nothing is removed from `RED_TARGETS`.
4. **`permissions` is not a table of `config.toml`.** `RED_TARGETS` keeps `permissions` and `permissions.**` as reserved names, with the same comment. In §19.9 item 3, "permissions" means the write scopes and tools of an agent or skill manifest, which that item already names.
5. **Keys missing from the schema, the docs or the example**, each added where it is missing:
   - `routing.checkpoint_model` (boolean, default `true`) and `routing.checkpoint_wait_sec` (seconds, default 120), from `specs/035` D-11;
   - `harness.subscription_budget_tokens`;
   - `access.role_family.<role>`, `access.primary`, `access.failover` and `access.on_weaker` (`ask`, `finish`, `never`);
   - `models.catalog.<id>.reduced` and `.lineage`;
   - `harness.<cli>.idle_secs`, which the inventory did not list; the build confirms what each file lacks.
6. **The schema's open and loose parts:**
   - `[session]`, `[relay]`, `[away]`, `[optimistic]` and `[hooks]` are typed from their parsers.
   - `search.<engine>.url` is allowed on `searxng` only, and `.cx` on `google` only.
   - `harness.<cli>.quota_source` is listed once in the docs: `gh` on copilot, `oauth` on claude, `off` on both.
   - `budget.on_budget_exhausted` takes `escalate`, the only value the engine acts on. The build checks what the parser accepts and makes the schema match the parser, never stricter.
   - The removed keys (`hosts.route_adopt`, `hosts.source_ladder`, `seats.red_team_kind`, `research.ladder`, `research.search_log`) and the ignored `tui.auto_spawn_narrator` are marked `deprecated` with "read and ignored".
   - `[tui] frame_rate_hz` gets a sentence in the docs.
7. **The example file gains commented blocks** for `[relay]`, `[hooks]`, `[away]`, `[session]`, `[optimistic]`, `[search.kagi]`, `[search.google]` and `[host.models.copilot]`, and for `connectors.<name>.calls_per_minute` and `max_result_chars`. The removed `[hosts]` keys stay out.
8. **The Settings text** stops saying the app "never changes" settings, and "Access: read-only (narrator scope)", wherever an edit exists (151 §11.3 item 2 is superseded for those rows).

### 20.7 Erratum 138b-A9-E1: an agent's staged change needs `review` and `ratify`

This records PR #1251 (slice R5-staged, open when this was written). It only narrows.

1. **§19.9 item 6 and C3 item 2.** `app.pending_ratify` of a staged change (an `sp-` id) is refused unless the calling key holds both:
   - `review`, checked by the dispatch, because the method is listed under `review`;
   - `ratify`, which the method reads again at the call (GOVERNANCE §5.7: an app approval needs a key "whose key holds the `ratify` grant").

   No grant gains a method. A held research entry (an `he-` id) still needs `review` only.
2. **The local-peer check** (§19.16 item 2) applies to `app.pending_ratify` and `app.pending_discard` of an `sp-` id, as it does to `app.ratify_*`. A refusal carries `reason: "ratify_not_local"`.
3. **Rejecting a staged change** (`app.pending_discard` of an `sp-` id) needs `review` only. It restores the ratified state, as the console's `ratify.reject` does.
4. **A staged change in Delphi's own repository** (§19.9 item 7) is refused as `ratify_core_repo`, never put on a branch, until R4 and OD-A8-1 settle the branch path.

### 20.8 Authority and threats

1. **No new authority path.**
   - The two new methods are reads under `read`. They write nothing and start nothing.
   - Every edit goes through the existing `app.ratify_preview` and `app.ratify_apply`, under `ratify`, which only `delphi app grant <name> ratify` at a terminal gives (§19.9 item 1).
   - **Said plainly:** a key holding `ratify` may now change the live keys of §20.5 too. The operator can already change those keys by editing the file, with no ratification at all. Under GOVERNANCE §5.13, the grant, the preview, the hash and Red are confirmations, not boundaries.
   - The broker boundary stays: no Delphi tool, bridge method or token reaches `app.config_get`, `app.quota_get` or `app.ratify_*` (AC-1's test, extended).
2. **Secrets and opaque values never leave the daemon** (§20.2 items 3 to 5). Every byte bound for the app is projected by the daemon before it leaves (§20.2 item 5). A9-PX0 lands this for R1's existing preview and apply before any new read is served or any R1 control is added.
   - Every value the app receives is a projection from an allowlist. Anything untyped is `opaque`.
   - The same policy covers file, effective, default, unknown, list and preview values, the reply hash and `pending`.
   - Binding hashes are keyed.
   - Byte checks of the bridge's traffic under both grants prove it (AC-34, AC-35).
3. **Red stays Red, and the list is closed.**
   - Nothing leaves `RED_TARGETS`, and every ratified key stays Red.
   - A live key is editable only if the inventory names it with an edit rule, and an unnamed transition is refused.
   - Every rule is enforced on the direct preview and apply.
   - Every app write to `config.toml` is under 058's one-writer protocol (§20.5).
4. **Personal values and operator-named segments** reach the app only under `private` (§20.2 item 4).
5. **Inert text.** A configuration value can be written by anyone who can write the file, an agent with write access to the workspace included. So every value, plan label and key name from these reads is drawn inert (§2.1 item 9) and never becomes a control or a link.
6. **What is not defended.** A process with the operator's reach can read `config.toml` itself. These reads add no reach for such a process. They exist so the operator sees the values.

### 20.9 Acceptance criteria

34. **AC-34 (the read, projected):**
    - On a fixture, `app.config_get` returns every inventory key in section order, each with its projected `value`, `in_effect`, `default`, `pending`, `class`, `edit` and `takes_effect`, and writes nothing (a byte check of the workspace and the home).
    - The fixture holds: a secret-named key; a token in a `credential`; a `command:` reference with a token in its arguments; a `base_url` with user-info, a path token and `?key=`; an `Authorization` header; an `authorization_params` value; an opaque high-entropy string under the neutral name `exec.env.FOO_CFG`, which the redactor does not know; the same under a nested `[daemon]` field; and an unknown key holding a token.
    - Under a `read`-only key and under `read`+`private`, none of their bytes appears in the bridge's traffic or the window. The test also covers `default`, `in_effect`, `unknown`, the list entries and an `app.ratify_preview` of each.
    - Changing only an opaque value leaves `reply_hash` and every `pending` unchanged. `ratified_pending` is the only signal.
35. **AC-35 (personal values):**
    - Under `read` only, every personal key, every `[[handling.path]]` field and every operator-named segment reads `withheld` (or as an ordinal), with its count, and none of its bytes crosses the bridge.
    - With `private`, they are returned after the redactor.
    - Granting or removing `private` changes the next call's answer.
36. **AC-36 (grants):**
    - `app.config_get` and `app.quota_get` are listed under `read` only, in `GRANTS` and in `app_grants.toml`.
    - A key without `read` is refused.
    - No Delphi tool, bridge method or token reaches either (AC-1 extended).
    - Neither starts a model call, a job or a process (a test with fakes that count them).
37. **AC-37 (quota):**
    - On a fixture `quota.json`, `app.quota_get` returns each carrier's windows with their age and `stale`, and `unknown` for a missing meter.
    - It returns each CLI's `quota_source` from the ratified copy, with `pending` when the file differs.
    - It returns the `[bridge.limits]` use as counts: calls and tokens for the day, and for the window with the window's end when the ledger gives them.
    - On a fixture ledger that gives day counts only, the window fields are `unavailable`, never `0`, and the reply says so.
    - A field outside 149 §3's shape is dropped.
    - No refresh, process or network call happens.
38. **AC-38 (live keys):**
    - Every row of §20.5's editable list previews with the Red flag its transition names.
    - An unnamed transition, an unlisted live key, and a key added to a fixture parser but not to the inventory are refused `ratify_unsupported` on a direct `app.ratify_preview`, with no Settings screen involved.
    - Removing a `routing.reserve.<role>` entry previews Red.
    - Every `RED_TARGETS` fixture and every ratified key still previews Red. Every ratified-key edit R1's tests cover today still previews and applies (regression).
    - A live apply changes exactly that key's line, keeps its comments, and leaves the ratified copy and `ratified.lock` byte-identical.
    - A live apply is refused `ratify_pending` while a ratified block holds an edit nobody ratified, and `ratify_stale` when `config.toml` changed between the preview and the apply.
39. **AC-39 (terminal, hidden, secret):**
    - Each `terminal` key and transition is refused `ratify_terminal`, with its line, on a direct preview and on a direct apply of a preview forged for it. That includes `budget.mission_budget_usd`, `workspace.projects`, `history.enabled = true`, `mcp.session_hooks = true` and `mcp.allow_remote = true`.
    - A secret-named key has no Apply (AC-28).
    - A `hidden` key is drawn only when set, under "Removed keys".
40. **AC-40 (layout):**
    - The tabs are §20.5's, in its order, and Settings opens on Connectors & CLIs.
    - Every row of V (§20.5) is drawn exactly once on the whole screen, and the config.toml tab follows the example's section order.
    - An unset `hidden` or `inert` key is not drawn.
    - A filter hit for a row in another tab is a pointer, not a row.
    - Against a daemon without `app.config_get` or `app.quota_get`, the P8 and C1 rows (tiers, pace, token use, the Council ceiling, proposals, Appearance, reduce motion) are still drawn, with the one "not served" line and no zero.
    - The layout is steady while loading (AC-18), nothing moves under reduce motion, and every string passes the inert fixtures.
41. **AC-41 (meters in the app):**
    - Routing & Quotas draws each carrier's windows with "about", the age, `stale` and `unknown`, and Claude's stream meter labelled "from last run".
    - It draws each `quota_source` row with its value and a Red edit.
    - It draws the `[bridge.limits]` use against its caps.
42. **AC-42 (the sources agree):**
    - The docs test of §20.6 item 1 passes, and fails on a fixture that drops a table from the schema's description.
    - The inventory agrees with the parsers in both directions:
      - a test fails when a key the parsers accept (each `deny_unknown_fields` struct's field names, and every raw key read through `raw_key`) is missing from `INVENTORY`;
      - a test fails when an `INVENTORY` entry is set to a non-default value in a fixture and the loaded configuration does not change (the entry should be `inert`).
    - Each direction is shown failing on a fixture.
    - The schema, the docs and the example are checked against `INVENTORY`.
    - The removed keys are `deprecated`, and AC-27's fixture is `harness.<cli>.path`.
43. **AC-43 (validator):**
    - On a workspace whose ratified copy predates the pin and whose file sets `mode = "off"`, the upgrade writes the snapshot, and `mode` stays `off` across a restart.
    - A later live raise to `advisory` does not take effect, before or after a restart, and is reported as `held_by: "migration"`.
    - With `weak_sources`, `background = true` and two sources set before the upgrade, all three keep working afterwards. A source added afterwards is not used until adopted or ratified.
    - Adoption writes the ratified copy and retires the snapshot. No other apply carries `[validator]`.
    - A deleted snapshot fails safe to `off`.
    - A live lowering takes effect at once.
    - With the ceiling, the live value and the latch all at `ratify`: if the PROMOTE file is missing, the effective mode is `advisory`. If PROMOTE is withdrawn after adoption, the mode is `advisory` at the next read and after a restart. A restored PROMOTE returns it to `ratify` with no new ratification. `in_effect` and `held_by: "promote"` report it.
    - `in_effect` equals `fact_mode`'s effective value in every case.
44. **AC-44 (erratum §20.7):**
    - `app.pending_ratify` of an `sp-` id is refused with `review` alone and with `ratify` alone.
    - It is refused from a connection that is not local, with `ratify_not_local`.
    - `app.pending_discard` of an `sp-` id needs `review` only.
    - These are #1251's tests, cited here, not new work.
45. **AC-45 (one writer):**
    - An app `setting` apply, for a ratified key and for a live key, takes both registry locks before the ratify lock (shown with a held lock: the apply waits, then fails after `LOCK_WAIT`), and is refused `ratify_busy` while `relink.journal.json` exists.
    - A relink in flight together with an app apply loses neither change.
    - Two sessions pinned to different projects keep their pins and markers byte-identical across an app apply.
    - After an app workspace switch, a stale preview is refused `ratify_stale`, and the stale rows are discarded.
    - Fault injection at each of the following points: after the journal, after `config.toml`, after the ratified copy, after `ratified.lock`, and before the journal's removal. Each point is tested both with an error and with a process kill followed by a restart. In every case the three files are byte-equal as a set to "before" or to "after", never a mix. A reply of refusal means "before", and `applied` means "after", which is verified and durable. This includes the rollback exception above, whose refusal is "before" with a fence raised.
    - **Fault injection after the journal's unlink and before the fsync of `local/`**, in both the commit and the rollback, through the recording shim (the fsync returns `EIO`; a "power loss" drops every directory operation that was not fsynced, so the journal reappears):
      - commit, the fsync fails once: the retry succeeds and the reply is `applied`;
      - commit, the fsync keeps failing but publishing the record again succeeds: the shim shows the record's create, fsync and `local/` fsync **before any restore**, the files return to "before", and the reply is `ratify_commit_failed`;
      - commit, publishing the record again also fails: the reply is `ratify_indeterminate`, never a refusal; the next app write is refused `ratify_busy`; when the shim is healed, exactly one `ratify.resolved` arrives with the outcome the files show, and the fence lifts;
      - rollback, the fsync fails: the reply is the original refusal, the files are "before", app writes are fenced until the background fsync succeeds;
      - each of those runs again with a power loss in place of a healed shim: on restart, the files are byte-equal as a set to "before" or "after", the notice names which, and a reply of `applied` or of a refusal is never contradicted by what is on disk;
      - after the journal reappears from a power loss, a CLI `delphi bridge setup` that wrote `config.toml` before the restart: recovery restores nothing, keeps the journal, and raises the doctor problem. The CLI's bytes are unchanged.
      - **a failed republication that leaves the journal visible:** the rename succeeds and the fsync of `local/` returns `EIO`. The reply is `ratify_indeterminate`. With the shim healed:
        - the next retry rolls back, and the outcome is `not_applied`, never `applied`;
        - the shim shows the fsync of the journal and of `local/` before the first restore;
        - no journal or `.tmp` is visible afterwards, and `local/` was fsynced last.

        With a power loss instead, either the journal survives (recovery decides, from the files) or it doesn't (the files are "after" and no journal exists), and the notice names which;
      - a retry in `commit_unsynced` whose files have been changed to "other": nothing is restored, and the doctor problem is `RatifyJournal`'s;
      - a republication whose rename fails: no journal is visible, and the next retry tries the fsync again, before anything else.
    - Through a recording filesystem shim, the commit's operations come in exactly this order:
      1. create `journal.tmp`, fsync it, rename it, fsync `local/`;
      2. for each file: write the temporary file, fsync, rename, fsync the directory;
      3. unlink the journal, fsync `local/`;
      4. the reply.

      The rollback's operations come in this order: the file restores, the journal unlink, the fsync of `local/`, the reply. No data write comes before the first fsync of `local/`. No `applied` and no refusal comes before the last. **The one exception** is a rollback whose final fsync of `local/` fails:
      - its refusal is sent with every file already "before" and fsynced;
      - app writes stay fenced `ratify_busy` until a later fsync of `local/` returns;
      - the shim shows that the fence was raised before the reply.
    - A restore that is made to fail gives `ratify_rollback_failed`, keeps the journal, and refuses the next app write `ratify_busy`. The next start restores, and `ratify.recovered` is emitted.
    - An audit table in the slice's pull request lists every writer of `config.toml` and of the ratified copy (`host_rpc` `/mcp`, `update`, `delphi bridge setup`, `delphi ratify`, `delphi project register` and `relink`, `delphi hook on` and `off` (`host_hooks::set_switch`, which must go through `registry_lock::write_config`), A9-PB0). For each, a test shows it takes both registry locks before the ratify lock and honours `ratify.commit.json`.
    - **`RatifyJournal` (OD-A9-12).** A kept journal is listed by `delphi doctor`. In `doctor --fix`, the default choice leaves the CLI's bytes unchanged, discards the journal and lifts the fence. Choosing a restore returns the files to "before", byte-equal as a set. Between the showing and the choice, a target is changed, then (in another run) the journal is settled by the daemon. Each time, nothing is restored or discarded, the remedy shows the new states, and it asks again (or says "already settled"). A choice made against unchanged states acts once.

      **A fault test of the default choice.** Through the recording shim, the operator keeps the current files:
      - **the fsync after the journal's unlink returns `EIO`:**
        - the remedy says "kept; Delphi is finishing it", and an app write is refused `ratify_busy`;
        - with the shim healed, the daemon's retry fsyncs `local/`, removes `ratify.keep.json`, and fsyncs again, in that order;
        - exactly one `ratify.resolved {outcome: "kept"}` is emitted, and the fence lifts;
        - every target is byte-equal to what the operator confirmed, and the shim records no restore.
      - **a power loss instead of a healed shim:**
        - the journal and `ratify.keep.json` both reappear;
        - at start, the binding holds, so the journal is removed without asking, and nothing is restored;
        - the same test with one target changed before the power loss: the binding fails, nothing is removed or restored, and `RatifyJournal` asks again, showing the new states.
      - **the keep record can't be made durable** (its rename or fsync fails): the journal is untouched, no file changes, and the remedy says "not yet durable; nothing was changed".
      - **the fsync after the keep record's unlink fails:**
        - neither `ratify.keep.json` nor the journal is visible, and the phase is `keep_current_final_unlink`;
        - an app write is refused `ratify_busy`;
        - the shim shows the daemon retrying only the fsync of `local/`, every 5 s; with the shim healed, exactly one `ratify.resolved {outcome: "kept"}` is emitted, and the fence lifts;
        - with a power loss instead, `ratify.keep.json` reappears at start and the `keep_current_unsynced` retry settles it without asking;
        - in every case, nothing is restored.
46. **AC-46 (keyed hashes):** two daemons on one fixture return different preview binding hashes, and the reply hash is the same for two fixtures that differ only in an opaque value.
47. **AC-47 (no C1 route):** `settings` lists no method that writes `config.toml` (`GRANTS` and `app_grants.toml`).
48. **AC-48 (A9-TX0):**
    - `Settings.tsx` contains none of these strings: "never changes them", "read-only (narrator scope)", the `max_cost_class ◆` row of `ROUTING`, or any `keychain:` or `quota_source:` text in the static Connectors notes. A test reads the rendered screen.
    - The new strings pass the inert fixtures.
    - The layout is steady while loading (AC-18).
    - The diff touches no file outside `app/src/screens/Settings.tsx` and `app/test/`.
49. **AC-49 (A9-RW0):**
    - Each new row renders, sends exactly its target and one of its listed values, and shows the daemon's projected Red diff whole (§20.2 item 5), beside the field's own "you typed" text, with Apply guarded for 500 ms (AC-27, app side).
    - `Propose Ratified Changes` is enabled only with `ratify` held and `ratify_preview.projected` advertised. Otherwise it shows the same-size notice (H3).
    - A secret-named target typed in the free-form field gets no Preview (AC-28).
    - A `ratify_unsupported` refusal is shown in words.
    - The app sends no field beyond `{kind, target, proposed}` and `{preview_id, hash}`.
    - `app_grants.toml` and `app_keys.rs` are unchanged.
50. **AC-50 (A9-PX0, the bytes at the bridge):**
    - The fixture's `[exec]` block holds `env.ZQ = "<canary>"`. The canary is a 40-character random string that no redactor pattern matches. Every frame the bridge passes to the window is captured, under `read+ratify` and under `read+private+ratify`.
    - None of the following appears in any captured frame: the canary, its hex form, its base64 form, its unkeyed BLAKE3, or any 8-character substring of it. The frames checked are:
      - a preview of a harmless edit to another key in `[exec]`;
      - a preview whose edit fails to parse on the line beside the canary;
      - a refused apply;
      - an apply whose reload fails, so that it returns a warning;
      - the notices after that apply;
      - the `pending` row;
      - `reply_hash`.
    - No reply carries the proposed value as typed (fixture: a typed value that differs from its projection).
    - No error carries the parser's text.
    - A credential-shaped value under a neutral name gets no Apply and is not repeated.
    - R1's existing tests (AC-27, AC-28) pass against the projected diff.
    - Against a fake daemon whose `hello` lists `app.ratify_preview` but not `ratify_preview.projected`, none of the following produces an `app.ratify_preview` frame at the daemon: a named row, `RatifySettings` or the free-form field (bridge test, `seen` frames). The app instead shows H3's notice, and a `file` preview still goes through. With the feature listed, the same three paths send exactly one frame each.
51. **AC-51 (parity and the probe):**
    - A test runs the base's acceptance rule over the inventory and fails on any key that is accepted there and neither editable, flow-backed nor in `PARITY_EXCEPTIONS`. It also fails on any key whose A9 transition is narrower than the base without being listed.
    - A probe on a stub Copilot runs `harness_single::probe` with the production launch recipe. The test asserts all of the following: three calls through the bridge, the copilot package cache, the token present only in the child's environment, and the model chosen by `copilot_probe_model`'s rule. Only then does it write exactly the stub program's fingerprint, and Copilot becomes eligible after the commit. A stub that fails any one of the three checks writes nothing. The CLI and the daemon give the same verdict on the same `ProbeReport`.
    - A failed probe writes nothing.
    - A typed fingerprint is refused.
    - A relink that lands while the probe runs keeps its change.
    - `clear` makes Copilot ineligible.
    - A `clear` committed while a probe runs: when the probe passes, `probed` stays unset and the notice is `probe.superseded`. The same holds for a CLI `delphi bridge setup copilot` run while the probe runs (its fingerprint stays), for a second app probe (only the second one can commit), and for a credential change or a program replaced on disk (`probe.inputs_changed`).
    - **The same value from another writer.** A CLI `delphi bridge setup copilot` runs while an app probe runs on the same program, credential and model, and commits **the same fingerprint the app probe computes**. The app probe's notice is `probe.superseded`. `probe.generation` has moved, and `probed` is byte-equal to the CLI's write: the app wrote nothing. The same holds for an app `clear` while `probed` is already unset, and for a `delphi ratify` that rewrites `[bridge.copilot]` unchanged.
    - **A byte-identical Copilot update.** During an app probe, a CLI `delphi bridge setup copilot` produces text byte-equal to `config.toml`, so `update_config` takes its skip branch and writes nothing. `probe.generation` has still advanced, durably, and the probe ends in `probe.superseded`. `config.toml` is byte-identical, and its identity is unchanged.
    - **An unrelated no-op.** During an app probe, an `other` operation whose text equals the file's (for example, `theme.name` set to its current value) writes nothing. `probe.generation` and the recorded identity are unchanged, the ticket stays valid, and the probe commits (`probe.applied`).
    - Every writer in AC-45's audit table that writes `[bridge.copilot]` advances `probe.generation` before its config write. A kill between the two writes leaves the generation advanced and the probe superseded.
    - An unrelated edit (`theme.name`, another key of `[bridge]`) committed during the probe doesn't stop it.
    - No reply or notice says `applied` before the commit point.
    - An unratified edit to the ratified blocks lands while a probe runs. The probe passes, and the notice is exactly `probe.failed {reason: "ratify_pending"}`; `probed` is unchanged. With the edit already present, the probe is refused `ratify_pending` at acceptance, and the stub sees no call.
    - **A pre-V4 CLI fixture.** The CLI built at the base commit of A9-PB0 runs `delphi bridge setup copilot` during an app probe and writes the same fingerprint. Each of the following ends in `probe.superseded`, with `probed` byte-equal to the old CLI's write:
      - the probe commits next;
      - an app edit to `theme.name` commits before the probe;
      - the old CLI writes in place, not by rename.

      A hand edit in an editor during a probe also gives `probe.superseded`. With no unaware writer, an unrelated aware edit still lets the probe commit (OD-A9-10).
    - **The audit check:** a test fails if any code path other than `registry_lock::write_config` writes the live workspace's `config.toml` (a grep fence over the writers in AC-45's table). Writes to throwaway copies are exempt: `train_arms.rs`, `run_granted.rs`, `train_judge.rs` and `train_run.rs`, which rewrite a copied config in a scratch home.
    - **The first probe.** No `local/probe.generation` exists, and no writer runs between acceptance and commit. The probe passes, and the notice is `probe.applied`. Afterwards, `probe.generation` reads `{1, the identity of the config.toml that the probe's commit wrote}`.
    - **An editor's change before acceptance.** `config.toml` was changed by hand before the probe, so the stored `config_identity` no longer matches. The probe is accepted, the counter is advanced once at reconcile and once at acceptance, and the probe commits (`probe.applied`). A hand edit after acceptance still gives `probe.superseded`.
    - The baseline's record fails to write (a fault in the shim): the probe is refused `probe_generation_unwritable`, and the stub sees no call.

### 20.10 Slices and effort

Ordered so that the reads come first and the writes after. A slice that adds a method to a grant changes `crates/delphi/tests/app_grants.toml`, a gate path. It carries that file with its code and **merges at the operator's terminal** (E2 item 1). A9-CR1 and A9-QM1 may share one pull request (same spec, two slices).

| Slice | Criteria closed | Files | Lines (est.) | Hours | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A9-S0 | (this section, E2) | this file, `compiled/`, tracker; the pinned prototype committed | (docs) | — | none | E2's approval |
| **A9-W0 (new)** | AC-45, AC-52 to AC-57 (E4, §20.17) | `app_ratify.rs` (`write_locked` through `registry_lock`, the commit journal, rollback, the indeterminate state, the background settlement, the "after" hashes, `ratify_busy`, the phase, verified settling, republication by rename, the keep_current_unsynced phase and ratify.keep.json, the `keep_current_final_unlink` phase), `ratify.rs` (`apply_locked` returns its errors), `boot.rs` (recovery at start), the other writers' journal check, `host_hooks.rs` (`set_switch` through `registry_lock::write_config`), `doctor.rs` (`RatifyJournal`), `app_staged.rs` (its reload through `reload_committed`), `service.rs` (the reloads through `reload_committed`, the outcome outbox), `app_requests.rs` (the indeterminate request's audit state), `app/src/screens/Ratify.tsx` ("Not settled yet"), fault tests | 220-320 | 15-18.5 | A9-S0 | a `red-team` read (it changes R1 as built); E4's own cross-family `red-team` read (§20.17) |
| **A9-PX0 (new)** | AC-50, AC-27 (wording) | `app_ratify.rs` (`preview_setting`, the apply reply, the error, warning and notice templates), `settings_class.rs` (the projection core: the classes of §20.2 item 3 for the ratified blocks and `exec.env`), `app_keys.rs` (`FEATURES`: `ratify_preview.projected`), `service.rs` (notices), `app/src-tauri/src/bridge.rs` (`ratify_call`'s fence), `app/src-tauri/src/client.rs` (`FEATURES` gains `ratify_preview.projected`, so the feature reaches the window; the builder's code check of 2026-12-16), `app/src/ratify.ts` and `app/src/screens/Ratify.tsx` (the gate, "you typed"), tests at the bridge | 260-360 | 7-10 | A9-S0 | a `red-team` read, shared with A9-W0 (both change R1 as built) |
| **A9-TX0 (new)** | AC-48 | `app/src/screens/Settings.tsx` (strings and doc comments), `app/test/` | 30-60 | 1-2 | none | E2's approval |
| **A9-RW0 (new)** | AC-49 | `app/src/ratify.ts`, `app/src/screens/Ratify.tsx`, `Settings.tsx`, `app/test/` | 120-180 | 4-6 | A9-W0, A9-PX0 | none |
| **A9-PB0 (new)** | AC-51 (the probe) | `harness_single.rs` (`ProbeReport::verdict`), `crates/delphi/src/bridge_cmd.rs` (calls the shared verdict; advances the probe generation), `local/probe.generation` (the generation), `app_ratify.rs` (the `probe` and `clear` values, the ticket, the commit checks, the baseline at acceptance, `accepted`), `service.rs` (the probe's notices), `Settings.tsx` (the row), `registry_lock.rs` (`write_config` records the config's identity; `update_config` takes the operation's intent), the pre-V4 CLI fixture and the grep fence, tests on a stub Copilot | 240-340 | 11-14 | A9-W0, A9-PX0 | a `red-team` read (the app spends plan requests) |
| A9-T1 | AC-42, AC-51 (parity), `PARITY_EXCEPTIONS` | `schemas/config.schema.json`, `docs/reference/config.md`, `crates/delphi/config.example.toml`, `crates/delphi/tests/docs.rs`, `app_ratify.rs` (comments only), `app/src/screens/Ratify.tsx` (placeholder), `settings_class.rs` (`INVENTORY`, `raw_key`), the two-direction tests | 350-450 | 8-11 | A9-S0 | none |
| A9-T2 | AC-43 | `lock.rs`, `boot.rs`, `fact_mode.rs` (the effective function, the snapshot, adoption, fail-safe), `ratify.rs` (the adopt item), tests | 220-300 | 8-12 | A9-T1 | the `red-team` read |
| A9-CR1 | AC-34, AC-35, AC-36, AC-46 | `service.rs` (`app.config_get`), `settings_class.rs` (extends A9-PX0's projection core to every key, and adds the operator-named segments), `app_keys.rs`, **`app_grants.toml`**, `app/src-tauri/src/client.rs`, `bridge.rs`, tests | 520-640 | 12-16 | A9-T1, A9-PX0 | **gate file: terminal merge**; the `red-team` read |
| A9-QM1 | AC-36 (quota), AC-37 | `service.rs` (`app.quota_get`), `quota.rs` (read-only accessor), `job_admission.rs` (ledger counts), `app_keys.rs`, **`app_grants.toml`**, `client.rs`, `bridge.rs`, tests | 240-320 | 7-9 | A9-S0, A9-PX0 | **gate file: terminal merge** |
| A9-LW1 | AC-38, AC-39, AC-47 | `app_ratify.rs` (`setting_target` against `INVENTORY`, the transitions, the direct refusals), `settings_class.rs`, tests | 340-430 | 10-13 | A9-CR1, A9-W0, A9-PX0 | the `red-team` read |
| A9-CR2 | AC-40 | `app/src/screens/Settings.tsx` (the five tabs, the visible rows V, the pointer filter, the old-daemon fallback), `app/src/screens/SettingsSection.tsx` (new row component), `app/src/config.ts` (new), `Ratify.tsx`, A3's TOML view and A6's rows (§20.16), `app/test/` | 420-520 | 13-17 | A9-CR1 | none |
| A9-LW2 | AC-38 (view), AC-39 (view) | `Settings.tsx`, `Ratify.tsx`, `SettingsSection.tsx` (write-only entry for opaque values, A2's connector rows, A6's edit controls), `app/test/` | 220-300 | 6-8 | A9-LW1, A9-CR2 | none |
| A9-QM2 | AC-41 | `Settings.tsx` (Routing & Quotas), `app/src/quota.ts` (new; "window unavailable"), `app/test/` | 210-280 | 5-8 | A9-QM1, A9-CR2 | none |
| | **Total** | | | **107-144.5, plus about 1 h for each of 5 `red-team` reads (A9-PX0 and A9-W0 shared, A9-PB0, A9-T2, A9-CR1, A9-LW1)** | | |

A9-PX0 and A9-W0 fix R1 as built. Each merges once it is built and read, ahead of every slice that depends on it, and they share one `red-team` read. Neither that order nor A9-TX0's independence waives E2's approval.

Erratum §20.7 needs no slice: R5-staged (#1251) builds it.

If the bridge needs a new window command for these reads, it is listed in `egress::APP_COMMANDS`. A change to `app/src-tauri/capabilities/**` is a gate path and moves that slice to a terminal merge.

### 20.11 Options considered

| Option | What it is | Why not |
| :-- | :-- | :-- |
| **Pin the eight rows** (add them to `PINNED_KEYS`) so the existing `setting` kind takes them | no change to `setting_target` | every terminal edit of `theme.name` would then wait for `/ratify`: it narrows the terminal to widen the app |
| **A new `config` grant** for the read | the read under a grant of its own | `read` already shows the daemon's state; the personal class is held back by `private`; a grant every key must be given adds a step and no protection (120 §5: a grant only where one is needed) |
| **The read under `private`** | every value needs `private` | a key paired by code would see no setting at all; only the personal class needs it |
| **Live keys under C1's `settings` grant** | non-Red live keys without `ratify` | C1 is not built, and two write paths for one file double the tests; left open as OD-A9-3 |
| **The raw `config.toml` in the TOML view** | the file's bytes, with comments | secrets and personal values would cross the bridge; the masked view is built from the rows |
| **Simpler alternative: show values only** | B1 and B3 only, no live-key writes | considered and kept as the first half (A9-CR1, A9-QM1, A9-CR2, A9-QM2 stand alone). Rejected as the whole answer: the operator's words of 2026-12-13 (§19, item 1) ask for Settings to be edited in place, and the eight rows would stay "set at a terminal" |

### 20.12 Decisions for the operator

| OD | Question | Answer | Blocks |
| :-- | :-- | :-- | :-- |
| OD-A9-1 | `[validator]` pinned? | (a), decided; E2 adds the migration snapshot and explicit adoption | A9-T2 |
| OD-A9-2 | `mission_budget_usd` from the app? | shown only, decided; a direct preview is refused | none |
| OD-A9-3 | plain keys under C1's `settings`? | not now, decided; no C1 write route (AC-47) | none |
| OD-A9-4 | `workspace.projects` from the app? | (a), decided under the operator's words of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): terminal-only now (`delphi project register`, `delphi project relink`), which loses nothing against `main`. (b), a guarded `app.project_register` through `register_project`'s locks, marker and journal, is the follow-up for more capability, under its own amendment with its own red-team read | none |
| OD-A9-5 | the projected diff as AC-27's "whole diff"? | yes, decided under the operator's words of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): every changed key still shows, and only the context lines are dropped (§20.2 item 5) | A9-PX0 |
| OD-A9-6 | a typed `bridge.copilot.probed` fingerprint from the app? | refused, decided under the same words: the one-click `probe` takes its place, with the same effect (§20.5, the probe) | A9-PB0 |
| OD-A9-7 | which previews the `ratify_preview.projected` fence covers? | `setting` previews only, decided under the operator's words of 2026-12-16 ("choose the lower friction / higher capability options for any outstanding choices"): a `file` preview carries no `config.toml`, and fencing it would take away something that works on today's daemons | A9-PX0 |
| OD-A9-8 | a new app with a pre-PX0 daemon? | R1's existing H3 update notice, not a raw preview, decided under the same words: the default `delphi update` path keeps the app and the daemon level, so it adds no step | A9-PX0 |
| OD-A9-9 | a second probe while one runs? | the newer probe supersedes the older, decided under the same words, rather than a `ratify_busy` refusal: the latest click wins | A9-PB0 |
| OD-A9-10 | an unrelated edit during a probe? | it does not stop the probe's commit, decided under the same words; only a change to `probed`, `credential` or the program does | A9-PB0 |
| OD-A9-11 | the probe's token? | resolved by the daemon from the existing `[bridge.copilot] credential` reference, decided under the same words, so no secret is typed in the app | A9-PB0 |
| OD-A9-12 | a kept journal that matches neither "before" nor "after"? | the operator's decision of 2026-12-16, under the words "lower friction / higher capability": a `delphi doctor --fix` remedy, `RatifyJournal`, at the terminal; its default keeps the current files and discards the journal (§20.5, start-up recovery); the choice is bound to the states shown and checked again under the writer locks (E2 v5) | A9-W0 |

### 20.13 Build-time checks and what is not verified

- **B-A9-1 (A9-CR1, A9-LW1):** which live keys the daemon reloads on a config change and which it reads only at start (`boot.rs`). The inventory's `takes_effect` comes from what the code does. A key read only at start says so in the preview. No key is made to reload in this amendment.
- **B-A9-2 (A9-CR1):** whether `secrets.redact` masks a `keychain:` or `command:` reference value. §20.2's projections do not rely on it: a reference is cut to its scheme before any masking.
- **B-A9-3 (A9-T1):** what the parsers accept for `budget.on_budget_exhausted` and for the open sections, so that the schema and `INVENTORY` match the parser and are never stricter.
- **B-A9-4 (A9-QM1):** the ledger's record shape for per-window counts (`job_admission.rs`). If it cannot give them without a scan over a size limit, the read returns the day's counts, with the window fields `unavailable` (never `0`), and says so (AC-37).
- **B-A9-5 (A9-T1):** the key lists of `[council]`, `[loop]`, `[forge]`, `[session]`, `[research]`, `[events]`, `[tui]`, `[budget]`, `[workspace]`, `[privacy]`, `[away]` and `[optimistic]`, which are read outside `Config`. Each reader moves to `raw_key` so the inventory sees it.
- **B-A9-6 (A9-T1):** whether any code reads `[tui]` and `[events]`. A key that is not read is `inert`.
- **B-A9-7 (A9-T2):** that `ratified.lock` accepts the `validator_migration` entry and that older readers ignore it.
- **B-A9-8 (A9-W0, exit criterion):** every other writer of `config.toml` and of the ratified copy is on `update_config` and the lock order, and honours both journals. This is shown by AC-45's audit table and tests, and A9-W0 does not merge without them.
- **Not verified:**
  - The inventory's per-key defaults marked "code default" were not looked up.
  - The `[relay]`, `[optimistic]` and `[session]` key lists come from the docs and a partial read of `relay/cli.rs` and `boot.rs`; A9-T1 reads the parsers in full.
  - Nothing here was run.
  - PR #1251 was open, not merged, when §20.7 was written.

### 20.14 Review
- Red-team read (cross-family, 2026-12-16): hold all eight slices; P0, P1-a, P1-b, P1-c, P2. Each is answered by erratum E2 (§20.15). E2 itself is unreviewed: its re-read is owed before A9-W0, A9-T2, A9-CR1 and A9-LW1 (§20.10). No read is cited in `reviewed_by`.
- Erratum E4 (§20.17, approved 2026-12-18): the cross-family `red-team` (gpt-6.2-sol) read #1298 over seven rounds; each HOLD was adopted by the orchestrator and applied as text, and the read of `f50cf20b5` returned CLEAR. The operator approved it: "approve 138b-A9-E4". No read is cited in `reviewed_by`.

### 20.15 Erratum 138b-A9-E2 (approved, 2026-12-16): the red-team read, answered
It keeps OD-A9-1 (a), OD-A9-2 shown only and OD-A9-3 not now, and applies the operator's words of 2026-12-16. Against `main` it removes nothing: every key the app can edit on `main` stays editable, and the default pairing (`read`, `request`, plus the `private` offer) needs no new step.
1. P0 → §20.2 items 2 to 6, §20.8 item 2, AC-34, AC-35, AC-46.
2. P1-a → §20.5 (the one writer, project paths terminal-only, ratify kept apart from pins and markers), slice A9-W0, AC-45, OD-A9-4.
3. P1-b → §20.5 (the inventory, the edit rules, the editable list, direct enforcement), AC-38, AC-39, AC-47.
4. Narrowing transitions are plain and widening ones Red, so an edit that can only lower reach or spend adds no confirmation.
5. P1-c → §20.6 item 2 (the snapshot, adoption, report, fail-safe), `in_effect` from the merged policy (§20.2 item 2), AC-43.
6. P2, inventory → `settings_class::INVENTORY`, backed by the parsers; AC-42 in both directions.
7. P2, quota → `unavailable`, never zero (§20.4, AC-37).
8. P2, layout → §20.5's written layout governs (the tabs, V, the "exactly once" rule, the filter, the fallback; AC-40). A9-S0 commits the reworked prototype at `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html` as blob `48ab5c973a6a1041773e0e891e0dca4a2b10196a`, replacing the #1188 blob `0bc5290f`. From that commit on, it is the pin for what §20.5 leaves open. A build that differs from §20.5 fails AC-40 whichever blob is present.
9. Every live key left `shown` is named by erratum E3, drafted from A9-T1's inventory before A9-LW1 widens the list. That is the higher-capability choice, and it adds no step on the default path.
10. E2 v2 (the cross-family read of #1271 at f6436290):
    - P0 → §20.2 item 5, AC-27's wording, AC-49, AC-50, A9-PX0;
    - P1 (`probed`) → §20.5 (the probe, parity), AC-51, A9-PB0, A9-T1;
    - P1 (recovery) → §20.5 (the commit), AC-45, B-A9-8, A9-W0;
    - P1 (PROMOTE) → §20.6 item 2, AC-43;
    - P2 → §20.16 A9-TX0, the note after the table.
11. E2 v3 (the red-team's read at 253dc4f4):
    - P0 → §20.2 item 5 (the fence), AC-49, AC-50, A9-PX0;
    - P1 (the probe) → §20.5 (the probe), AC-51, A9-PB0;
    - P1 (supersession) → §20.5 (the ticket), AC-51;
    - P1 (durability) → §20.5 (the commit), AC-45, A9-W0;
    - P2 → §20.2 item 2.
12. E2 v4 (the red-team's read at 52a0ddbf):
    - P1 (the unlink's fsync) → §20.5 (commit step 3, the rollback, start-up recovery), AC-45, A9-W0;
    - P1 (same-value writes) → §20.5 (the probe generation), AC-51, A9-PB0;
    - P2 → §20.5 (`probe.failed {reason}`), AC-51.
13. E2 v5 (the red-team's read at b2815886):
    - P1 (the retries) → §20.5 (commit steps 1 to 3, the phase, settling, the leftover `.tmp`), AC-45, A9-W0;
    - P1 (older writers) → §20.5 (`config_identity`, the release condition), AC-51, A9-PB0;
    - P2 → AC-45 (the exception);
    - OD-A9-12 → §20.5 (`RatifyJournal`, bound), AC-45.
14. E2 v6 (the red-team's read at ed1ae46c):
    - P1 (keep current) → §20.5 (`RatifyJournal`, `keep_current_unsynced`, `ratify.keep.json`, start-up recovery), AC-45, A9-W0;
    - P1 (the first probe) → §20.5 (the baseline at acceptance, the ticket), AC-51, A9-PB0.
15. The red-team's read at db48651b (direct fixes, the builder's wording):
    - P1 (the keep retry's final unlink) → §20.5 (`keep_current_final_unlink`, `RatifyJournal`), AC-45, A9-W0;
    - P1 (same-value Copilot operations) → §20.5 (the operation's intent), AC-51, A9-PB0.

### 20.16 The settings inventory's gaps A1 to A6, as A9 slices (part of erratum E2)
The operator's settings inventory of 2026-12-15 (a review note, not in the repository) listed six app gaps, A1 to A6. It gave them no slice IDs. Their authority is 138b §19.9 item 2 (R2, built), and their layout and rows are §20.5's. Each is now a slice of A9 or part of one. Nothing here adds a method, a grant or a daemon read.

| Gap | What it is | A9 slice | Why there |
| :-- | :-- | :-- | :-- |
| A4 | The Settings text contradicts §19.9: the `max_cost_class ◆ … config.toml, then /ratify` row, "The app shows settings and never changes them", "Access: read-only (narrator scope)", and the Connectors notes that name credential references and `quota_source` values the app was not served | **A9-TX0** (new) | text only; its authority, §19.9 item 2, is approved; it depends on no other slice |
| A1 | Named rows for `harness.claude.quota_source` (`oauth`, `off`) and `harness.copilot.quota_source` (`gh`, `off`) in Connectors & CLIs, in the tab §20.5 places them | **A9-RW0** (new) | ratified keys R1 already previews; the row carries 149 §4 item 2's sentence (§20.4 item 3). A9-QM2 later puts the value and the meter beside it |
| A3 (button) | `Propose Ratified Changes (◆)` opens the existing preview flow instead of `Not live yet`, enabled only with `ratify` held and `ratify_preview.projected` advertised | **A9-RW0** | the methods exist |
| A5 | Named rows for `bridge.limits.daily_calls`, `bridge.limits.daily_tokens` and `bridge.jobs.pages` in Routing & Quotas, in the tab §20.5 places them | **A9-RW0** | ratified; the ledger's use beside them is A9-QM2 |
| A3 (TOML view) | the masked TOML view of the config.toml tab | **A9-CR2** | needs `app.config_get` (§20.2 item 6) |
| A2 | `connectors.<name>.*` field rows | **A9-LW2** | `account` and `identity` are personal, and the connector name is an operator-named segment (§20.2 item 4). The rows are drawn from A9-CR1's connector list, so the operator picks a connector instead of typing its name |
| A6 | rows for every other ratified key the inventory names (`exec.*`, `update.*`, `daemon.*`, `search.*`, `library.*`, `grades.*`, `access.*`, `auth.*` except secrets, `harness.*`, `relay.*`) | **A9-CR2** (drawn) and **A9-LW2** (edit controls) | the layout question is answered: the pinned prototype and §20.5's visible-row set place every row once |

**A9-TX0 in detail.**
- In `app/src/screens/Settings.tsx`:
  - remove the `max_cost_class ◆` row from the `ROUTING` list (its own row edits it, R2);
  - reword the footer to "◆ keys change here through a Red preview when this key holds `ratify`; other keys are set in config.toml";
  - reword the Access fact to "set by this key's grants (`delphi app grant`)";
  - drop the credential references and `quota_source` values from the static Connectors notes. The capability columns stay.
- Update the file's doc comments that cite 151 §11.3 item 2 to cite §19.9 item 2.
- This builds §20.6 item 8 for these strings. A9-T1 no longer carries item 8.
- It changes no behaviour, no method, no grant and no gate path. It depends on no other A9 slice, because the base already renders `RatifySettings` (`Settings.tsx` 194–201), so it may merge first. Like every A9 slice, it waits for E2's approval (A9-S0).

**A9-RW0 in detail.**
- In `app/src/ratify.ts`, add to `RATIFY_ROWS`:
  - A1's two targets, each offered with its two values only;
  - A5's three targets, numbers for the limits, and `auto`, `manual` or `off` for `bridge.jobs.pages`.
- In `app/src/screens/Ratify.tsx`, group the rows per tab, as the prototype does.
- In `Settings.tsx`, A3's button opens `RatifySettings`.
- The app sends only `{kind: "setting", target, proposed}` and `{preview_id, hash}`. It does not pre-judge Red: every preview shows the daemon's Red, and Apply is guarded for 500 ms and offered only when `apply` is true.
- No row shows a current value before A9-CR1. Each says "current value in the preview".
- It depends on A9-W0 and A9-PX0:
  - on A9-W0, so that the new named routes into R1's apply go through the one writer;
  - on A9-PX0, so that no new row draws R1's preview until the preview is projected.

### 20.17 Erratum 138b-A9-E4 (approved 2026-12-18): the one writer's decided intent, one outcome per journal, and committed reloads

**Status: approved** by the operator on 2026-12-18, verbatim: "approve 138b-A9-E4", at `f50cf20b5` after the cross-family `red-team` read returned CLEAR. `reviewed_by`: none. The cross-family `red-team` read of PR #1297 at `07a4a3780` asked for spec approval of the protocol state that slice A9-W0's round 2 added. This erratum names that state. It governs where it differs from §20.5 and AC-45. Its cross-family `red-team` read cleared it at `f50cf20b5` after seven rounds.

**Round 2 (2026-12-18).** The cross-family `red-team` read of #1298 returned HOLD with six findings. The orchestrator adopted all six, and this text applies them: durable, not visible, intent (20.17.1 item 3); which rule wins (item 9 and the table); one snapshot from reading to use (20.17.5); a legal remedy for a `forward` mismatch (20.17.2 item 5); audit closure by a stored receipt (20.17.3, 20.17.4); and the exact fault for AC-45's rollback power-loss case (20.17.6). Its re-read is round 3's HOLD, below.

**Round 3 (2026-12-18).** The `red-team` re-read at `989622312` returned HOLD on the receipt's lifecycle. The orchestrator adopted five findings, and this text applies them: a receipt is `decided` before the cleanup and `final` only after it (20.17.3 item 2); an existing receipt skips a second decision, not pending delivery (20.17.3 item 4); an "other" target blocks every automatic settlement, whatever the intent (20.17.1 item 9 and the table); boot and reload share one activation rule (20.17.5); and receipts are pruned only above a safety floor (20.17.3 item 2, OD-A9-14). The re-read of this text is owed.

**The orchestrator's decisions on the builder's two open points (2026-12-18)**, applied as text: a `decided` receipt whose files no longer match is an operator-only state with the same keep-and-discard remedy (20.17.2 item 6); and every apply persists its binding record, or an `unbound` marker, before it publishes its journal, so the prune floor is read from disk (20.17.4 item 1, 20.17.3 item 2). These are the orchestrator's decisions on the text, not an approval.

**The orchestrator's decisions on OD-A9-15 and the binding's storage (2026-12-18)**, applied as text: the binding record carries each target's expected digests, and recovery reconciles an `open` record left with no journal and no receipt from the files (20.17.4 item 5); the records live in `local/ratify.bindings.json` (20.17.4 item 1). OD-A9-15 is decided, not open. These are decisions on the text, not an approval.

**The orchestrator's decisions on the binding window and equal digests (2026-12-18)**, applied as text: the apply holds the writer locks without a gap from the binding record to the journal (20.17.4 item 1); and a target whose "before" and "after" digests are equal is neutral, while an apply where every target is equal is a no-op (20.17.4 item 1, item 5, and the note to 20.17.1's table). These are decisions on the text, not an approval.

**Round 4 (2026-12-18).** The `red-team` re-read at `01f79beff` returned HOLD. The orchestrator's decisions are applied as text: the binding record carries the transaction's durable decision, and outcomes are never inferred from file bytes (20.17.4 items 1 and 5, an explicit override of §20.5 for bound applies); one set of durable blockers gates every activation and every writer (20.17.5 item 1); the operator's keep-and-discard supersedes only nonterminal state, and cleans up first (20.17.2 item 6, 20.17.3 item 4); and a target is neutral only when its live digest equals its equal "before" and "after" digests (the table's note, 20.17.4 item 5). These are decisions on the text, not an approval. The re-read of this text is owed.

**The orchestrator's decision on the keep's binding (2026-12-18)**, applied as text: every keep-and-discard (20.17.2 items 5 and 6) also durably moves the binding record to `closed`, in the same cleanup-first sequence; the outcome lives only in the `final` `kept` receipt, never in the binding. A commit with an `unbound` marker has no binding: its keep is keyed by `journal_id`, and the receipt alone records it. This is a decision on the text, not an approval.

**Round 5 (2026-12-18).** The `red-team` re-read at `e6887b442` returned HOLD on three narrow points in keep-and-discard. The orchestrator adopted them as written, and this text applies them: `kept` is a durable decision, with the operator-approved digests, before any marker is removed (20.17.2 item 6; this introduces the binding decision `kept`, superseding the preceding decision's "no `kept` binding state"); a durable keep is resumed against the approved digests, not the original pair (20.17.1 item 9 and the table); and the request closes before the binding (20.17.2 item 6, 20.17.4 item 1). These are decisions on the text, not an approval. The re-read of this text is owed.

**Round 6 (2026-12-18).** The `red-team` re-read at `28fbf6509` returned HOLD on which record authorizes a keep. The orchestrator adopted both points as written, and this text applies them: a `kept` binding with no `kept` receipt for the same `journal_id` is an inconsistency, checked first and settled only by a fresh operator choice (20.17.1 item 9, 20.17.4 item 5); and a `decided` `kept` receipt is authoritative over an older `ratify.keep.json`, while a keep file alone authorizes nothing until it is durable, verified and recorded as `decided` `kept` (20.17.2 item 4, the table). These are decisions on the text, not an approval. The re-read of this text is owed.

**Round 7 (2026-12-18).** The `red-team` re-read at `0e7a0f9ea` returned one P1, adopted as written by the orchestrator and applied here (20.17.1 item 9, its table row, 20.17.2 item 6): the durable-keep branch is entered on the `decided` `kept` receipt alone, ahead of the old binding decision. This is a decision on the text, not an approval. The re-read of this text is owed.

**Governs:** slice A9-W0 (PR #1297, its round 2 and the round that builds the `forward` intent). A9-W0 does not merge until this erratum is approved and AC-52 to AC-57 pass. A9-PB0, A9-RW0 and A9-LW1 inherit it through their dependency on A9-W0.

**Amends:** §20.5 ("What an app write to `config.toml` does", the indeterminate state, the retry, start-up recovery, `RatifyJournal`), AC-45, and the A9-W0 row of §20.10.

**It changes no step's order in §20.5's commit.** It adds state that the commit, the retry, recovery and the remedy must agree on, so that no two parties can settle one journal in opposite directions.

#### 20.17.1 The journal's intent

1. **The field.** `ratify.commit.json` gains an optional field, `intent`. It is either `rollback` or `forward`.
   - When the field is absent, the commit is going forward and no settlement has been decided.
   - Any other value makes the journal unreadable. It is then kept, a doctor problem is raised, and app writes are refused `ratify_busy` (§20.5).
2. **Decided once.** The intent goes from absent to one value, and never changes after that.
   - Whoever settles a journal reads it under the writer locks first. This is start-up recovery, the daemon's 5 s retry, or `RatifyJournal`.
   - A journal that carries an intent is settled in that direction only.
   - A mark that would contradict an intent already on disk is never written.
3. **How a mark is recorded.**
   - Write `local/ratify.commit.json.tmp` exclusively, with mode 0600. It holds the same `id`, `keys` and `files`, and the new `intent`.
   - Fsync it, rename it over the journal, then fsync `local/`.
   - This is the only rename that replaces the journal. The first publication, and every republication after an unlink, still use a rename that can't replace (§20.5 step 1).
   - A mark counts as recorded only when both fsyncs have returned.
   - **Visible is not durable.** If the rename succeeded but the fsync of `local/` failed, the new mark may be visible but is not confirmed durable. Under the writer locks, a party that cannot prove a visible mark durable fsyncs the visible journal and then `local/` before the first restore or the forward cleanup. If either call fails, it does neither.
   - In this section, a journal "carries" or is "marked" with an intent only when that intent is durable. A visible mark that is not yet durable is first made durable as above.
4. **`rollback`: recorded before the undo.**
   - Once any data write has been attempted, `rollback` is recorded before the first restore.
   - This covers every undo: an error before the commit point, step 3.2, the retry, recovery, and the remedy's "restore before".
   - Only an undo where no data write was attempted goes without it. Every target is still "before" in that case.
   - Every republication of a journal that has no `forward` intent carries `rollback`.
   - For a bound journal, the decision is stored in the binding record first (20.17.4 item 1), then the journal's mark, both under the same writer-lock acquisition, and both before the first restore.
5. **`forward`: recorded before the cleanup.**
   - Recovery, the retry or the remedy may find a journal with no intent whose targets are all "after". Before unlinking it, they record `forward`.
   - The cleanup then follows: unlink the journal, fsync `local/`. `ratify.resolved {outcome: "applied"}` is still sent only after that fsync has returned (§20.5, "Settled means verified and durable"), and only from a `final` receipt (20.17.3 item 2).
   - Once `forward` is durable, a failure of either the unlink or its fsync of `local/` retries the forward cleanup only. The phase held is `commit_unsynced`, carrying `forward`. Every republication in that phase carries `forward`.
   - A party that finds a journal marked `forward` never restores a file.
   - For a bound journal, `forward` is stored in the binding record first, then the journal's mark, both under the same writer-lock acquisition, and both before the forward unlink. This includes a bound apply's own first unlink (20.17.4 item 1).
6. **When the intent can't be recorded** (any call of item 3 fails):
   - **What stays on disk.** The journal stays visible. If the create, the temporary file's fsync or the rename failed, it is unmarked. If the rename succeeded and the fsync of `local/` failed, it may carry the new mark, not confirmed durable (item 3).
   - **For `rollback`:** nothing is restored. The phase `rollback_unsynced` is raised before the reply, and the daemon holds the pending rollback decision. The reply is `ratify_indeterminate`: not the original refusal, and not `ratify_rollback_failed`. Recovery may still settle a journal without a durable intent, all "after", as `applied`, so a refusal would be contradicted.
   - **For `forward`:** nothing is unlinked, and no outcome is emitted. The next attempt (the retry, or the start gate of 20.17.5 item 3) first makes a visible mark durable (item 3), then runs the table again.
7. **`rollback_unsynced` now means "an undo is decided, and not yet durably finished".** It covers two cases:
   - the files restored and the journal unlinked, but the unlink not durable (§20.5);
   - the rollback intent not recorded, nothing restored, and the journal visible (item 6).
8. **Settled elsewhere.**
   - A daemon may hold `commit_unsynced` or `rollback_unsynced` for a journal that another process has since settled. That process is `delphi doctor --fix`, under the same writer locks.
   - The daemon sees no journal and no keep record. It lifts its fence only when a `final` receipt for the same `journal_id` is stored (20.17.3 item 2). A `decided` receipt is not enough. Then it emits nothing, and publishes nothing again: the settling process stored the outcome.
   - Targets whose bytes match the other side from its phase are not enough. Without the receipt, the fence stays.
9. **Which rule wins.** Under the writer locks:
   - **first, an inconsistent keep.** A binding decision `kept` with no `kept` receipt for the same `journal_id` is an inconsistency, whether or not a journal is present. Nothing is removed, the start is blocked, and a fresh digest-bound operator choice is required (20.17.2 item 6, 20.17.4 item 5);
   - **then identity.** The journal's identity is checked before any direction applies;
   - **then a durable keep.** A durable keep for this `journal_id` is a `decided` receipt with outcome `kept`; the branch is entered on the receipt alone. A durable `decided: kept` receipt for the same `journal_id` takes precedence over the old binding decision and any keep file. If the approved digests still match, durably move the binding to `kept` before removing either marker. If verification or the binding write fails, remove nothing and do not fall through to the old decision. The binding's old `forward` or `rollback` decision is never followed once that receipt is durable. A keep file alone is not yet a durable keep: it becomes one only through 20.17.2 item 4. A durable keep is resumed by comparing the live bytes with the operator-approved digests it holds, never with the journal's original "before" and "after" pair. The "other" rule below does not apply to it. It never restores a file. If the live bytes no longer match the approved digests, it stops, removes nothing, and requires a fresh operator choice (20.17.2 item 6);
   - **then target states.** Every target's state is checked. Any "other" target blocks automatic restore and automatic discard, whatever the intent, pending or durable. The journal is handed to `RatifyJournal`;
   - then a durable intent for this `journal_id` wins. For a bound journal, the decision stored in its binding record (20.17.4 item 1) is that durable intent, even when the journal's own mark is missing;
   - absent one, a live retry with a pending rollback decision (item 6) retries recording `rollback`;
   - startup or offline recovery without that decision uses the target-state table below;
   - once `forward` is durable, a failure of either the unlink or its fsync of `local/` retries the forward cleanup only.

**Recovery and retry table** (replaces the list under "At start" in §20.5, and the visible-journal case of "The retry"). In every row, "other" means a target that matches neither its "before" bytes nor its "after" hash. A target whose expected "before" and "after" digests are both X is neutral only when its live digest is X: it then matches either side, and the row is decided by the other targets. A live digest Y ≠ X makes it "other". An apply where every target is equal publishes no journal (20.17.4 item 1). The `intent` column counts only a durable intent (item 3). The rows apply in item 9's order, top to bottom: an inconsistent keep first, then identity, then a durable keep, then "other" targets, then a durable intent, then a live retry's pending rollback decision, then the target states.

| What is found, under the writer locks | `intent` | Action | Outcome emitted |
| :-- | :-- | :-- | :-- |
| a journal that cannot be read, or an unknown `intent` | — | kept; doctor problem; fence | none |
| a binding decision `kept` with no `kept` receipt for the same `journal_id`, journal present or absent | any | an inconsistency: nothing removed; the start is blocked; a fresh digest-bound operator choice is required | none until settled |
| a `ratify.keep.json` with no `decided` `kept` receipt for its `journal_id` | any | 20.17.2 item 4: make the file durable, verify the journal identity and approved targets, store `decided` `kept`, and only then treat it as a durable keep; if durability or verification fails, nothing is removed and this row does not bypass "other" | none until a `final` receipt |
| a durable keep: a `decided` `kept` receipt, on its own; it takes precedence over the old binding decision and any keep file | any | if the approved digests still match, durably move the binding to `kept` before removing either marker; if verification or the binding write fails, remove nothing and do not fall through to the old `forward` or `rollback`; otherwise resume the keep (the `keep_current_unsynced` retry of §20.5, or 20.17.2 item 6's sequence) against the operator-approved digests, never the original pair; the "other" row does not apply; nothing is restored; if the approved digests no longer match, nothing is removed and the state is operator-only, needing a fresh choice | `ratify.resolved {kept}`, from the `final` receipt |
| any target "other" | any, a pending rollback decision included | nothing restored or removed, nothing discarded; kept for `RatifyJournal` (OD-A9-12); with `forward`, the start is blocked as for a `forward` mismatch | none until settled |
| any target "before" | `forward` | nothing restored or removed; operator-only: blocks start; `RatifyJournal` offers only keep-and-discard (20.17.2 item 5) | none until settled |
| a journal held by a live retry with a pending rollback decision (item 6) | none | retry recording `rollback`, then restore, unlink, fsync | `ratify.resolved {not_applied}` |
| every target "after" | none | record `forward`, then unlink and fsync `local/` | `ratify.resolved {applied}`, after the fsync |
| every target "after" | `forward` | unlink and fsync `local/` | `ratify.resolved {applied}`, after the fsync |
| every target "after" | `rollback` | restore (§20.5's rollback order), unlink, fsync `local/` | `ratify.recovered` |
| each target "before" or "after", not all "after" | none | record `rollback`, then restore, unlink, fsync | `ratify.recovered` |
| each target "before" or "after", not all "after" | `rollback` | restore, unlink, fsync | `ratify.recovered` |

**What changed in the table:** §20.5's "every file equals its 'after' hash → applied" now holds **only for a journal without a durable `rollback` intent, and not held by a live retry's pending rollback decision**.

#### 20.17.2 The remedy: `RatifyJournal` and `delphi doctor --fix`

1. **The remedy runs recovery first.** Under the writer locks, it runs start-up recovery (the table above). Only a journal that recovery keeps is offered to the operator's choice. A choice to keep, when every target is "before" or "after", is refused, and nothing is changed, except for a `forward` mismatch (item 5).
2. **It defers to a running daemon.**
   - The remedy takes the writer locks, then decides, under those same locks, whether the workspace's daemon is running and what the journal says.
   - With a daemon running and a journal that has no intent and every target "after", the remedy changes nothing. It says: "the running daemon is settling this app change; nothing was changed here. Run `delphi doctor` again in a few seconds."
   - Every other journal is settled by the remedy as the table says. A daemon that exits between the check and the message leaves the journal to its next start, which is safe.
   - A decision taken before the locks are held is not a deferral.
3. **`Resolved::KeepMayFinish`, a fifth remedy result.** It joins "kept", "kept; Delphi is finishing it", "not yet durable; nothing was changed" and "already settled".
   - It arises when the keep record was published (its rename happened) but its fsync failed, and withdrawing it (unlink, then fsync `local/`) is not durable either.
   - The journal stays, and so does the fence.
   - The remedy says: "your choice to keep the current files could not be confirmed, nor withdrawn: it may still take effect when Delphi finishes it. Run `delphi doctor` again to see where it stands."
   - When the withdrawal is durable, the result is "not yet durable; nothing was changed", as before.
4. **Who authorizes a keep.** A `decided` `kept` receipt for a `journal_id` is authoritative over an older `ratify.keep.json` for it: the keep file's digests are not consulted, and the file is removed only as a marker, after the receipt's own checks. When only a keep file exists, the keep retry, under the writer locks:
   1. establishes its durability: fsync `ratify.keep.json`, then fsync `local/`;
   2. verifies the journal's identity and each approved target against the file;
   3. durably records a `decided` receipt with outcome `kept` and the file's approved digests (and the binding decision `kept`, for a bound commit);
   4. only then removes either marker (the journal or the keep file), following item 6's order.

   If the fsyncs or the verification fail, nothing is removed, the fence stays, and the keep file does not bypass the "other" row (20.17.1 item 9).
5. **A `forward` mismatch has a legal remedy.**
   - A journal with a durable `forward` intent that does not match "after" is an operator-only state, and it blocks startup (20.17.5 item 3).
   - `RatifyJournal` may offer a digest-bound keep-and-discard for it, even when every target is "before" or "after". It never offers a restore, and it never reports `applied`.
   - The operator's choice is recorded durably as `kept` (item 6's `decided` `kept` receipt, and for a bound commit the binding decision `kept`) before any marker is removed. The journal's `forward` mark is not rewritten. The settlement then follows the keep path (§20.5 and item 4) and item 6's sequence, clears the fence and allows the next start.
   - A journal whose commit has an `unbound` marker has no binding: the keep is keyed by its `journal_id`, and its receipt alone records it.
6. **A `decided` receipt, or a decided binding record, whose files no longer match.**
   - Two states are operator-only, and each blocks startup (20.17.5 item 3), like a `forward` mismatch:
     - recovery cannot make a `decided` receipt `final` because the files no longer match its `files` (20.17.3 item 2);
     - a binding record in state `forward` or `rollback`, with no journal and no receipt, whose files do not verify as its decided side (20.17.4 item 5);
     - a durable keep whose files no longer match its approved digests (below).
   - `RatifyJournal` offers the same digest-bound keep-and-discard, keyed by the receipt's or the binding record's `journal_id`. A changed digest refuses the choice.
   - **Only nonterminal state.** A digest-bound operator choice may supersede a nonterminal decision: a `decided` receipt, or a `forward`, `rollback` or `kept` binding decision. It never supersedes a `final` receipt.
   - **`kept` is durable before any marker is removed.** Under the writer locks, before it removes the journal or the keep record, the remedy stores a `decided` receipt with outcome `kept` whose `files` hold the operator-approved digest of each target. It replaces any prior nonterminal decision for this `journal_id`. For a bound commit, it also stores the binding decision `kept`, after the receipt. That decision is kept through the cleanup.
   - **Cleanup first.** Only then does the remedy durably remove any journal and keep record (unlink, then fsync `local/`). It writes the `final` `kept` receipt, closes the request or releases the fence only once that cleanup is durable and the files verify against the approved digests. If a step fails, nothing is finalized, the `decided` `kept` receipt and the binding decision stay, the fence stays, and the request stays `running`.
   - **The order.** Every keep-and-discard, here and in item 5, runs under one writer-lock acquisition:
     1. verify the live files against the approved digests;
     2. store the `decided` `kept` receipt, then, for a bound commit, the binding decision `kept`;
     3. durably remove any journal and keep record;
     4. verify the files again, and make the receipt `final`;
     5. close the bound request as `failed`, durably;
     6. move the binding record to `closed`;
     7. release the fence.
   - **A crash between the steps** is resumed from the receipt, against the approved digests (20.17.1 item 9), never from the original pair:
     - **between the receipt and the binding store** (step 2): A durable `decided: kept` receipt for the same `journal_id` takes precedence over the old binding decision and any keep file. If the approved digests still match, durably move the binding to `kept` before removing either marker. If verification or the binding write fails, remove nothing and do not fall through to the old decision. The old `forward` or `rollback` is never followed;
     - before step 4, the `decided` `kept` receipt is finalized once the files verify, and exactly one `ratify.resolved {kept}` follows. Nothing is restored;
     - after step 4, the request and then the binding are closed from the `final` receipt by reconciliation by `journal_id` (20.17.4 item 3), with no second outcome. Until the binding is `closed`, it blocks (20.17.5 item 1) and the receipt is not pruned (20.17.3 item 2).
   - **A fresh choice when the approved digests no longer match.** A durable keep whose files no longer match its approved digests is stopped: nothing is removed, the fence stays, the start is blocked, and `RatifyJournal` asks for a fresh digest-bound choice, which replaces the nonterminal `kept` decision.
   - **Not in the accepted residual.** Keep-and-discard is excluded from OD-A9-13 (c): its notice is never lost, for a bound or an unbound commit, because its `decided` `kept` receipt is durable before any marker is removed.
   - A commit with an `unbound` marker has no binding: the keep is keyed by its `journal_id`, and the receipt alone records it.
   - The operator's choice therefore ends with a `final` receipt with outcome `kept`, the bound request `failed` (20.17.4 item 3), and the files as they are.
   - It never restores a file, and it never reports `applied`.

#### 20.17.3 One terminal outcome per journal

1. **`journal_id`.**
   - Each journal carries an `id`: 128 bits from the operating system's random source, as 32 hex characters. A keep record carries the `id` of its journal.
   - `ratify.resolved` and `ratify.recovered` carry `{outcome, keys, journal_id}`.
   - `journal_id` is never derived from a value of the change.
2. **The receipt `local/ratify.receipts.json`: `decided`, then `final`.**
   - Mode 0600, daemon-only, never served. It is a list of receipts `{journal_id, state, outcome, files, delivery}`, written under the writer locks through the same filesystem seam as the outbox (temporary file, fsync, rename, fsync `local/`). `files` names each selected target with the hash its decided direction leaves. `delivery` is `pending` or `logged`.
   - **`decided`.** A settlement by the retry, recovery or the remedy stores a `decided` receipt once the files are settled (after the restores and their fsyncs for an undo, after the durable `forward` mark or keep record otherwise) and **before** the journal's unlink. A pre-cleanup receipt records a decision, not a terminal result. It cannot release a fence, close an audit row, or publish an outcome.
   - **`final`.** The receipt becomes `final` only after the cleanup is durable (the unlink, and the fsync of `local/` after it, have returned) and the selected files are verified against `files` under the writer locks. Only a `final` receipt releases a fence held for its `journal_id` (20.17.1 item 8), closes an audit row (20.17.4), or lets its outcome be published.
   - **An ordinary commit.** An ordinary commit creates no `decided` receipt. Its receipt is written `final` once its cleanup is durable and its files are verified. A commit with an `unbound` marker keeps §20.5's first unlink, and no irrevocable `applied` receipt is created while a rollback is still possible. A bound commit stores `forward` in its binding record before its first unlink (20.17.4 item 1), after which no rollback is possible.
   - **A store counts only when durable.** A failed store is reported and retried; the journal is not unlinked until a `decided` store has succeeded. A receipt visible after a failed store is not proof of durability: it is stored again before anything relies on it.
   - **A `decided` receipt with no journal** (a kill after the unlink): recovery fsyncs `local/`, verifies the files against `files` under the writer locks, and makes the receipt `final`. If the files don't match, the receipt stays `decided`, the fence stays, a doctor problem is raised, and the state is the operator's to settle (20.17.2 item 6).
   - A receipt is never derived from matching bytes alone.
   - **Pruning.** A receipt is pruned only when all of these hold: it is `final` (its cleanup is durable); the binding record for this `journal_id` is closed, or is marked `unbound` (20.17.4 item 1); its delivery is durably accounted for (`delivery: logged`); and no phase still names its `journal_id`. An age or count rule (OD-A9-14) only chooses among the receipts that meet this floor.
3. **The outbox `local/ratify.outcomes.json`.**
   - Mode 0600, daemon-only, never served.
   - It is a list of `{journal_id, event, outcome, keys, notice}`.
   - It is written under the writer locks, through the same filesystem seam as the commit (temporary file, fsync, rename, fsync `local/`).
   - The daemon and `delphi doctor --fix` both write it.
   - An outcome is stored there **before** it is queued for the event log, and only from a `final` receipt.
   - A store that fails is reported and retried. It is never treated as a successful store.
   - When the event is in the log, under the writer locks, the daemon sets the receipt's `delivery` to `logged` and then removes the outbox entry.
4. **One per journal.**
   - Each `journal_id` gets exactly one terminal event: `ratify.resolved {applied | not_applied | kept}` or `ratify.recovered`.
   - A recovery that restored the files but could not make the journal's removal durable emits `ratify.recovered`. Its later `rollback_unsynced` settlement lifts the fence and emits nothing more.
   - **An existing receipt skips a second decision, not pending delivery.** A settlement of a journal whose receipt is already stored makes no second decision and stores no second receipt. Recovery resumes the cleanup, the step to `final`, and any outstanding outbox write. It stays silent only when delivery is already durably accounted for (`delivery: logged`, or an outbox entry stored) or the narrow exception of item 5 applies.
   - The daemon appends an event only when the workspace's event log, across every mission, holds no terminal event with that `journal_id`. Deduplication is by `journal_id` across the workspace, never by the current mission.
   - The daemon removes an outbox entry only once its event is in the log, under the writer locks.
   - A second, different outcome offered for a `journal_id` whose `final` receipt is stored, or whose event is logged, is dropped. It also raises a doctor problem ("two outcomes for one app change"). The first `final` outcome stands. A `decided` receipt or a `forward` or `rollback` binding is not a final outcome: only the operator's digest-bound choice may supersede it (20.17.2 item 6).
5. **Accepted residual.** A commit with an `unbound` marker (20.17.4 item 1), killed after its cleanup is durable and before its `final` receipt is stored, loses that one event's notice. The files are settled, and no journal, receipt or fence remains (OD-A9-13 (c)). No request belongs to such a commit. The exception waives the notice only, never audit closure. It never covers a keep-and-discard (20.17.2 item 6), whose `decided` `kept` receipt is durable before any marker is removed.
   - An ordinary commit made for an `app.request` loses nothing in that window. Its binding record holds the decision it acted on, with no journal and no receipt, and recovery reconciles it from that decision (20.17.4 item 5, OD-A9-15). Every other settlement resumes delivery from its receipt (item 4).

#### 20.17.4 The audit state of an indeterminate apply

1. **The record.** An `app.request` whose apply replied `ratify_indeterminate` is recorded `running`, with the daemon's message. It is never recorded `done`.
   - **Binding first.** Every apply persists its binding record under the writer locks **before** it publishes the journal: `{journal_id, request_id, state: open, files}` for an apply made for an `app.request`, or `{journal_id, state: unbound}` for a commit with no request. `files` names each target with its expected "before" and "after" digests. A binding can therefore never arrive after its journal.
   - **The binding's states.** `open` → `forward`, `rollback` or `kept` → `closed`; or `unbound`. `forward`, `rollback` and `kept` are the transaction's durable decision. `kept` is stored only by the operator's keep-and-discard, after its `decided` `kept` receipt (20.17.2 item 6).
   - **The decision, stored first.** Before a bound apply acts on its decision (the first restore, or the forward unlink), it stores that decision durably in the binding record, then the journal's intent mark (20.17.1 items 4 and 5), both under the same writer-lock acquisition. The retry, recovery and the remedy do the same for a bound journal.
   - **Irrevocable.** Once stored, the decision never changes, except that the operator's digest-bound choice may supersede a `forward` or `rollback` decision, or an earlier `kept` whose approved digests no longer match, with `kept` (20.17.2 item 6).
   - **Override of §20.5 for bound applies.** This replaces §20.5's "rollback after a failed first-unlink fsync" for a bound apply. Once `forward` is stored, a failed unlink or a failed fsync of `local/` retries the forward cleanup only (20.17.1 item 9). A commit with an `unbound` marker keeps §20.5's rule.
   - **No gap.** The apply holds the writer locks without a gap from storing the binding record to publishing the journal, so no other writer, recovery or remedy runs in between. A crash in that window leaves an `open` record with no journal and no receipt, and the files untouched; item 5 settles it as `not_applied`.
   - **A no-op apply.** An apply where every target's "before" and "after" digests are equal publishes no journal and stores no binding record, and it answers `applied` directly.
   - A journal published without a prior binding record for its `journal_id` is refused: the publication fails and nothing is written.
   - The binding records live in `local/ratify.bindings.json`: mode 0600, daemon-only, never served, written under the writer locks through the same filesystem seam as the receipts (temporary file, fsync, rename, fsync `local/`). A record becomes `closed` only after its `final` receipt is stored and its request is durably closed (items 3 and 5; 20.17.2 item 6 for keep-and-discard). A crash between those steps is reconciled from the receipt. Outcomes are never inferred from file bytes: they come from the decision.
2. **The reply carries the id.** The `ratify_indeterminate` reply also carries `journal_id`, in addition to the projected key paths of §20.5. That id is random and holds no value of the change.
3. **Closing the row.** The binding and the `final` receipt (20.17.3 item 2) are reconciled by `journal_id` at each receipt store and after a restart, independent of the current mission. The binding is always on disk before its journal (item 1), so a receipt never precedes it. When both exist, the request moves to one of two states:
   - `done`, when the outcome is `applied`;
   - `failed`, when it is `not_applied`, `kept` or `recovered`. The outcome's notice is the message.

   A `decided` receipt never closes the row. A lost notice (20.17.3 item 5) does not stop it from closing: closure needs the `final` receipt, not the event.
4. **What the app shows.** "Not settled yet: …", with the message, while the request is `running`. "Applied" only for an explicit `applied`.
5. **A binding with no journal and no receipt** (OD-A9-15). On recovery, under the writer locks, such a record is reconciled from its **decision**, never from file bytes. When the files are verified, a target whose expected "before" and "after" digests are both X is neutral only when its live digest is X; a live digest Y ≠ X makes it "other".
   - **`open`:** the journal was never published, or no decision was ever acted on. The outcome is `not_applied` and the request `failed`: a `final` receipt is written and `ratify.resolved {not_applied}` emitted, deduplicated by `journal_id` (20.17.3 item 4). File bytes are not consulted for the outcome. If the files are not "before" (neutral targets excepted), a doctor problem names the targets as changed by another writer. It does not block the start.
   - **`forward`:** the outcome is `applied` if the files verify as "after" (neutral targets excepted): a `final` receipt, the request `done`, and `ratify.resolved {applied}`, deduplicated the same way. Otherwise it is operator-only (20.17.2 item 6) and blocks the start. Never `not_applied`.
   - **`rollback`:** the outcome is `not_applied` if the files verify as "before": a `final` receipt, the request `failed`, and `ratify.resolved {not_applied}`. Otherwise it is operator-only and blocks the start. Never `applied`.
   - **`kept`:** never found without its receipt in normal order, because the `decided` `kept` receipt is stored first (20.17.2 item 6). A `kept` binding with no `kept` receipt for the same `journal_id` is an inconsistency, checked first (20.17.1 item 9), whether or not a journal is present: nothing is removed, a doctor problem is raised, the start is blocked, and a fresh digest-bound operator choice is required.
   - No request is left `running` by a lost receipt.

#### 20.17.5 Only a committed snapshot is loaded

1. **What a committed snapshot is.** The configuration files are a committed snapshot only when none of the durable blockers below is present. A journal whose targets all match its intent, with only its cleanup left, is not one.
   - **One set of durable blockers.** Startup, reload, the credential handover and the admission of the next writer all check, under the writer locks, the same durable blockers:
     - a journal;
     - a keep record;
     - a `decided` receipt;
     - a binding record that is not `closed` or `unbound`;
     - a held phase.
   - Any of them blocks activation, and the next writer, until its cleanup is durable. The eligible snapshot is captured under the same writer-lock acquisition that checked it (item 4).
2. **Every reload in a running daemon goes through `reload_committed`.** These are:
   - the config follower (`follow_ratified`);
   - the reload after a settlement;
   - the reload after an app apply;
   - `app_staged`'s reload;
   - the console's reload method;
   - `reload_config`.

   `reload_committed` takes the writer locks within a bounded wait: 200 ms for the follower, and `LOCK_WAIT` for the others. It loads only from a committed snapshot, and it captures the exact snapshot it loads under that same acquisition (item 4).
   - **Otherwise** it loads nothing, and what the running configuration was built from (`cfg_from`) is left as it was. The follower tries again on its next tick. Any other caller is told "not reloaded: an app change is settling".
   - **A caller that already holds the writer locks** uses `reload_committed`'s locked form, which makes the same check without taking the locks again.
   - No code path calls `boot::reload` directly.
3. **The start gate.**
   - At start, start-up recovery runs under the writer locks before anything reads the configuration (§20.5).
   - **Activation waits for durable cleanup** (item 1's rule).
   - No policy-dependent start-up work runs until then. That work is:
     - building the effective configuration and the routing and access policy;
     - `[validator]`'s effective mode and its migration snapshot (§20.6 item 2);
     - the credential handover;
     - the launcher's environment and its migration selection (`service.rs:6848`, `spawn.rs:393–394`);
     - the hooks and the command runner;
     - the scheduler's and the watchers' wakes;
     - serving tools that read policy.
   - **A state that settles by itself** is retried at start, every 5 s, until one start deadline, which is no later than the launcher's ready deadline. These states are a phase, or a journal whose intent could not yet be recorded or made durable. The retry uses the table of 20.17.1. On expiry, the start returns the recovery diagnostic without starting policy work.
   - **A state only the operator can settle** ends the start, which fails closed with the doctor problem and `delphi doctor --fix` named (OD-A9-13 (a)). These states are:
     - a target that is "other";
     - an unreadable journal;
     - a `forward` mismatch (20.17.2 item 5);
     - a `decided` receipt whose files no longer match (20.17.2 item 6);
     - a `forward` or `rollback` binding record with no journal and no receipt whose files do not verify as its decided side (20.17.4 item 5);
     - a durable keep whose files no longer match its approved digests, or a `kept` binding with no `kept` receipt for the same `journal_id`, with or without a journal (20.17.1 item 9, 20.17.4 item 5);
     - a keep file whose durability or verification fails (20.17.2 item 4).
4. **One snapshot, from reading to use.**
   - Recovery, the check that the files are eligible, and the capture of the exact snapshot happen under **one** writer-lock acquisition.
   - Policy consumers use that captured snapshot. They never reopen the files.
   - This holds at start, for every reload of item 2, and for the paths item 3 names, the credential handover and the launcher's environment and migration selection included.

#### 20.17.6 Acceptance criteria

The fault cases below run through the recording shim (`durable::Fs`), as AC-45's do.

**AC-45, the rollback's final fsync with a power loss (amended here).** The fault is placed by its position in the protocol, not by an fsync's ordinal. The trace shows the restores and the journal's unlink succeeding, then `EIO` at the immediately following fsync of `local/`. Before the power loss is simulated, the test asserts the original refusal and the `rollback_unsynced` fence.

52. **AC-52 (the rollback intent):**
    - **The undo's order.** An undo after a data write shows, in the shim, the mark's create, fsync, rename (which replaces the journal) and fsync of `local/`, all before the first restore. An undo before any data write shows no mark.
    - **A marked journal at restart.** A journal marked `rollback`, with every target "after", is restored at restart. The event is `ratify.recovered`, never `applied`.
    - **A visible mark not yet durable.** The mark's fsync of `local/` returns `EIO`, and the process restarts with no power loss. The trace shows the fsync of the visible journal and then of `local/` before any restore or unlink. With either of those calls failing too, nothing is restored or unlinked.
    - **Each mark call made to fail.** Each of the mark's four calls returns `EIO` in turn. In every run:
      - the reply is `ratify_indeterminate` and nothing is restored;
      - the journal is visible, the phase is `rollback_unsynced`, and the next app write is refused `ratify_busy`;
      - with the shim healed, exactly one `ratify.resolved {not_applied}` arrives, and the fence lifts;
      - with a power loss instead, the restart leaves the files as a set on "before" or on "after", and the notice names which.
    - **A live pending rollback with an "other" target.** A live retry holding a pending rollback decision finds one target "other": nothing is restored or discarded, the journal is kept for `RatifyJournal`, the fence stays, and the bound request stays `running`.
    - **Republications carry the intent.** Every republication in a `commit_unsynced` phase that came from a commit with an `unbound` marker carries `rollback`. One that came from a bound commit carries `forward`, the decision stored in its binding (20.17.4 item 1).
    - **The decision, binding first.** For a bound journal, the shim shows the binding record's store of `rollback` (temporary file, fsync, rename, fsync `local/`), then the journal's mark, then the first restore, all under one writer-lock acquisition. A kill between the binding's store and the journal's mark: the restart rolls back, and never settles `applied`.
    - **The intent never changes.** A journal marked `rollback` is never re-marked `forward`, and the reverse. A journal whose `intent` is `"maybe"` is kept, with a doctor problem and the fence.
53. **AC-53 (the forward intent):**
    - **The order at start.** Start-up recovery on an unmarked all-"after" journal shows exactly this order: the mark (`forward`), the unlink, the fsync of `local/`, then `ratify.resolved {applied}`.
    - **Its cleanup made to fail** (the tension that round 2 recorded and left unchanged). Two separate cases, each run through a boot and the next retry together: the unlink after the durable `forward` mark returns `EIO`; and the fsync of `local/` after that unlink returns `EIO`. In each:
      - the phase is `commit_unsynced`, carrying `forward`, and only the forward cleanup is retried;
      - with the shim healed, the retry ends in `applied`;
      - while the fsync keeps failing, every republication carries `forward`;
      - with a power loss instead, the journal comes back marked `forward`, and the next recovery finishes it forward;
      - in no run is any target restored.
    - **The override of §20.5 for a bound commit.** A bound commit stores `forward` in its binding, then the journal's mark, before its first unlink. Its first unlink, and separately the fsync of `local/` after it, return `EIO`. The retry finishes forward and ends in `applied`; no target is restored, and no `not_applied` is ever replied or emitted. For bound applies, this replaces AC-45's commit-side rollback after a failed first-unlink fsync. A commit with an `unbound` marker still follows AC-45.
    - **The mark made to fail at start.** Nothing is unlinked or emitted. The gate retries, and the second attempt settles the journal as `applied`.
    - **A daemon that finds a `forward` mark.** A daemon holding `rollback_unsynced` finds a visible journal marked `forward`. It finishes the journal forward and restores nothing.
    - **A `forward` mark that no longer matches.** A journal marked `forward`, one of whose targets is "before" or "other", is kept for `RatifyJournal`. Nothing is restored or removed, and the start fails closed naming `delphi doctor --fix`.
    - **A live retry's pending rollback decision wins over the targets.** A live retry holding a pending rollback decision, on a journal without a durable intent whose targets are all "after", retries recording `rollback` and ends in `not_applied`, never `applied`.
    - **No receipt, no release.** A daemon holding a phase finds no journal and targets on the other side from its phase, but no receipt for its `journal_id`. The fence stays.
54. **AC-54 (the remedy):**
    - **Deferral.** With a daemon running and an unmarked all-"after" journal, `delphi doctor --fix` changes nothing and prints the deferral line.
    - **Deferral is decided under the locks.**
      - A test holds the writer locks, then marks the journal `rollback`, then releases the locks. The remedy, waiting meanwhile, does not defer: it rolls back.
      - The reverse: an unmarked all-"after" journal appears while the remedy waits. It defers.
    - **No daemon.** With no daemon running, the remedy settles the journal as `applied`, and stores the outcome. The next daemon start appends exactly one event for it.
    - **The `forward` mismatch remedy.** `RatifyJournal` on a `forward` mismatch offers only the digest-bound keep-and-discard, never a restore, and never reports `applied`, even when every target is "before" or "after". A changed digest refuses the choice. After the choice, the outcome is `kept`, the journal's `forward` mark is not rewritten before the unlink, a `decided` `kept` receipt (and the binding decision `kept`) is stored before the journal is removed, the bound journal's binding record ends `closed`, the fence clears, and the next start runs normally. For a commit with an `unbound` marker, the same choice writes the `kept` receipt keyed by its `journal_id`, and no binding record is created.
    - **A `decided` receipt that no longer matches.** With no journal and a `decided` receipt whose files no longer match, the start fails closed naming `delphi doctor --fix`. `RatifyJournal` offers only the digest-bound keep-and-discard, keyed by the receipt's `journal_id`, never a restore, and never reports `applied`. A changed digest refuses the choice. After the choice, the receipt is `final` with outcome `kept`, the binding record is `closed`, the bound request is `failed`, the files are byte-for-byte unchanged, and the next start runs normally.
    - **Keep-and-discard cleans up first.** The remedy, with the journal still present, has its cleanup's fsync of `local/` return `EIO`. No `final` `kept` receipt is written; the `decided` `kept` receipt and the binding decision `kept` stay; the fence stays; and the request stays `running`. With the shim healed, a second run finalizes `kept`, closes the request, then closes the binding.
    - **`kept` is durable before any marker is removed.** A probe at each journal and keep-record unlink finds a durable `decided` `kept` receipt with the approved digests, and for a bound commit the binding decision `kept`. The `decided` `kept` receipt replaces a prior `decided` receipt for the same `journal_id`.
    - **A kill after cleanup, before finalization.** For a bound commit and for an unbound one, the process is killed after the last cleanup fsync of `local/` returns and before the receipt is `final`. The restart finalizes from the `decided` `kept` receipt, publishes exactly one `ratify.resolved {kept}`, and restores nothing; the bound request ends `failed` and its binding `closed`.
    - **A `kept` binding with no `kept` receipt.** With the journal present, and again with it absent, a binding decision `kept` has no `kept` receipt for its `journal_id`. Each time nothing is removed, the doctor problem is raised, the start fails closed naming `delphi doctor --fix`, and `RatifyJournal` requires a fresh digest-bound choice. No automatic row, the durable-keep row included, runs first.
    - **A keep file alone.** With only `ratify.keep.json`, the retry fsyncs it and `local/`, verifies the journal identity and the approved targets, and stores the `decided` `kept` receipt before it removes either marker (probed at each unlink).
      - **A restart after the keep file's fsync fails.** The keep file's fsync fails, and the process restarts. Nothing is removed until the file and `local/` are fsynced and verified and the `decided` `kept` receipt is stored; with an "other" target, the keep file does not bypass the "other" row until then.
      - **An old keep file beside a newer approval.** A restart finds an older `ratify.keep.json` and a newer `decided` `kept` receipt for the same `journal_id` with different approved digests. The receipt's digests win: the files are verified against them, the keep file is removed as a marker only, and exactly one `ratify.resolved {kept}` follows.
    - **A kill between the receipt and the binding store.** For a bound commit whose binding holds `forward`, and again `rollback`, the remedy is killed after the `decided` `kept` receipt is durable and before the binding decision `kept` is stored, with the journal still present. The restart enters the durable-keep branch on the receipt alone: it verifies the approved digests, durably moves the binding to `kept`, and only then removes either marker. It never follows the old `forward` or `rollback`, restores nothing, and publishes exactly one `ratify.resolved {kept}`. With the binding write faulted, or the approved digests no longer matching, nothing is removed and the old decision is still not followed.
    - **A keep resumed against the approved digests.** A restart finds a valid durable keep for a journal with an originally "other" target whose live bytes equal the approved digest. It settles `kept` without consulting the "other" row, and restores nothing. In a second case, another edit changes that target after the choice: the restart removes nothing, keeps the fence, fails closed naming `delphi doctor --fix`, and `RatifyJournal` asks for a fresh choice.
    - **The request closes before the binding.** The order is the `final` receipt, then the request closed durably, then the binding `closed`. A test faults the request's audit write after the `final` `kept` receipt is stored, and restarts. A prune attempted before reconciliation is refused, because the binding is not `closed`. Reconciliation by `journal_id` then closes the request as `failed` and the binding, and exactly one `ratify.resolved {kept}` is ever emitted.
    - **Never over a `final` receipt.** With a `final` receipt stored for a `journal_id`, `RatifyJournal` offers no keep-and-discard for it, and an injected `kept` for that id is dropped with the doctor problem.
    - **`KeepMayFinish`.**
      - The keep record's rename succeeds, its fsync of `local/` fails, and so do the withdrawal's unlink and fsync. The result is `KeepMayFinish`: the journal and the fence stay.
      - With the shim healed, the daemon's keep retry fsyncs the record and then `local/` before it unlinks the journal. Exactly one `ratify.resolved {kept}` follows.
      - When the withdrawal is durable instead, the result is "not yet durable; nothing was changed", and no keep record appears after a power loss.
55. **AC-55 (one outcome per journal):**
    - **The payload.** Every `ratify.resolved` and `ratify.recovered` carries a `journal_id` of 32 hex characters.
    - **Crash points.**
      - A kill immediately after the `decided` receipt is persisted: the restart resumes the cleanup, makes the receipt `final`, and appends exactly one event.
      - A kill after the unlink and before the receipt is `final`: the restart verifies, finalizes, and appends exactly one event.
      - A kill after the outbox store and before the event's append: the restart appends exactly one event.
      - A kill after the append and before the outbox entry is removed: the restart appends none, and removes the entry.
    - **`decided` is not `final`.** The receipt store's fsync and, separately, the fsync of `local/` after the unlink return `EIO`. In each run the fence stays, the bound audit row stays `running`, and no outcome is published.
    - **Through the shim.** The outbox's and the receipts' writes go through the shim, and a failed store leaves no partial file.
    - **A failed store is not a store.** With the receipt's or the outbox's store failing, the failure is reported and the store retried; the journal is not unlinked before the `decided` store succeeds, and no event is queued before the outbox's. A receipt visible after a failed fsync is stored again before it is relied on.
    - **An outbox store failure, then a restart.** The restart writes the outbox entry from the `final` receipt and appends exactly one event.
    - **Across missions.** A restart whose default mission differs from the journal's appends no second event when the log already holds one for that `journal_id`.
    - **The binding reconciled from its decision.** A bound apply killed after its durable cleanup and before its `final` receipt leaves its binding record with no journal and no receipt. On restart:
      - binding `forward`, files "after": a `final` `applied` receipt, the request `done`, exactly one `ratify.resolved {applied}`;
      - binding `forward`, files reverted to "before" by another writer: **not** `not_applied`; the start fails closed naming `delphi doctor --fix`, and the keep-and-discard then writes a `final` `kept` receipt and moves the binding to `closed`;
      - binding `rollback`, files "before": a `final` `not_applied` receipt, the request `failed`, exactly one `ratify.resolved {not_applied}`;
      - binding `rollback`, files "after" or "other": operator-only, never `applied`;
      - binding `open` (a kill before the publish), then an edit by another writer that happens to produce "after": **not** `applied`; the outcome is `not_applied`, the request `failed`, a doctor problem names the changed targets, and the start proceeds.
      In each case a second restart appends no further event for that `journal_id`.
    - **The approved loss window.** A commit with an `unbound` marker, killed at the same point: no event is appended, the files are "after", and no journal, receipt or fence remains.
    - **A doctor-settled journal** reaches the log exactly once, at the daemon's next tick.
    - **Restored, removal not durable.** A recovery whose restores succeed and whose journal removal is not durable emits exactly one terminal event (`ratify.recovered`), across the settlement and across a restart.
    - **A conflicting outcome.** An injected second, conflicting outcome for one `journal_id` is dropped, and a doctor problem is raised.
    - **Binding first.** A journal published without a prior binding record for its `journal_id` is refused, and nothing is written. A commit with no request publishes only after its `unbound` marker is durable.
    - **A crash between the binding and the publish.** A kill after the binding record is stored and before the journal is published: on restart, recovery settles the record as `not_applied`, the request is `failed`, and the files are byte-for-byte untouched. Another writer that tries to run while the apply holds the locks between the two waits for them.
    - **Equal digests.** A target whose expected "before" and "after" digests are both X, with live digest X, does not decide the outcome: with a `forward` binding and the other targets "after", reconciliation and recovery settle `applied`; with a `rollback` binding and them "before", `not_applied`. With live digest Y ≠ X, that target is "other": nothing is restored or removed, and a decided binding goes operator-only. An apply where every target is equal publishes no journal, stores no binding record, and answers `applied`.
    - **Pruning keeps the floor.** A receipt whose binding record is still `open`, that is only `decided`, that is still `delivery: pending`, or that a phase names is never pruned. A receipt whose binding record is `closed` or `unbound` and that meets the rest of the floor may be pruned.
    - **Never served.** No `app.*` method or bridge frame contains `ratify.outcomes.json`, `ratify.receipts.json`, `ratify.bindings.json`, or their contents.
56. **AC-56 (the audit state):**
    - An indeterminate apply's request is `running`, with the message.
    - When the journal settles `applied`, the request becomes `done`. When it settles `not_applied`, `kept` or `recovered`, it becomes `failed`. Matching is by `journal_id`, and holds across a daemon restart.
    - **Binding before receipt.** The binding record is on disk before the journal, in every apply. After a restart, reconciliation closes the request whichever file it reads first. A `decided` receipt closes nothing.
    - **Kills on a retry's settlement.** AC-55's kills on a retry's settlement each close the bound request after the restart.
    - **Another mission.** Replay after a restart whose default mission differs from the request's closes the request in its own mission.
    - The app shows "Not settled yet" until then, and "Applied" only for an explicit `applied` (#1297's app test, kept).
57. **AC-57 (committed reloads and the start gate):**
    - **Each reload site.** Each site of 20.17.5 item 2 is tried with each durable blocker of 20.17.5 item 1 in turn: a journal, a keep record, a `decided` receipt, a binding record that is not `closed` or `unbound`, and a held phase. Each time it loads nothing, and `cfg_from` is unchanged.
    - **A finalization that fails with no journal.** The journal is unlinked durably, and the receipt's step to `final` is faulted. Neither policy activation (start, reload, credential handover) nor a new write proceeds: the next app apply is refused `ratify_busy`, and another writer's admission check refuses it too.
    - **One snapshot.** Each reload and the start capture the snapshot under the acquisition that checked it; a write to the files after that release is not seen by the policy built from it (20.17.5 item 4).
    - **Overlapping applies.** An app apply that overlaps a reload or the start never makes a policy from a mix of its "before" and "after" files.
    - **The follower under a held lock.** With the writer locks held by another process, the follower gives up after 200 ms, and loads on the tick after the locks are released.
    - **A grep fence.** It fails if `boot::reload` is called anywhere except inside `reload_committed`.
    - **No deadlock.** The apply's reload after its commit uses the locked form, and does not deadlock while the locks are held.
    - **Starting with an operator-only state.** With an "other" journal, an unreadable one, a `forward` mismatch, a `decided` receipt that no longer matches, or a decided binding whose files don't verify, the start fails closed and names `delphi doctor --fix`. The test asserts that `validator.migration.json` is not written, no hook is started, no watcher is armed, no credential is handed over, and the launcher sets no environment and selects no migration.
    - **The real launcher.** Through the real launcher, a state that settles by itself and does not settle before the start deadline returns the recovery diagnostic before the launcher's ready deadline, with no policy work started.
    - **The console handover.** The console's credential handover waits for the gate, and uses the captured snapshot.
    - **A running reload with only a cleanup left.** A running daemon finds a journal marked `forward` whose targets all match, and whose unlink keeps failing. Every reload site loads nothing, `cfg_from` is unchanged, and callers other than the follower are told "not reloaded".
    - **Starting with only a cleanup left.** A start whose journal is marked `forward` and whose targets are all "after" runs the cleanup first; activation follows only once the cleanup is durable. With the cleanup failing until the deadline, the start returns the recovery diagnostic.

#### 20.17.7 Simpler alternative considered

- **Drop the deferral of 20.17.2 item 2.**
  - With the `forward` intent decided once, under the locks, and every party honouring the first mark, the daemon and the remedy can no longer settle one journal in opposite directions.
  - Kept for now because #1297 builds the deferral and its test, and it costs one check. OD-A9-13 (b) asks whether to remove it.
- **A new phase name instead of reusing `rollback_unsynced`.** Rejected: both cases are "an undo is decided, and not durably finished", and the retry handles them the same way (a visible journal is rolled back; otherwise the fsync is retried).

#### 20.17.8 Decision for the operator

| ID | Question | Recommended |
| :-- | :-- | :-- |
| OD-A9-13 | (a) A start that finds a journal only the operator can settle: refuse the start, or start with the "before" snapshot? (b) Keep the remedy's deferral once `forward` is built? (c) Accept the one lost notice of a commit with an `unbound` marker killed between its durable cleanup and its `final` receipt? It waives the notice only, not audit closure (20.17.3 item 5). | (a) refuse, because the operator must run `delphi doctor --fix` anyway, and no such journal exists on `main`; (b) keep it until A9-W0 merges, then remove it with a test that shows no opposite settlement; (c) accept it |
| OD-A9-14 | Among the receipts that meet the pruning floor (20.17.3 item 2), which age or count policy chooses what to prune? | keep the newest 1,000 eligible receipts, or those 30 days old or younger, whichever keeps more |
| OD-A9-15 | An ordinary commit made for an `app.request`, killed before its `final` receipt, leaves a binding record with no journal and no receipt. How does its request close? | **Decided by the orchestrator (2026-12-18, revised in round 4), not approved:** reconcile from the binding's stored decision, never from file bytes (20.17.4 item 5): `open` → `not_applied`, `failed` (a doctor problem if the files aren't "before"); `forward` → `applied`, `done`, if the files verify as "after", otherwise operator-only; `rollback` → `not_applied`, `failed`, if the files verify as "before", otherwise operator-only |

**The orchestrator's working answers (2026-12-18).** Recorded here for the operator to approve or change. They are not an approval, and this erratum stays a draft until the operator approves it.
- **OD-A9-13 (a):** refuse the start. A `forward` mismatch is one of the operator-only states.
- **OD-A9-13 (b):** keep the deferral until A9-W0 merges.
- **OD-A9-13 (c):** accept the lost notice in the stated crash window (a commit with an `unbound` marker only; never a keep-and-discard, 20.17.2 item 6). Audit closure is not waived: a bound request closes from its `final` receipt, or by reconciliation (OD-A9-15).
- **OD-A9-15:** reconcile the binding from its stored decision, never from file bytes (20.17.4 item 5).
- **OD-A9-14:** keep the newest 1,000 eligible receipts, or those 30 days old or younger, whichever keeps more. Only receipts that meet the floor are eligible.
- **The `ratify_indeterminate` reply gains `journal_id`** (20.17.4 item 2, widening §20.5's "only the projected key paths"): accept.
- **`kept` audits as `failed`** (20.17.4 item 3).
- **Reloads other than the follower** wait `LOCK_WAIT`, and may answer "not reloaded: an app change is settling" (20.17.5 item 2), the console's reload method included.

## 21. Amendment 138b-A10 (approved 2026-12-23): work in the app belongs to the project that was picked

**Status: approved** by the operator on 2026-12-23, at `6c0ad0490`: "Approve all three, merge 1429, 1437, 1436 and 1435". An earlier approval the same day (PR #1437, at `f8078f6cf`) covered an earlier text, in which Chat asked for the project and Settings changed it. The operator then rejected that part, verbatim: "the switcher should let you switch between projects — and if those projects are under multiple workspaces who cares? the user should see a list of projects, pick one, and that's the context. no chat shenanigans needed".

**Release: 0.7.6.** The operator, 2026-12-23, verbatim: "i think we should target 0.7.6 for the app fixes to get them into the app sooner, then 0.7.7 can potentially carry the /ui removal". And why it matters: "i wanted to make sure we got the switcher and project context right because it's been a confusing part of the app ever since it's existed". Getting it right comes before fast: a slice that is not right holds the switcher back, and is not left out of it.

**Amends:** §2.2 P3 (the app's mission, handoffs, reopening), `specs/138a` §2.3 item 1 (what Stop all stops) and §2.4 (what the number waiting counts), and `specs/120` §5 (one new method under `control`, and new fields on existing ones). It covers what the daemon and missions do. What the list draws, and how a pick starts Delphi, is in `specs/151` §14.6. The console, `delphi chat` and coding-tool sessions keep `specs/058` §3.2 as it is.

### 21.1 What goes wrong

- The app opens its mission without a folder (`app_requests.rs:1064`), so the mission has no project.
- With several projects in the workspace, a build stops and asks for an `@project/<name>/…` pointer (`engine.rs:3641-3648`). The first pointer in the task then decides where the build runs, also when it was meant only for reading.
- Handoffs left by a coding tool in a project are not listed (`app_work.rs:126-133`).
- The daemon holds one mission for the whole app, and the app's bridge asks for it when a turn is sent (`bridge.rs:603`). A click made on one project can so land in another.

### 21.2 Design

1. **The pick is the context, and the window holds it.** Each window holds the project and the mission it has drawn, and sends both, `project_id` and `mission`, with every read and act that concerns a mission. They are the values on the screen when the operator acted.
   - The bridge passes them on. It fills in neither, keeps neither, and no longer asks the daemon which mission is open.
   - The daemon refuses a call whose mission does not exist or is not of that project, and does nothing. In a workspace with no project, `project_id` is left out and the mission must have none.
   - So a second window, a late click or a daemon restart cannot move work to another project.
   - `app.council_start`, `app.research_ask`, `app.session_new`, `app.handoff_resume` and `app.recovery_resume` take both; so do a turn and the reads of handoffs, context and history. A new session is a new session of the mission named.
   - An answer to a card is the exception: it goes to the card's own mission, so Decisions can answer a card of another project.
   - The window leaves out events of a mission it is not showing. After a reconnect it opens the picked project again before it draws or sends anything.
2. **`app.project_open {project_id}`** (always `control`, no seat) opens a registered project and answers with its mission.
   - It accepts only a project that passes `scope::admit`: registered, not on hold, its folder there. Otherwise it changes nothing and says why.
   - It opens the newest usable mission that has both the project's stamp and the app's mark, or makes one through `mission_at` with the project's root, which writes the stamp. The mark is an empty file `app` beside `scope`, written only when this method makes the mission. Two calls at once make one mission. Neither a stamp nor a mark is ever added to an existing mission.
   - `project_id` may be left out only in a workspace with no registered project. The app then works in the daemon's open mission, as today.
   - A key without `control` is refused. The window then shows the project's History, which needs `read` alone, and says which permission is off (`specs/151` §14.7 item 3).
3. **Every new act looks at the registry; no restart after a join.** A turn, a Council, a research request, a resume and the start of a build each pass `scope::admit` first, which reads the workspace's registry from disk. So a project that is joined while its window is open, one whose folder becomes held (`specs/058` §23.2 R4), and one that is no longer in the registry are each seen by the next act, which runs or is refused with the reason.
   - A build keeps the folder it began with until it ends, whatever happens to the registry.
   - `app.project_open` also renews the second list, the one of `config.toml` that the daemon reads once at start (`boot.rs:856`), so a pointer to a newly joined project can be read. A restart would load the same list, so this gives no new authority.
4. **The build follows the mission.** For a mission with the app's mark, `project_for` returns the stamped project, with its folder from the registry. A pointer to another project is only read. A project on hold, removed or without its folder is refused, never replaced. A mission without the mark keeps today's order, for everyone who works in it.
   - **A handoff** resumes in the picked project's own app mission, so its build runs there too, also when a coding tool's mission left it and its text points at another project. One left in another project is refused.
   - **A project's mission made outside the app** opens in the app for reading. New work in it from the app is refused, and nothing in it changes (OD-A10-3). In place of the composer: `This conversation was started outside the app, so it is read only here. Start a new one to go on.`
5. **After another pick,** running tasks go on in the project they started in.
   - **What waits is counted for each project.** `observe.state` gains `waiting`: a number for each project id, and one, apart, for items with no project. It covers every pending card of the daemon, whatever mission is open. The app's own summary of the daemons it is not attached to reads the same field (`specs/138a` §2.4). A daemon that does not send it is "not checked", never 0.
   - **The number on the closed switcher button,** in the window's title and on the Dock stays the total of all running workspaces, items with no project included. It is refreshed every 30 seconds, on opening and on focus, as `specs/138a` §2.4 has it. So a card in another project is noticed well before it times out to a denial (600 seconds by default).
   - **Items with no project** never count on a project's line. While one waits, the menu has a line for them (`specs/151` §14.6 item 1).
   - **Decisions** shows every waiting card of the workspace. A card names its project as the menu does, with what tells it from another of the same name. One with no project says "No project".
   - **Stop all** stops the tasks of the picked project and no others. A console's or a coding tool's task with no project goes on. `app.task_cancel` with `all` gains `project_id`; without it, it works as today (erratum 138b-A10-E1, §22.1 item 4). Stopping one task names its mission too, because task ids repeat across missions.
6. **History and Handoffs** show the picked project's. History also lists, after them and under the heading "No project", the missions with no project (`app.missions_list` gains `project_id`). Missions of other projects are reached by picking those projects.
7. **Missions with no project,** in a workspace that has projects, open for reading and export. They are not stamped, moved or rewritten, and the daemon refuses new work from the app in them. In place of the composer is one sentence: `This conversation belongs to no project, so it is read only. Pick a project to go on.` Without it, a dead composer would mislead. A task still waiting there keeps its cards.
8. **No fixed message asks for a pointer.** The console and chat say: `This work needs a project. Open Delphi in the project's folder, or name the project in the task.`

### 21.3 Where work from the app is filed

- Staged notes go to the project's private layer, `local/projects/<id>/`. Memory is read from home and from that layer.
- Findings stay in the mission's folder, and are readable from that project only.
- Both follow from the mission's stamp in today's code. A10-S2 shows it with tests, and repairs what they find.
- Research stays in `<workspace>/research/topics/` until Delphi's code keeps raw topics out of git. Then it goes to `<project>/research/topics/` (A10-S5).
- Nothing filed before is moved. It stays readable as home material.

### 21.4 Security

A pick grants nothing: it selects among projects the operator already registered. One set of permissions covers them all (`specs/151` §14.7). A project's files stay `external_untrusted`. The `waiting` field holds project ids and numbers, never a card's text.

### 21.5 Acceptance criteria and slices

- **AC-A10-1:** with two projects in one workspace, a build from the app uses the picked one, also when the task's first pointer names the other, and also when the task came from a coding tool's handoff. A console build with a pointer behaves as before, also in a mission the app has opened for reading; that mission's folder is byte-for-byte unchanged.
- **AC-A10-2:** a turn, a Council, a research request, a new session or a handoff resume drawn before another pick runs in the project it was drawn in, or is refused. The same holds with two windows on two projects, with an act sent while a pick is under way, and over a daemon restart. A call whose `mission` is not of its `project_id` is refused and starts nothing.
- **AC-A10-3:** a project registered while the daemon runs opens, and a build in it runs, with no restart.
- **AC-A10-4:** an unknown, removed, held or missing project is refused and nothing is created; so is a key without `control`, which can still read that project's History. Two calls at once make one mission. With a project already open, damaging its folder's marker (which makes the folder held), or taking its record out of the registry, refuses the next turn, Council and build; a build already running ends in the folder it began in.
- **AC-A10-5:** a handoff left in the picked project is listed and resumes there. Another project's is neither listed nor resumed.
- **AC-A10-6:** with a card waiting in each of two projects and one with no project, none of them in the mission that is open, each project counts one, the third is counted apart, and the total is three, also from a window attached to another workspace. Each card names its project and can be answered. Stop all leaves the other project's task and a console's task with no project running.
- **AC-A10-7:** an old mission with no project is byte-for-byte unchanged, opens for reading and refuses a new turn at the daemon, not only in the window. With project A picked, History lists none of project B's. In a workspace with no project the app works as today.
- **AC-A10-8:** no fixed message, prompt or placeholder written by Delphi contains `@project/`. A note staged from the app is in the picked project's layer, and a finding made there is not readable from the other project.

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| A10-S1 | the window holds the mission it drew and sends it with every read and act; the bridge fills in none; the acts of item 1 take it; events of other missions are left out | `app_requests.rs`, `app_work.rs`, `app_turns.rs`, `app/src-tauri/src/bridge.rs`, `app/src-tauri/src/ask.rs`, `app/src-tauri/src/work.rs`, the app screens that call them | none |
| A10-S2 | failing tests of §21.1 first; then `app.project_open`, the mark, `project_id` beside `mission` and its check, `scope::admit` at each act, `project_for`, handoffs by project, `project_id` in the missions list, §21.3's tests for notes, memory and findings | `app_work.rs`, `app_requests.rs`, `app_turns.rs`, `engine.rs`, `boot.rs`, `crates/delphi-core/src/app_keys.rs`, `crates/delphi/tests/app_grants.toml` (a gate file: the operator merges at a terminal) | A10-S1 |
| A10-S3 | a failing test first: a card in a mission that is not open is counted; then `waiting`, the app's total from it, the project on a card, Stop all | `observe.rs`, `service.rs`, `app_requests.rs`, `app/src-tauri/src/locate.rs`, the card view | A10-S2 |
| A10-S4 | History and Handoffs by project, the two read-only sentences and the daemon's refusals behind them, the messages of item 8 | `app_turns.rs`, `app_requests.rs`, `app_work.rs`, `engine.rs`, the History and Chat screens | `specs/151` S13 |
| A10-S5 | research filed in the project | `app_requests.rs`, `service.rs` | A10-S2, and code on `main` that keeps raw topics out of git |

The list itself is `specs/151` S13, which needs A10-S1 to A10-S3. **0.7.6 carries A10-S1 to A10-S4 and S13 together.** It is not tagged with S13 on `main` and A10-S4 not: History would show other projects' conversations, and old ones would still build by pointer. The refusals of A10-S4 come after S13 because without the list there is no project to pick. A10-S5 is later.

### 21.6 Options considered (`specs/124` §7)

1. **Conventional: list the projects and pick one.** **Test:** two projects of one workspace are two lines, and AC-A10-1. **Chosen** by the operator.
2. **Removes the constraint "a workspace holds several projects": one workspace for each project.** **Test:** no workspace has two. **Why not chosen:** it moves existing memory and research, and each new workspace needs its own model access.
3. **By a named method, sticky selection: ask once in Chat and remember.** **Test:** the question is not asked twice. **Why not chosen:** the operator rejected it.

**Simpler Alternative Considered:** list the projects and leave the missions as they are. Rejected: builds would still stop and ask for a pointer.

### 21.7 Decisions for the operator (answered 2026-12-23: as recommended)

- **OD-A10-1 (asked again, because `Continue in <project>` is gone): do conversations with no project become read-only in a workspace that has projects?** Recommendation: yes, as in item 7. Every conversation held in the app before this amendment is one of them. The other way is to put them into a project by a guess.
- **OD-A10-2: is a workspace with no project one line in the list, under its own name?** **Answered by the operator, 2026-12-23: yes** ("yes please", to the question that named it). This answers the decision; it does not approve this amendment. The reason: otherwise a new install has an empty list, and work in such a workspace cannot be reached from the app. When its first project is registered, the project's line takes its place, and the earlier conversations are in that project's History.
- **OD-A10-3: is a project's conversation that was started in the console or a coding tool read-only in the app?** Recommendation: yes, as in item 4. Today the app can go on with one. Going on would either let a pointer choose the project, or change where the console's own builds in it run. A new conversation in the project is one click away, and a handoff carries work over.

### 21.8 Review

**First read** (cross-family, red-team seat, task t_0008, 2026-12-23, commit `4ffd5f5cd`, verdict: changes). It covered an earlier text. Kept from it: no `default` stamp, no silent move to the one project left, a pointer never redirects a build from the app, and Councils and research name their mission.

**Second read** (cross-family, red-team seat, task t_0011, 2026-12-23, commits `b725ba6f2` and `b772e1b0a`, verdict: changes; three P0, two P1). It saw all of this section and an extract of `specs/151` §14.6, and no code. Each claim was then checked in the code. This text was revised after it and has not been read again.

| Finding | Answer |
| :-- | :-- |
| P0: the bridge fills in the mission, so two windows or a late click cross projects | Taken: item 1. The code does this today for turns |
| P0: a handoff's build follows a pointer; marking another's mission changes the console's builds; Stop all reaches tasks with no project | Taken: items 2, 4 and 5 |
| P0: a key without `control` is both served and refused; hold and removal are not seen; two rules for a running task | Taken: items 2 and 3. The registry is already read at each check; what was missing is the check at each act |
| P0: A10-S4 left for later; handoffs and §21.3 in no slice | Taken: §21.5 |
| P1: items with no project light up another project; a card in another workspace is not noticed; cards with equal names | Taken: item 5 |
| P1: the menu's words, equal names, a missing registry, a remembered workspace that gained a project | Taken: `specs/151` §14.6 |

Not taken:

- **A mark in the menu for a project whose tasks run.** The prototype has none, nothing there waits for the operator, and picking the project shows the tasks.
- **`project_id` in place of `mission` for `app.session_new`.** It takes both, like the other acts; a new session belongs to a mission that is already stamped.
- **"Delphi" as the project of a card that has none.** It reads as the name of a project; "No project" says what is meant.
- **Opening the only project of a remembered workspace by itself.** The start screen puts the focus on it, and Enter opens it: nothing but the operator chooses a project.
- **"Drafts are not approved" as a finding.** That is what this read is for.

**Not verified:** whether every part of the daemon that holds the list of `config.toml` takes the renewed one (A10-S2 confirms); whether every event names its mission (A10-S1 confirms); and whether today's number waiting misses cards of missions that are not open, as the code suggests (A10-S3's first test shows it).

## 22. Erratum 138b-A10-E1 (approved 2026-12-24): what building A10-S1 found

**Status: approved** by the operator on 2026-12-24, at `5ff685781`: "approve and merge 1440, 1441, 1442, 1443 and 1444, colours and fonts". It corrects §21 and adds one slice. It gives no grant and adds no method.

### 22.1 Corrections

1. **Live reply text names its mission.** Every event does (A10-S1 has the test), but `delta.frame` does not. Span ids repeat between missions, and `crates/delphi-core/src/hub.rs` joins the text of equal ids before any client sees it. So two missions writing at once can be mixed into one reply, and a window cannot take them apart.
   - The hub keeps text, token totals and estimates by mission and span. Each tick sends one frame for each mission that wrote, with a new field `mission_id` beside `spans`. The form of `spans` does not change.
   - The window draws only frames of the mission it shows. Before its first read says which mission that is, it holds a frame's text with its mission, within today's bounds, and drops what turns out to be another's. A frame without `mission_id`, from an older daemon, is drawn as today.
   - **After a lost connection** the window reads the mission it was showing, not the one the daemon has open. Text sent while it was away is not sent again, so a reply being written can have a gap. The finished reply, read from the daemon, replaces it. That is accepted.
   - **`delphi chat` and the old console** read `spans` and need no change. They show the text of every mission, and two equal span ids still come under one name, as today. `delphi chat` reads no token totals. The console shows the last total that arrived for a span id, so two missions can already overwrite each other there; this makes it no worse. A relay still gets no frames.
   - This is a slice of its own, A10-S1b: it touches the hub that every client reads, and A10-S2 is already large and holds a gate file.
2. **Two names for one thing.** Reads take `mission_id`, as they always have; acts take `mission`. §21.2 item 1's "`mission`, with every read and act" is read that way. The reason is an older daemon: it refuses an act with a name it does not know, but ignores such a name on a read, and would answer for the wrong mission.
3. **Acts that name only one of the two, or neither.** This is the daemon's rule for every act that starts work: those of §21.2 item 1, and item 5 below.
   - **Only `mission`:** the daemon takes the project from that mission's stamp and makes the same checks as if it had been named.
   - **Only `project_id`:** refused. Only Stop all takes it alone.
   - **Neither:** as before A10-S1, until A10-S4. From then on it is refused in a workspace that has projects.
4. **An app and a daemon of different versions.**

   | | What happens | Shown by |
   | :-- | :-- | :-- |
   | Older app, new daemon, before A10-S4 | Work starts as before, in workspaces with projects too. | A10-S2 |
   | Older app, new daemon, from A10-S4 | In a workspace that has projects, an act that starts work is refused when it names neither, or names a mission with no project. Nothing starts, and the message says: `Update the Delphi app, then try again.` Reads and answers to cards still work. A workspace with no project works as before. | A10-S4 |
   | Older app, new daemon, stopping | Always works as today: one task by its id alone, or Stop all, which stops every task the daemon runs, in every project. | A10-S3 |
   | New app, older daemon | The daemon refuses an act with a name it does not know, nothing runs, and the app says to update Delphi. It never tries to start work again without the name. | A10-S1 |
   | New app, older daemon, once the list exists | `app.project_open` is unknown there. The window says the same, opens no project and sends no work. Work still running there can be stopped: the window offers Stop all in its older form (`all` alone), which that daemon takes, and says first that it stops everything Delphi is running. | `specs/151` S13 |

   - **This changes §21.2 item 5:** `app.task_cancel` with `all` takes `project_id` and does not require it, because stopping must never get harder. In a project, the new window names it; in a workspace with no project it sends `all` alone, as today. In a conversation with no project, in a workspace that has projects, it offers Stop on each task and no Stop all.
   - **A10-S4 merges after `specs/151` S13,** as §21.5's table and `specs/151` §14.9 have it. Before the list there is no project to pick, and the refusals would stop `main`'s own app from working.
   - Stopping one task names its mission from A10-S1, which built it. In §21.5's table that part of §21.2 item 5 belongs to A10-S1, and A10-S3 keeps Stop all.
   - A refused turn keeps the typed text in the composer, as today.
5. **Going on with research is new work, so it names its project.** `app.research_continue` names no mission today, and its run is filed in the daemon's own. It joins the acts of §21.2 item 1: it takes `project_id` and `mission`, passes `scope::admit`, and runs in the mission named. A topic that has a project is refused unless the mission named has that project; from A10-S4 this also holds for a call that names neither. A topic with no project runs in the project that was picked, and the topic itself is not given one. This is part of A10-S2. Where the topic's files are kept stays A10-S5.
6. **The `app.*` records stay in the daemon's default mission.** They are the log of what the app's key asked for, not a mission's work. They hold no typed text, no screen draws them as part of a conversation, and `app.request` already carries the mission's id.
7. **The first read after attaching** names no mission in A10-S1, so the window draws the mission the daemon has open. A10-S2 adds `app.project_open`. From S13 the window calls it first, and its answer names the mission of the first read. In a workspace with no project the first read stays as it is.

### 22.2 Acceptance criteria and the slice

- **AC-A10-9:** two missions write at once, each under the same span id. A subscribed client gets each text whole, in frames that name its mission, never joined; token totals and estimates too. A window that shows one draws none of the other's text, also when the frames come before its first read. `delphi chat` and the old console are each given the same two missions' frames: all of both texts is shown, and nothing is lost or doubled.
- **AC-A10-10:** each row of item 4's table, by the slice it names. With two projects at work, an older app's Stop all stops both, and the new window's stops only its own; in a workspace with no project the new window's stops everything.
- **AC-A10-11:** for each act that starts work: with only `mission`, a mission whose project is held or gone is refused; with only `project_id`, it is refused; and nothing starts. `app.research_continue` drawn in one project runs in that project after another pick, also for a topic with no project. A topic that has a project is refused in a mission of another project and in one with none, also when only `mission` is named.

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| A10-S1b | a failing test of AC-A10-9 first; then item 1 | `crates/delphi-core/src/hub.rs` and its callers, `app/src/live.ts`, `app/src/App.tsx`, their tests, and one test each for `crates/delphi/src/chat.rs` and `ui/src/fold.ts` | A10-S1 |

A10-S1b merges before A10-S3 and is part of 0.7.6; it may be built beside A10-S2. AC-A10-11 is A10-S2's.

**Simpler Alternative Considered:** make span ids unique across missions. Frames would need no new field, but the ids are written in every mission's log and read back from it, and a window still could not tell whose text it holds. Rejected.

**Review.** One outside red-team read of an earlier text of this erratum (`t_0013`, `7a71456dd`), on 2026-12-23: verdict "changes". The reader saw no code and no other part of the spec. Each finding was then checked in the code, and the text was revised. A second read (`t_0014`, `f2c8d8c62`) found nothing at P0 and two points at P1 here: a topic of a project in a mission with none, and Stop all where no project exists. Both are answered above; those last changes were not read again.

## 23. Erratum 138b-A10-E2 (approved 2026-12-24): what building A10-S2 found

**Status: approved** by the operator on 2026-12-24, at `7d90b088b`: "approve both, merge 1453 and 1454 once checks pass". It corrects §21 and §22. It adds no slice, grant or method.

**Amends:** §21.2 items 2 to 4, §21.3, §21.5, §22.1 item 5, AC-A10-8 and AC-A10-11; and `specs/017` §4, for timers in the app's missions only. That change is made here. A line in `specs/017` that points here follows in its own small pull request.

### 23.1 Corrections

1. **The pick decides where work runs. It does not hide research.** §21.3 and AC-A10-8 say that findings are readable from their project only. That is true only with `[projects] research_sharing = "project"`. The default is `"workspace"`, which the operator chose on 2026-11-14 (`specs/115` §8); this erratum does not change it. The second bullet of §21.3 now reads:
   - Findings stay in the mission's folder. With `research_sharing = "workspace"`, the workspace's other projects can read them, labelled with the project they came from (`specs/115`, `specs/116`). With `"project"`, or from a project marked private, they cannot.
   - A finding can summarise private material of its project. To keep a project's findings in, mark it private (`delphi project private <name> on`). A shared finding keeps the trust level of its sources.
   - Specs, plans, memory and staged notes stay in their project under either setting, as today.
2. **A follow-up question keeps the same rule as going on with a topic.** §22.1 item 5 also covers `app.research_ask` with `follows`. A topic that has a project is refused unless the mission named has that project. A topic with none is researched in the picked project's mission, and is not given a project.
   - Until A10-S5, all research started in the app is filed in the workspace (§21.3), where every project can read it, also when the picked project is private. So a question that must stay in a project should not be asked there yet.
3. **Work that starts later than its act is checked again when it starts.** This completes §21.2 item 3. It covers an approved card, a turn, build or handoff that waited, and each next step of a followed Council. The daemon runs `scope::admit` again, and never uses another project or the workspace in place of the mission's own.
   - An approval is checked before the answer is recorded. If it is refused, nothing is recorded or started, the card stays open with the reason, and an answer is still taken only once.
   - A Council step that may not start is a failed task with the reason, and ends the chain.
   - Pages approved on a card are fetched in the card's own mission.
   - **A10-S4 adds two cases,** so 0.7.6 has them:
     - **A research run waiting in the queue** is checked when it leaves the queue. If it may not start, it ends as `failed` with the reason, and its record says so.
     - **A timer in a mission with the app's mark** is checked when it is due. Only `unregistered` ends it, as `specs/017` §4 does for a role that is not enabled: `timer.failed` with the reason. After any other refusal it stays pending, fires once when the project can be worked in again, and says how late it is. While it waits, `delphi timers` shows the reason beside it, and a notice from the daemon says that a timer waits and why, without the timer's note. The app does not draw the daemon's notices today; A10-S4 adds that.
   - **Research approved in a mission made outside the app keeps today's order,** as §21.2 item 4 has it for every mission without the mark.
4. **Two projects whose folders have one name.** In a mission with the app's mark, `@project/<name>/` is the mission's own project when the name fits it, for its builds and for what its agents read. The other project of that name cannot be reached by a pointer from there. A pointer to a project with a different name is read, as today, and never written or built in. In every other mission the first in the list has the name, as today.
5. **Only the daemon writes `scope` and `app`.** No role may write `missions/<id>/scope` or `missions/<id>/app`, in any spelling of the path. They decide where a build runs.
6. **The file lists of §21.5 and §22.2 are a guide, not a limit.** The slice's record names the files it changed. A gate file that a list does not name is still a reason to stop and ask.

### 23.2 Choices of A10-S2 that are now rules

- **A project on hold, or no longer registered, can still be read.** Only new work in it is refused. Stopping a task, cancelling a timer or a queued run, and denying a card always work. A read that names a `project_id` which is not the mission's is refused.
- **A mission of a project that was taken out of the registry** lists that project's handoffs, never the home's.
- **`app.project_open` passes over a mission it cannot open.** It takes the next newest one with the stamp and the mark, or makes a new one. The one passed over is not changed, and the failure is in the error log.
  - No pending approval card is lost by this. Those cards belong to the running daemon, and a mission the daemon already holds always opens.
  - A question kept only in a log that cannot be read is neither counted nor shown. So from A10-S4 the answer says that a mission was passed over, and the window says: `An earlier conversation in this project could not be opened. A question waiting in it cannot be shown.`
- **The refusal of a project has a fixed word** in `data.reason`: `unregistered`, `on_hold`, `folder_missing`, `not_usable` or `list_unreadable`. The window chooses its sentence from the word, not from the message.
- **A run by a coding tool takes the project list once, at its start.** It uses that same list for its picture of the projects before the run and after it. A project joined during the run is seen by the next one.

### 23.3 Acceptance criteria

- **AC-A10-8's second sentence now reads:** A note staged from the app is in the picked project's layer. A finding made there is not readable from the other project with `research_sharing = "project"`, nor when its project is private. With `"workspace"` and a project that is not private, it is readable there and labelled with its project. A test holds each of the three; A10-S4 adds those that A10-S2 does not have.
- **AC-A10-11 also holds for `app.research_ask` with `follows`,** for a topic of the picked project, of another project, and of none.
- **AC-A10-12 (A10-S2):** each kind of late start in item 3's first paragraph is refused when its project may no longer be worked in, and starts nothing. A refused approval records no answer, and is taken once when the project is right again. With two folders of one name, the app's mission builds in and reads its own; a project of another name is only read. No role can write `scope` or `app`, in any spelling of the path.
- **AC-A10-13 (A10-S4):**
  - For each of the five refusal words, a queued research run ends as `failed` with the reason, and fetches and files nothing.
  - For each of the five, a due timer in the app's mission starts no task. With `unregistered` it ends with `timer.failed`. With the other four it stays pending and its reason is shown, then it fires once and says it is late, also when the daemon looks at it many times before. It can be cancelled while it waits.
  - A timer in a mission without the mark fires as today.
  - One late start of A10-S2's is also refused with `not_usable` and with `list_unreadable`.
  - When a mission of the project cannot be opened, the window says so.

**Simpler Alternative Considered:** leave the queue and the timer as they are, because a build is checked again at its start anyway. Rejected: a turn or a research run would still start in a project the app says is on hold.

**Not verified:** nothing here was run. The coding tool's use of one list, and the queue's missing check, are taken from A10-S2's record.

**Review.** One outside red-team read of an earlier text of this erratum (`t_0015`, `8ae96dce3`), on 2026-12-24: verdict "changes". The reader saw only this erratum and `specs/151` §16, and no code. Each finding was then checked in the code, and the text was revised. The revision has not been read again.
