---
id: spec-104-responsive-foreign-seats-jobs-progress-concurrency-standing-consent-and-a-four-call-panel
title: "104: Responsive foreign seats: `ask_family` as a job, progress while a host waits, concurrent requests, an opt-in standing consent, and a Panel in four calls"
author: architect
timestamp: 2026-11-13T00:00:00Z
status: approved   # by the operator, 2026-11-13, in a host session ("approve all your plans and suggestions and go"). The approval was given to the plan this spec carries out (workstream 6b, with the decisions of §9 as recommended) BEFORE this text was written; the operator has not read the text. Anything here that goes beyond that plan is listed in §10 and waits for the operator.
approved_by: operator (2026-11-13, in advance, on the plan; 104-A1 approved 2026-12-18, PR #1304, "Fix both, approve, residual stated (Recommended)")
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from a reading of the code on main (8592bb09); no live run of any path before drafting
source_mission: 2026-11-13-host-experience
tags: [spec, hosts, mcp, council, panel, seats, families, progress, concurrency]
---

# Spec 104: Responsive foreign seats

> **Amendment 104-A1 (approved 2026-12-18 by the operator, §14):** a second standing cap in Copilot's own unit, premium requests per 24 hours (operator's value: 16), beside the token cap.

> **Status: approved in advance, 2026-11-13** (see the frontmatter: the plan was approved, the text was not read).
> **Extends:** [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §6.2 (`ask_family`) and §19 (status and cancel), [`specs/091`](091-seats-families-and-outside-launch.md) (seats and the `[seats]` budget), [`specs/086`](086-outside-council-panel-and-host-subagents.md) and [`specs/089`](089-panel-hardening-from-e2.md) (the Panel), [`specs/062`](062-delphi-as-host-agent-mcp-server.md) §3 (the MCP server).
> **Origin:** a review of the host path on 2026-11-13 (read from code, not run).

---

## 1. Scope and objectives

A host that asks Delphi for another model family should get the answer, see that something is happening while it waits, and not need seventeen tool calls to hold a Panel. Today:

| # | Observation (code on `main`, 2026-11-13) | Where |
| :-- | :-- | :-- |
| E-1 | `ask_family` answers inside one request that can take the seat clock (600 s). The socket wait was 20 s before the 098 fix (a slow answer was lost after it was paid for) and is 630 s since it, which holds the host's call for up to ten minutes. | `mcp_host.rs` dispatch; `service.rs` `host_ask_family` |
| E-2 | `ask_family` attaches no identity line, unlike help, Council and research answers. | `service.rs` `host_ask_family` |
| E-3 | The server sends no progress. A host sees nothing between a request and its answer. | `mcp_host.rs` `initialize`; no `notifications/progress` anywhere |
| E-4 | The stdio loop answers one request, then reads the next. A waiting call blocks every other call of the session, including a host's parallel subagents that share the connection. | `mcp_wire.rs` `serve_lines` |
| E-5 | A foreign seat needs `operator_confirmed: true` on every call. An operator who wants a second family on every review is asked every time. | `service.rs` |
| E-6 | A Panel with three host seats takes 17 host tool calls (frame, open, 12 brief/submit, 2 moderator, result). | `ecosystem/claude-code/delphi/skills/delphi-council/SKILL.md` |

E-1's socket half is already fixed under 098 (slice S6 follow-up: the socket now outlasts the daemon's wait). This spec replaces the long request with a job.

It does **not** change what a foreign seat may do (read-only, advice), who decides a Panel (the daemon's rules), the taint of anything, or the default that a foreign seat asks the operator first.

### 1.1 Non-goals

- No path where a host hands Delphi a mission that Delphi then builds. The host stays the loop driver for work (098 §1).
- No change to the daemon Council (`request_council`), its seats or its budget.
- No streaming of a seat's text. Progress is a one-line status, never agent-written content (103's relay rule is not touched).

### 1.2 Simpler alternative considered

*Only lengthen the socket wait (done under 098) and reword the skill to poll less.* Rejected as the whole answer: a host's own tool-call limit is not Delphi's to set, so a ten-minute request still fails on hosts with a shorter limit; and prose cannot make a sequential server concurrent. It is kept for E-1 as the interim fix.

---

## 2. R1: `ask_family` is a job (E-1, E-2)

1. `ask_family` starts the seat as a background task (as `request_help` does) and waits in the request for at most the help wait (45 s). If the seat has answered, the answer is returned as today. If not, the call returns `{"ask_id", "status": "working", "retry_after_seconds", "note"}` and the seat carries on. *Amended by §12 A1:* the daemon's `host.ask_family` returns the `ask_id` at once; the 45 s wait is held by the MCP process, which polls `host.ask_result` in short calls.
2. A new tool, **`ask_result`** `{ask_id, wait?: bool}`, returns the same working shape (with `workers`, `tail`, `stalled`, as `help_result` does) or the finished answer. With `wait: true` it holds at most 25 s. Only the session that asked may read it; the refusal for another session's id, a finished-and-read id and an unknown id is the same sentence (098 §19).
3. The finished answer carries `display`, `signature` and `identity` for the role that answered (the `strategist`, run by Delphi on the served family), built the same way as a help answer, plus the receipt fields it has today. The `note` keeps saying the family shown is the served one.
4. `cancel_job` accepts an `ask_id` of this session and stops the seat.
5. The budget check (`[seats] max_foreign_seats`, `max_foreign_tokens`) is unchanged and still runs before anything is spent.
6. `socket_wait("host.ask_family")` drops to the slow wait (80 s); `host.ask_result` takes the slow wait. *Amended by §12 A1:* `host.ask_family` answers at once and takes the quick wait (20 s); `host.ask_result` keeps the slow wait.

**Tests.** A seat that answers within the wait returns the answer in one call. A seat that takes longer returns an `ask_id`, and `ask_result` returns `working` and then the answer with a `display` line. Another session's `ask_result` is refused with the shared sentence. `cancel_job` on an `ask_id` ends the task as `task.cancelled`. The golden tool list and the docs catalog are regenerated.

## 3. R2: progress while a host waits (E-3)

1. When a `tools/call` request carries `_meta.progressToken`, and the tool is one that waits (`ask_family`, `ask_result`, `request_help`, `help_result`, `council_status`, `council_result`, `council_brief`, `council_submit` in its waiting form of R5, `research_result`), the server sends `notifications/progress` for that token: `progress` is the whole seconds waited, no `total`, and `message` is one fixed-form line.
2. The line is built by the daemon from fields it already computes for status (`phase`, or `workers` as `role state, elapsed`), never from agent-written text. It is at most 200 characters. A session whose task carries a live private-read mark (103) gets the fixed phrase of 103 §4 in place of the line.
3. At most one notification every 5 s per request, and none after the reply.
4. Mechanism: for these tools the MCP process does not hold one long daemon call. It asks the daemon for status in short calls (each within the quick wait) until the answer is ready or the tool's wait has passed, and writes a progress line between them. The daemon's waits (`HELP_WAIT`, `PANEL_WAIT`) stay as the bound on the total. A request without a progress token behaves exactly as today. *Replaced by §12 A5:* the one long daemon call stays; while it is outstanding a second thread asks the daemon's read-only status every 5 s and writes the line.
5. Nothing new is declared in `initialize` (progress is a base-protocol utility keyed by the client's token).

**Tests.** A waiting call with a token gets at least one progress line before its reply, and none after. A call without a token gets none. The message never contains the question, the answer or a tail line. A marked session gets the fixed phrase.

## 4. R3: concurrent requests (E-4)

1. `delphi mcp` reads requests on one thread and runs each `tools/call`, `resources/read` and `prompts/get` on a worker, at most **8** at once; a ninth waits its turn. `initialize`, `ping`, `tools/list`, `prompts/list` and `resources/list` are answered on the reading thread, in order.
2. Replies and notifications are written whole, one line at a time, under one lock. Reply order is completion order; the JSON-RPC `id` pairs them.
3. `notifications/cancelled {requestId}` for a request still running stops this server waiting for it and sends no reply for it (MCP's rule). It does **not** cancel the job in the daemon: only `cancel_job` does, and the working answer already says so. *Amended by §12 A1:* the one exception is an `ask_family` whose `ask_id` has not yet been returned to the host; that seat is stopped (A1).
4. The session's state (the pack ledger, the agent-name pool, the client name, the project) is shared under locks; no tool's answer may depend on the order of two requests in flight, except that a `spawn_agent_pack` cap is counted atomically.
5. `delphi bundle serve` shares the wire and stays sequential.
6. When the input closes, the server waits at most 2 s for workers, then exits. *Amended by §12 A1:* an `ask_family` still in flight when the input closes, whose id the host never received, is stopped first.

**Tests.** Two calls in flight: a quick call sent after a waiting call is answered first. Nine waiting calls: eight run, the ninth starts when one ends. A cancelled request gets no reply and the server keeps serving. Replies are whole lines under load (a fuzz of 200 mixed requests parses line by line). The pack cap holds under 20 parallel `spawn_agent_pack` calls.

## 5. R4: an opt-in standing consent for foreign seats (E-5)

1. A new setting, `[access] standing_foreign_tokens` (an integer, default **0**; *amended by §12 A4*, it was `[seats] standing_tokens`). At 0 nothing changes: every foreign seat needs `operator_confirmed: true`.
2. Above 0, a foreign seat asked for **without** `operator_confirmed` is run if the tokens that standing-consent seats have spent in this workspace in the last 24 hours, plus this seat's ceiling, stay at or under `standing_foreign_tokens`. Otherwise the call is refused with the sentence that asks for the operator's yes, and names the amount used. *Amended by §12 A2:* the sum includes the ceilings of standing-consent seats still running, and the check and the reservation are one step. *Amended by §12 A4:* a session with a live private-read mark (103) gets no standing consent.
3. The caps `max_foreign_seats` and `max_foreign_tokens` still apply on top. *Corrected by §12 A4:* they are per Council or per call, not per session; the 24-hour standing sum is the only cumulative bound.
4. The setting lives in the `[access]` block of `config.toml`, which is pinned to the ratified copy (*amended by §12 A4*): a change takes effect only once the operator ratifies it. `delphi doctor` and `/mcp` show it and the amount used. The task event records `consent: "standing"` or `"operator"`, and the answer's note says which, with the tokens used so far today, so the host can tell the operator.
5. It applies to `ask_family` and to a Panel's `foreign_seats`. It never applies to `request_council`, to research, or to anything that is not a read-only foreign seat.

**Tests.** At 0 a call without the flag is refused as today. Above 0 it runs and is recorded as standing; the 24-hour sum refuses the call that would cross it; a call with the flag is recorded as operator consent and does not count against the standing amount. The setting is in the schema, the example config and the reference.

## 6. R5: a Panel in four calls (E-6)

The per-seat calls stay as they are. Two additions let a moderator that collects its subagents' answers hold a Panel in four calls:

1. `council_open` returns `briefs`: the Round 1 brief of every host seat (`[{seat, round, brief, brief_hash}]`), so a host can start its seats without a `council_brief` each.
2. `council_submit` accepts, in place of `seat` and `text`, **`stances`**: a list of `{seat, text | abstain, model?}` for one `round`, each for a different host seat. Every stance goes through the same checks as a single submission (089 F1's Round 2 shape check included: a stance that fails is named in the error, none of the batch is stored, and the retry count is per seat). The barrier is unchanged: nothing of Round 1 is released until every seat of the round is in.
3. The answer to a submission that completes a round carries **`next`**: the next round's briefs for the host seats (`round: 2`), or the moderator's brief (`round: 3`), or, after the Round 3 submission, the ruling exactly as `council_result` returns it. When the only thing outstanding is a seat Delphi runs, the call waits as `council_brief` does today and then answers `waiting_on_delphi_seat`; the host calls `council_status` and then `council_brief`, as today.
4. The record says how stances arrived: `submitted_by: "seat"` or `"moderator"`. A Panel whose stances the moderator submitted is labelled `isolation: host-reported, relayed` on the card. This is a label, not a new trust level: isolation was already host-reported (086 §4.2). *Amended by §12 A6:* the field is `submission: "single" | "batch"` per stance (the server cannot tell a seat from a moderator: both come from one MCP session); *by A3 and A8:* the label is set when any Round 1 stance arrived in a batch, and the record carries the independence line and `counts_as_independent_review`.
5. The `delphi-council` skill and the generated seat files describe the short path first: `council_open` → run the seats with their briefs → `council_submit(stances, 1)` → run the seats with `next` → `council_submit(stances, 2)` → write the verdict from `next` → `council_submit(orchestrator, 3)`. `council_frame` stays optional.

**Tests.** A three-seat Panel completes in four calls and the record equals the one the per-seat path writes, apart from `submitted_by`. A batch with one bad Round 2 stance stores nothing. A batch naming a seat twice, or a seat Delphi runs, is refused. With a foreign seat the batch answer waits and then says `waiting_on_delphi_seat`. The skill and seat-file drift tests pass.

---

## 7. Slices (one per pull request)

| Slice | Content | Hours |
| :-- | :-- | --: |
| R0 | this spec | 2 |
| R1 | `ask_family` as a job, `ask_result`, identity, cancel | 6-8 |
| R2 | progress notifications (re-estimated under §12 A5: a ticker beside the long call, a daemon-built `progress_line`, no-wait reads for help and ask jobs) | 4-6 |
| R3 | concurrent requests | 8-10 |
| R4 | `[seats] standing_tokens` | 4-6 |
| R5 | `briefs`, `stances`, `next`, the skill | 8-10 |

Order: R1, R3, R2, R4, R5 (R2's writer is simpler once R3's write lock exists).

## 8. Authority and trust

- No tool gains a permission. A foreign seat stays read-only and its answer stays advice at its present tier.
- R4 moves a consent from each call to a setting that counts only from the ratified copy of `config.toml` (`[access]` is one of the pinned blocks of `delphi_core::lock::ACCESS_KEYS`, and `boot::effective_config` keeps the last ratified `[access]` in force when the live file differs), bounded by tokens and time, off by default, refused to a session with a live private-read mark, and visible in `doctor`. A host agent with a shell can edit the live file, but its edit counts for nothing until the operator ratifies it. It cannot be raised by a host, a pack or anything read from outside. (*Amended by §12 A4*: this replaces a citation of the charter for config.)
- Already true and unchanged (§12 A2): `operator_confirmed` is host-reported; the daemon cannot verify that a person said yes. The caps `max_foreign_seats` and `max_foreign_tokens` bound a seat either way, and a call with the flag counts against them as today.
- R5 changes who carries a stance to the server, not what the server checks. The blind barrier is held by the daemon as before.
- R2 sends only daemon-built status lines, and honours the private-read mark.

## 9. Decisions (taken as recommended, 2026-11-13)

| # | Decision | Taken |
| :-- | :-- | :-- |
| OD-1 | Is the standing consent on by default? | **No.** `standing_tokens = 0`; per-call consent stays the default. |
| OD-2 | Does a relayed batch count as a Panel? | **Yes**, labelled `relayed`. |
| OD-3 | Does a cancelled MCP request cancel the daemon job? | **No.** Only `cancel_job` does. |

## 10. Beyond the approved plan (waits for the operator)

Nothing. Every item above is in workstream 6b of the plan approved on 2026-11-13.

## 11. Not verified

- No host's handling of `notifications/progress` was observed: whether Claude Code, Copilot CLI, Codex or `agy` shows the message is to be recorded per host when R2 is built.
- Whether a host's parallel subagents share the parent's MCP connection (which decides how much R3 helps a Panel) was not measured.
- The 45 s and 25 s waits are today's constants, not tuned.

## 12. Amendments from review (2026-11-13)

From a cross-family review, passed on by the orchestrator within the approved plan.

- **A1 (R1 and R3: no orphaned seat).** The host must always be able to stop a seat it started. The daemon's `host.ask_family` starts the seat and returns the `ask_id` at once, with no wait in the daemon call. The waiting moves into the MCP process: having the id, it polls `host.ask_result` in short calls until the answer is ready or 45 s have passed, then returns the answer or the working shape with the id. Because the MCP process holds the id from the first moment: when `notifications/cancelled` arrives for an `ask_family` request whose id has not yet been returned to the host, or the input closes while one is in flight, the MCP process calls `host.cancel_job` for that id (reason: "the host cancelled the request before it received the id"). A request whose id was already returned is not cancelled by `notifications/cancelled` (R3 item 3 stays for that case). This makes R2's polling the same mechanism as R1's. Tests: an answer within the hold comes back in one tool call; a slower seat returns the working shape with its id; a cancelled request before the id stops the seat; a closed input stops an in-flight ask.
- **A7 (slip in §1).** E-1 now says the socket wait was 20 s before the 098 fix and is 630 s since it.
- **A5 (R2: the mechanism).** The daemon has no short status call for most waiting tools (`request_help` waits 45 s, `help_result` 25 s, `council_brief` loops 25 s, and `council_submit` is a write that cannot be re-sent), so the long daemon call is NOT replaced by polling. It stays as today; while it is outstanding a second thread asks the daemon's read-only status every 5 s and writes the progress line: `host.council_status` with `wait: false` for Council and Panel calls, `host.research_status` for research, and a no-wait read for help and ask jobs (`host.help_result` with `wait: false`; `host.ask_result` with `peek: true`, which reports the state without taking the answer, because an ask answer is read once and `ask_result` without `wait` already returns at once). Before `request_help` has an id the line is the fixed text "waiting for the orchestrator". For `ask_family`, A1 makes the MCP process the poller; its line comes from the same `peek` read. The line itself is the daemon's: a `progress_line` field on a running job's status (the phase, or the workers as `role state, elapsed`), replaced by the fixed phrase of 103 §4 for a session with a live mark. The daemon's waits stay the bound on the total.
- **A2 (R4: no race on the standing amount).** The standing-consent check and the debit are one atomic step in the daemon: under one lock it sums the last 24 hours of standing-consent spend plus the ceilings of standing-consent seats still running, adds this seat's ceiling, compares with the amount and records the reservation before the seat starts; when the seat ends the reservation is replaced by its actual tokens. Test: of N parallel requests whose ceilings together exceed the amount, exactly the number that fit run and the rest are refused. §8 states what is already true: `operator_confirmed` is host-reported, and the caps bound a seat either way.
- **A4 (R4: where the setting lives).** `[seats]` is read from the live `config.toml`, which a host agent with a shell can edit, so the standing amount is `[access] standing_foreign_tokens` (default 0), read only from the ratified copy (`[access]` is pinned), so a change takes effect only after the operator ratifies it. §5 item 3 is corrected: `max_foreign_seats` and `max_foreign_tokens` are per Council or per call, and the 24-hour standing sum is the only cumulative bound. Standing consent is refused (the call then needs `operator_confirmed`) when the session carries a live private-read mark (103), because it would send host-supplied text to another vendor with no per-call yes. §8 no longer cites the charter for config; it says what the code does.
- **A3 (R5: relayed batches and the blind round).** The batch form stays, but (a) the record and the card of a Panel in which any Round 1 stance arrived in a batch say `isolation: host-reported, relayed` and `blind_round_1: host-reported`, and the ruling's note says in one sentence that Delphi held the release barrier but could not see whether the host kept its seats apart before submitting; (b) when a Round 2 batch is refused for one stance's shape, the error names only that seat and the required closing lines, never any stance text; (c) the skill tells the moderator to start all seats of a round in parallel, each in its own subagent with only its brief, and not to read or summarise a Round 1 answer before submitting the batch. Whether a relayed Panel may satisfy a review is decided by A8.
- **A6 (R5: an atomic batch, and the label).** `barrier.put` cannot be undone, so a batch is checked completely before anything is stored (every seat a host seat of this Panel, none twice, none already submitted, the round correct, the Round 2 shape) and only then are they all put. `submitted_by: "seat" | "moderator"` is replaced by `submission: "single" | "batch"` per stance, since the server cannot tell the two apart; the `relayed` label of A3 is set when any Round 1 stance arrived as `batch`.
- **A8 (R5: the operator's decision on relayed Panels).** The operator decided, 2026-11-13: "yes to the panel but only if they actually ran in independent seats as witnessed by the moderator." Built as a recorded attestation, not a new trust level: a Round 1 batch may carry `witness: {independent: true, how}` (`how` at most 200 characters, flattened, host-reported; anything else is refused as malformed and nothing of the batch is stored). The record and the card gain `independence: witnessed by the moderator (host-reported): <how>` when every Round 1 batch carried the witness, else `independence: not witnessed`; single submissions are as before and need none. The result carries `counts_as_independent_review`: true with no Round 1 batch or with every one witnessed, false otherwise. No code today decides from a Panel or Council record whether a review requirement is met, so the field is recorded and shown, and gates nothing yet.
  - *Amended 2026-11-21 (a Stage 0 review finding):* a witness says the seats ran apart, not that they differ. A Panel in which fewer than two known model families gave stances (labelled `homogeneous`, `[H-008]`; the families are counted as the Panel's `families` line counts them) shares one family's blind spots, so `counts_as_independent_review` is true only when the witness rule above holds **and** the Panel is not homogeneous. The result and the record also carry `not_independent_because`, the reasons it does not count (`not witnessed`, `single family`; empty, and absent from the record, when it counts). The card's fixed line of §13 G5 names every reason (for `single family`: "only one model family gave stances (single family), so its seats may share blind spots"), and the `reviewed-by` lint says the record's reasons; a record without the field is read as `not witnessed`, as before. Nothing else changes: still no gate requires a counted review.

## 13. Follow-up: the console shows it, and a relayed Panel is held to its witness where a review is claimed (operator, 2026-11-14)

The operator asked on 2026-11-14 for approaches to the gaps left after the first build, was given options with a recommendation for each, and approved them: "yeah build all of your suggestions in the order you deem best."

**G4: the console.** Two numbers the daemon already returns are not on screen. The `/mcp` screen shows the standing amount (`[access] standing_foreign_tokens`), what standing-consent seats have used in the last 24 hours and what is reserved (from `mcp.get`). The footer's `learn:` line and `/retro` show the count of host notes waiting, with the `delphi learn keep` command (from `learn.health`'s `host_notes`; spec 108 M2). Console changes follow the console's own rules: the screen is pure data, golden snapshots are updated, and nothing that moves ignores reduce-motion.

**G5: the witness rule has somewhere to bite.** The operator's rule (A8) is recorded on every Panel, but nothing in the code decides whether a Panel satisfies a review, so the record gated nothing. Two changes, neither of which invents a new policy:

1. *The card says it.* A Panel whose `counts_as_independent_review` is false opens its ruling card and its `council_result` with one fixed line: `This Panel does not count as an independent review: its seats' first answers were submitted together and the moderator did not witness that they ran apart.` A Panel that counts says nothing extra.
2. *A claim is checked.* A spec's frontmatter may cite the review it rests on: `reviewed_by: [panel:<council id>, ...]` (or `council:<id>`). `delphi lint` resolves each cited id to its record under `missions/` and fails when a cited Panel's record says it does not count, or when the id resolves to nothing. A spec that cites no review is not affected. This enforces the rule exactly where someone claims a review, and nowhere else.

A gate that *requires* a counted review before a spec is approved or a pull request merges would be new policy; it is not built, and stays the operator's decision.

**Tests.** The card line appears for an unwitnessed batch Panel and not for a witnessed or per-seat one. The lint passes a spec citing a counted Panel, fails one citing an uncounted Panel and one citing an unknown id, and ignores a spec with no `reviewed_by`. Console snapshots show the three standing numbers and the waiting count.

| Slice | Content | Hours |
| :-- | :-- | --: |
| G4 | the two console additions | 4-6 |
| G5 | the card line and the lint check | 4-6 |

## 14. Amendment 104-A1 (approved 2026-12-18): a standing cap in premium requests for Copilot seats

**Status: approved.** `approved_by: operator (2026-12-18, PR #1304, revision 7 on 85180cc0a380)  # on the operator's words, choosing "Fix both, approve, residual stated (Recommended)"`, recorded by the orchestrator session that holds the operator's turn. The operator was asked, after red-team read t_0039 found two P0s in revision 6, whether to add both fixes and approve with the residual stated; this revision is that text. Cross-family red-team reads (OpenAI family, via Copilot): t_0013, t_0026, t_0030, t_0034, t_0037, t_0039, and the Copilot session's reads posted on PR #1304. Its P1s, including whether the 600-second seat clock bounds charging after a daemon crash, go to the build.

Revision 2 (2026-12-18) answers red-team read t_0013: a reservation per launch on the real route, settlement and restart rules, no effect at 0, no new ask, and the cap's limit stated.

Revision 3 (2026-12-18) answers red-team reads t_0026 and the Copilot session's read posted on PR #1304: a model with no multiplier of its own is refused, the meter keeps checkpoint, final and absent readings apart, the reservation is durable before the prompt and an unreadable ledger refuses, a settled entry ages from its settlement, a refusal is local to its launch, and `specs/132` §6.4's open question is answered.

Revision 4 (2026-12-18) answers red-team read t_0030: every launch reserves at least one premium request, since a listed 0 may be stale and the meter may be absent; a final reading below a checkpoint is unusable; an unsettled reservation holds until its latest charge time plus 24 hours, and a settlement that cannot be written refuses; the headroom time is when the refused launch would fit.

Revision 5 (2026-12-18) answers red-team read t_0034: a launch that ends without a usable meter pauses standing-consent Copilot launches until a meter reads or 24 hours pass, so a mispriced model cannot keep being admitted; a final below the highest valid checkpoint (not only the last) is unusable.

Revision 6 (2026-12-18) answers red-team read t_0037: only one standing-consent Copilot launch may be unresolved at a time, so parallel launches cannot each overspend before the pause; at startup every reserved entry counts as unresolved, so a restart keeps the pause; the highest valid checkpoint is kept in every case; AC 18 matches the pause.

Revision 7 (2026-12-18) answers red-team read t_0039: the unresolved state is a durable record apart from the counted amount, so a no-meter pause survives a restart; a final above the reservation pauses standing-consent Copilot launches for 24 hours; and the residual, an overshoot of at most one launch, is stated and was accepted by the operator.

**Authority.** The operator, 2026-12-18, verbatim: "we should be sure to give copilot a limit it understands — check if it can translate tokens to calls".

**Why tokens do not translate.** §5's cap, `[access] standing_foreign_tokens`, counts tokens over 24 hours. Copilot does not charge by token: a prompt costs the model's multiplier in premium requests (1 for a 1x model, 15 for a 15x model), whatever its tokens. The CLI reports two meters per run, `totalPremiumRequests` and `totalNanoAiu` (`specs/051` §2.4). Delphi carries them as `Event::Meter { premium_milli, nano_aiu }` (`harness.rs`) and records them in `harness.cost`. Spec 132 §6.4 keeps nano-AIU as the ledger and shows premium requests because the operator's plan screen shows them. Each model's multiplier is in the account's catalog (`model_catalog.rs`, `CatalogModel.multiplier`, an `Option`) and in the shipped seed table (`model_capabilities.toml`).

**What this cap is.** It counts premium requests as the CLI meters them, the unit the operator chose. It limits what Delphi's own standing-consent seats launch. It is not a ceiling on the account's AIU or money, and not on spend outside Delphi (`GOVERNANCE.md` §5.13).

**Amends `specs/132` §6.4.** Its third item says spec 104's standing consent stays in tokens and leaves a premium-request cap to its OD-6. This amendment answers that question with the operator's words above: standing consent is bounded in tokens and, for Copilot launches, also in premium requests. Nano-AIU stays the ledger, and a seat run on `operator_confirmed: true` is unchanged.

**Operator decision on the value** (2026-12-18, verbatim): "make it 16 premium requests just in case". The recommended ratified value is `standing_foreign_premium_requests = 16`, beside `standing_foreign_tokens = 1000000` ("1M tokens feels like a good limit", the same day). The operator ratifies both; an agent cannot.

**Change.**
1. **New setting:** `[access] standing_foreign_premium_requests`, a non-negative number of premium requests per 24 hours. The default is **0**: no extra cap, and nothing in this amendment runs (no multiplier lookup, no refusal, no new ask). Only the token cap applies, as today.
   - It lives in `[access]`, so it is read only from the ratified copy, like `standing_foreign_tokens` (§12 A4).
   - It joins `standing_foreign_tokens` in `RESTART_KEYS` (`boot.rs`): a ratified change takes effect at the next daemon start. Item 9 shows when a restart is pending.
2. **It applies to every standing-consent seat:** `ask_family`, a Panel's `foreign_seats`, and `host.review` (`request_review`), which also runs on standing consent (`service.rs`, `host_review`).
   - A seat run on `operator_confirmed: true` does not count against it, as with the token cap.
   - When `standing_foreign_tokens` is 0, standing consent is off and this setting has no effect.
3. **Reserve at each launch, on the real route.**
   - The ask's token reservation stays where it is (`standing_consent`, before the seats start).
   - The premium reservation is made at each launch of the Copilot CLI for a standing-consent task. It is made after the model is fixed and checked against the catalog (the launch already refuses a model the catalog lacks, `harness_run.rs`), and before anything is written to the CLI.
   - It is the higher of the model's multiplier × 1 and one premium request (1000 milli, the floor below): a standing-consent seat is one tool-less prompt.
   - Every launch Delphi makes is gated this way. That includes a retry (the empty-finish retry of `specs/128`), each batch of a `diff` read, and a failover into Copilot from another carrier.
   - **Ledger.** Entries go in `standing.rs`'s file, under its one lock (`GATE`), in thousandths (`premium_milli`, as `Event::Meter`), keyed `<task>/<launch n>`.
   - **Durable before the prompt.** The check and the reservation are one step under `GATE`, and the reservation is on disk (temp file, fsync, rename, fsync of the folder, as `lock::write_atomic` does) before anything is written to the CLI's stdin. A write that fails refuses the launch.
   - **An unreadable ledger refuses.** A missing file is an empty ledger. A file that exists but cannot be read or parsed refuses every standing-consent launch and seat, the token check included since it is the same file (today `standing::load` reads it as empty), with the reason `standing ledger unreadable`, logged once per daemon run. Nothing rewrites or deletes the file. Seats on `operator_confirmed` are not affected.
   - **The model's own multiplier, or none.** The reservation uses the selected model's own multiplier: the cached catalog's value for that model id and the shipped seed table's value for the same id, the higher when both list it. Another model's multiplier is never a bound for it. When neither lists a multiplier for that id (absent, or `None`), the launch is refused under item 4 as `no multiplier known`. No operator ask is added: the host may still ask for `operator_confirmed`, as §5 allows, and that path does not count against this cap.
   - **A floor of one premium request.** Every reservation is at least 1000 milli. This includes a model whose own multiplier is 0 or below 1. A cached or shipped multiplier can be stale, and no CLI version is known to always emit a final meter (Not verified), so a listed 0 is never a bound. Only a usable final reading (item 6) settles an entry below the floor. A model listed at 0 is reserved, not refused. The cost: at most 16 standing-consent Copilot launches are reserved at once under a cap of 16, until their readings settle.
4. **Refusal.** A launch whose reservation would take the last 24 hours' sum past the cap is not started.
   - Its seat ends `unanswered` with a fixed reason: `premium cap reached`, or `no multiplier known` for the case in item 3.
   - The answer's note gives the cap, what is settled, what is reserved, and when this launch would fit. That is the first time at which the entries still counting, each ageing out at its time under item 7, leave room for this launch's reservation. It is not the oldest entry's expiry, which may free too little.
   - A premium refusal is not a failover trigger. It never moves the seat to another carrier or a broader grant.
   - The refusal is local to that launch. A Panel, Council or `host.review` seat refused in a later round ends that seat `unanswered` for that round, under the venue's own round rules; earlier rounds' answers are kept. The job's token reservation is settled when the job ends, as today.
   - The ask's token reservation is settled to the tokens really used, as today, so a refused launch holds no tokens.
   - No card is raised and nothing is asked. The host may ask the operator for `operator_confirmed`, as §5 already allows.
5. **Both caps hold.** The ask fits the token cap at admission (§12 A2), and each Copilot launch fits the premium cap (item 3).
6. **Settle each launch from the meter.**
   - **Typed readings.** `Event::Meter` carries `kind: checkpoint | final` and `premium_milli` as an `Option`. A field that is absent, not a number or negative is `None`, never 0. The launch keeps its highest valid checkpoint through cancel, kill and end of stream.
   - A usable final reading with a value (`result.usage.premiumRequests`) replaces the launch's reservation, whether it is higher or lower, down to 0.
   - **A final below a checkpoint is unusable.** A final reading lower than the launch's highest valid checkpoint contradicts it. It is treated as no final reading and logged, and the entry keeps the higher of the reservation and that highest checkpoint. This holds until a live run on the ACP route shows that finals are authoritative and cover the same launch as its checkpoints.
   - **No meter pauses the cap.** A launch that ends with no usable final reading cannot be bounded: its model may be billed above its listed multiplier. After it, the daemon refuses every standing-consent Copilot launch with the reason `premium charge unbounded` until either a usable final reading arrives for that launch or 24 hours pass from its `charge_by`, whichever is first. Seats on `operator_confirmed` are unaffected, and nothing asks. Stated limit: a model billed above its listed multiplier whose CLI does emit a final reading is settled by that reading; one launch without a meter can still spend above its reservation once.
   - **One unresolved launch at a time.** A standing-consent Copilot launch is unresolved from its reservation until a usable final reading for it is durably recorded, or until its `charge_by` plus 24 hours. While one is unresolved, a second standing-consent Copilot launch is refused before anything is written to its stdin, with the reason `premium launch unresolved`. Seats on `operator_confirmed` are unaffected, and nothing asks. This bounds an unmetered, mispriced charge to one launch at a time. The cost: standing-consent Copilot seats run one after another, not in parallel.
   - **A restart keeps the pause.** At startup, every entry still marked reserved might have reached stdin, so it is unresolved and pauses standing-consent Copilot launches as `premium charge unbounded` until a usable final reading for it is recorded or its `charge_by` plus 24 hours pass. A settlement that could not be written before a crash leaves its entry reserved, so the same rule covers it.
   - **The unresolved state is its own record.** Each entry carries `unresolved: true | false`, written durably apart from its counted amount. A launch that ends with no usable final reading is settled to its counted amount (item 6) and keeps `unresolved: true`, so the pause survives a restart. A late usable final for the same launch sets it to `false`, also on a settled entry, and may only raise its amount. The pause lifts when no entry is unresolved, or when the entry ages out at `charge_by` plus 24 hours.
   - **An overrun pauses too.** When a usable final reading is above the launch's reservation, the daemon refuses every standing-consent Copilot launch as `premium overrun` for 24 hours from that reading. The pause is durable and survives a restart. Seats on `operator_confirmed` are unaffected, and nothing asks.
   - **Accepted residual (operator, 2026-12-18).** The cap is not a hard ceiling. Copilot reports a launch's real price only after the launch, so one mispriced launch can spend above its reservation, and the cap can be overshot by at most that one launch. After it, standing-consent Copilot launches pause, as above. The operator accepted this and approved the amendment, with the words "Fix both, approve, residual stated (Recommended)".
   - With no final value (the CLI died, was killed, reported only checkpoints, or the field was absent), the entry becomes the higher of the reservation and the highest valid checkpoint.
   - A reading of 0 premium requests with nano-AIU above 0, on a model whose multiplier is above 0, is treated as no reading and noted in the error log: absent is not zero.
   - A launch that ended before anything was written to the CLI's stdin (refused, or failed to start) releases its reservation to 0.
   - Settling acts only on an entry still marked reserved, as `standing::settle` does, so a second or late reading changes nothing.
   - A reading above the reservation is recorded as spend and logged. It refuses later launches until it ages out. Delphi cannot stop charges the CLI makes inside one prompt (`specs/051` §2.4: its limits are soft); that is this cap's stated limit.
7. **Window and restart.**
   - A reserved entry ages out at its `charge_by` plus 24 hours (below). When it is settled, its time becomes the settlement time, so a charge made late in a launch counts for 24 hours from the end of the launch. The window is 24 hours. This can only refuse more.
   - A launch is bounded by the seat clock (600 s), so a live reservation cannot age out while it can still be charged.
   - The ledger file survives a restart. A reserved entry carries `charge_by`: its reservation time plus the seat clock (600 s), the latest time its launch could still be charged. An entry still marked reserved, whether its launch is live or a crashed daemon left it, ages out at `charge_by` plus 24 hours, never at its reservation time plus 24 hours. This can only refuse more.
   - **A settlement that cannot be written.** The reserved entry stays on disk and keeps counting in full until `charge_by` plus 24 hours. The daemon holds the settled amount in memory and retries the write at the next ledger write. Until a write succeeds, it refuses every standing-consent Copilot launch with the reason `standing ledger unwritable`. Stated limit: an overrun above the reservation that was observed, logged and not persisted before a daemon crash counts only up to the reservation.
8. **Other carriers count 0.** A seat served by claude, agy, codex or ollama adds nothing to this sum.
9. **Shown where the token cap is shown.**
   - `delphi doctor` gives each cap's value in force and, when the ratified value differs, that value with "restart the daemon to apply". It also gives settled, reserved, and when headroom returns. For example: `[access] standing_foreign_premium_requests = 16 (in force): 4.33 settled, 1 reserved in the last 24 hours`. At 0 it says `no premium-request cap; the token cap alone applies`.
   - `mcp.get`'s `standing` object gains `premium_cap_in_force`, `premium_cap_ratified`, `premium_settled_24h`, `premium_reserved` and `premium_headroom_returns_at`. The last is the first time at which one premium request (the floor of item 3) would fit, and is absent when it fits now. A refusal's note gives the time for that launch's own reservation (item 4).
   - The consent note names the premium requests used today when a seat was Copilot's.
   - The console (§13 G4) is frozen (`specs/146`), so this amendment adds nothing to `ui/`. The app shows these numbers if it shows the token ones.
10. The setting goes in the schema (`schemas/config.schema.json`), `crates/delphi/config.example.toml` and `docs/reference/config.md`.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 1 | At 0, nothing runs: a Copilot seat with an unknown multiplier that fits the token cap runs, with no lookup and no ask. | `premium_cap_zero_adds_no_limit` |
| 2 | With the token cap at 0 and the premium cap above 0, there is no standing consent: today's refusal. | `token_cap_zero_turns_the_premium_cap_off` |
| 3 | A launch reserves the higher of its multiplier and 1. With settled 0.33-unit entries, a 1x launch that fits exactly runs, and one 0.001 over is refused and not recorded. A 0.33x launch reserves 1 until a usable final reading settles it to 0.33. | `copilot_launch_reserves_its_multiplier_and_is_refused_past_the_cap` |
| 4 | A premium refusal leaves only the tokens really used in the token ledger, starts no other carrier, and ends the seat `unanswered: premium cap reached`. | `a_premium_refusal_holds_no_tokens_and_does_not_fail_over` |
| 5 | Every launch is gated: a retry, a second diff batch and a failover into Copilot each reserve, and the second batch is refused when the first used the headroom. | `every_copilot_launch_is_gated` |
| 6 | Settling: a final reading replaces the reservation, fractions and amounts above it included; with no final reading the entry is the higher of reservation and highest valid checkpoint; 0 premium with nano-AIU above 0 keeps the reservation; a second reading changes nothing. Parser and settlement together: an absent or invalid field is `None`, not 0, and a run cancelled or ended after a checkpoint keeps that checkpoint. A final below the last checkpoint is unusable: a 1-unit checkpoint followed by a final 0 with nano-AIU absent keeps 1. | `settle_uses_the_final_meter_and_absent_is_not_zero`, `meter_parser_keeps_checkpoint_final_and_absent_apart`, `a_final_below_its_checkpoint_is_unusable` |
| 7 | A launch that wrote nothing to the CLI releases its reservation. | `a_launch_that_never_reached_the_cli_releases_its_reservation` |
| 8 | A model with no multiplier of its own in the catalog or the seed table is refused as `no multiplier known`, also when other models list one and when the CLI would report no final meter. With both listing it, the higher is reserved. | `a_model_without_its_own_multiplier_is_refused` |
| 9 | A catalog change after a launch changes no reservation; the meter settles it. | `a_catalog_change_after_launch_changes_no_reservation` |
| 10 | A non-Copilot seat counts 0 premium requests. | `a_non_copilot_seat_counts_zero_premium_requests` |
| 11 | Parallel reservations never pass the cap, also with settlements running between them. | `parallel_premium_reservations_never_pass_the_cap` |
| 12 | A restart keeps the ledger, and a live reservation does not age out before its launch can end. A settled entry ages from its settlement time. A crash after the reservation and before stdin keeps the reservation; a failed reservation write refuses the launch. An unreadable or unparseable ledger refuses every standing-consent seat; a missing one is empty. A crash after stdin and before settlement keeps the entry until reservation + 600 s + 24 h, not reservation + 24 h. A failed settlement write keeps the reserved entry and refuses later launches as `standing ledger unwritable` until a write succeeds. | `a_restart_keeps_the_premium_ledger`, `a_settled_entry_ages_from_settlement`, `the_reservation_is_durable_before_stdin`, `an_unreadable_ledger_refuses_standing_seats`, `a_crash_left_reservation_holds_to_charge_by_plus_a_day`, `an_unwritable_settlement_refuses_and_keeps_the_reservation` |
| 13 | The value in force is the ratified one after a restart. An unratified edit has no effect, and a ratified change before a restart shows as pending. | `premium_cap_in_force_is_the_ratified_value_after_restart` |
| 14 | `delphi doctor` shows both caps, settled, reserved and when headroom returns. | `doctor_shows_both_standing_caps` |
| 15 | `mcp.get` carries the premium numbers of item 9. | `mcp_get_standing_carries_premium_numbers` |
| 16 | Schema, example config and reference list the key. | existing config docs drift test |
| 17 | A Panel seat and a `host.review` seat refused in Round 2 end that seat `unanswered`, keep Round 1's answers, and settle the job's token reservation when the job ends. | `a_round_two_premium_refusal_is_launch_local` |
| 18 | Stale zero: a model listed at 0 in both the catalog and the seed table, whose CLI reports no final meter (or only nano-AIU), reserves and keeps 1 premium request per launch. The first such launch pauses standing-consent Copilot launches (item 6), so the second is refused as `premium charge unbounded`. A usable final reading of 0 settles one to 0. | `a_stale_zero_multiplier_with_no_meter_still_reserves_one` |
| 20 | A model listed at 1x whose launch ends with no final meter: the next standing-consent Copilot launch is refused as `premium charge unbounded` until a usable final reading arrives or 24 hours pass after `charge_by`; an `operator_confirmed` seat still runs. Checkpoints 8, then 1, then a final 1 settle to 8. | `no_meter_pauses_standing_copilot_launches`, `a_final_below_the_highest_checkpoint_is_unusable` |
| 21 | With one standing-consent Copilot launch reserved and unresolved, a second is refused as `premium launch unresolved` before its stdin is written; an `operator_confirmed` seat runs. After a crash with a reserved entry, the restarted daemon refuses standing-consent Copilot launches as `premium charge unbounded` until a usable final is recorded or `charge_by` plus 24 hours pass; the same after a failed settlement write and a crash. Checkpoints 8 then 1 then end of stream keep 8. | `one_unresolved_standing_copilot_launch_at_a_time`, `a_restart_keeps_the_unbounded_pause`, `the_highest_checkpoint_is_kept_without_a_final` |
| 22 | A launch ends with no final and is written as settled with `unresolved: true`; after a restart the next standing-consent Copilot launch is refused as `premium charge unbounded`; a late usable final clears it. A launch reserving 1 with a usable final of 15 makes the next standing-consent Copilot launch refused as `premium overrun` for 24 hours, also after a restart. | `the_unresolved_state_survives_a_restart`, `an_overrun_pauses_standing_copilot_launches` |
| 19 | With a cap of 16, an entry of 1 expiring first and one of 15 later, a refused 2-unit launch's note gives the later expiry, and `premium_headroom_returns_at` gives the earlier one. | `headroom_time_is_when_this_launch_fits` |

**Hours:** 14-16, as one slice (the typed meter, the strict and durable ledger, and the round tests add 2; the floor, `charge_by`, the unwritable-settlement refusal and the headroom time add 1).

**Not verified.**
- That one tool-less prompt is charged exactly its multiplier. Retries inside the CLI may charge more; item 6 records it after the fact.
- That every Copilot CLI version emits a final `premiumRequests` reading, and on every billing plan.
- That Copilot's AIU billing still reports premium requests at the published multiplier. I took this from `specs/051` §2.4 and `specs/132` §6.4, not from Copilot's documentation.
- Whether `[bridge.limits]` (`lock.rs`, "caps what one credential spends", `specs/154` §4.2) already caps Copilot spend and overlaps this setting. I did not read it.
- No live run of any path.
- Where Copilot's premium readings are parsed. The ACP prompt result (`harness.rs`, `COPILOT_ACP_PROMPT`) sets tokens only in the lines I read.
- `specs/132` OD-6's recorded answer; I read only §6.4, which leaves the question open.
