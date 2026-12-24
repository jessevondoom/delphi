---
id: rewrite-the-council
title: "The Council"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, council]
---

# The Council

A Council is how Delphi puts one hard question to several specialists and returns one ruling. The daemon runs it. Each specialist (a **seat**) answers blind, then attacks the others' answers, and then the orchestrator writes the ruling. The daemon, not an agent, decides whether the seats agree, and it copies the open objections into the record word for word.

The operator raises a Council from the console with `/council`. A host agent, such as Claude Code, raises one with the MCP tool `request_council`. The ruling is advice: the operator decides.

The parts in order: convening and choosing seats, Round 1 (blind), Round 2 (critique), the ruling, and then the next steps or the operator's choice. The later sections cover who counts as heard, what the operator sees while it runs, what it costs, what a seat is sent and may do, and what is kept.

Terms:

| Term | Meaning |
| :-- | :-- |
| **Council** | The daemon Council (`venue: daemon`). Delphi runs every seat. |
| **Panel** | The host's version (`venue: panel`). The host runs the seats and Delphi holds the barrier; a foreign seat is run by Delphi. See "Panels and seats from other families". |
| **Family** | A model training lineage, not a vendor. |
| **Planned family** | The family the plan gave a seat, recorded in `council.started`. |
| **Served family**, **served model** | What the seat's receipt says answered. Once a receipt exists, the served value always wins over the planned one. |
| **Heard** | A seat that gave a usable answer, not merely one that ran (COUN-41). |
| **Record** | The Council's file, `missions/<id>/councils/NNN-<slug>.md`. |

[123/2#2, 123/2#3, 123/2#4, 003/4.1#4, 003/4.1#7]

## 1. Convening a Council

**COUN-1. Three fixed rounds.** `delphi-core` runs a Council as a deterministic state machine. Round 1 is blind stances in parallel. Round 2 is cross-examination. Round 3 is the synthesis: a ruling plus the Minority Report. A Council never has more than three rounds (two of deliberation plus synthesis), so agents cannot enter an endless polite argument. A flat group chat, where every agent reads one transcript, is not used: studies show its tokens explode, the first speaker anchors the rest, and it fails often. [003/1#5, 003/1.1#2, 003/1.1#3, 003/4#2, 003/4.1#5]

**COUN-2. Framing and seats.** The orchestrator frames the proposition. Whoever starts a Council in Delphi may name its seats: three to five different available roles, but not the orchestrator, which writes the ruling. Section 2 says which model family each seat gets. A Council raised by a host always has the three default seats: architect, strategist and red-team. A host cannot choose other seats or lenses. [003/4#3, 062/7.3#3, 123/6#7, 123/16#3, review:g3-c36]

**COUN-3. What each seat is for in Round 2.**

| Seat | Round 2 job |
| :-- | :-- |
| red-team | Attack failure modes and security flaws |
| strategist | Attack scope creep, timeline and return on effort |
| architect | Propose a structural synthesis, with a check that it can be built |

[003/4#3]

**COUN-4. Raised on demand, lowered only when the operator asks.** A seat sits at its role's default tier. `/council --tier frontier` raises every seat to that tier for this Council. The operator may also ask for a quick Council on smaller models. Its record labels the ruling as run on smaller models, so that a light ruling cannot pass as a full one. A quick Council is never the default, and it does not count as the required review of a spec unless the operator says so. `(decided, not built: today a request below a seat's default is refused)` Delphi never lowers a Council by itself. Without the operator's request, a seat steps down only through failover, when its model is unavailable. See "Choosing a model, and failing over". [003/4.2#4, review:g3-d19]

**COUN-5. `request_council`.** A host calls `request_council({ question, options?, context_pointers, stakes? })`. The question and context are untrusted input at the host's tier. Context goes as pointers, which are read as each seat's role; the host server names them in the proposition and does not read them. The call returns a Council id at once. [062/7.1#2, 062/7.3#3]

**COUN-6. The host Council's setting.** The daemon convenes it in the host session's own mission, `host-<session>`. The proposition is fenced and built from `question`, `options`, `stakes` and `context_pointers`. It names the registered projects. A repo-relative pointer is written `@project/<name>/<path>` when the file is inside a registered project. If several projects match, all are listed; if none does, a note says so. A pointer never reaches outside a project root. The Council id is the Council's task id. Councils are not rate-limited. [062/7.3#3]

**COUN-7. Extra arguments a host may pass.** The daemon checks them; the MCP schema states them.

| Argument | Values | Effect |
| :-- | :-- | :-- |
| `tier` | `fast`, `workhorse`, `frontier` | As the console's `--tier`: raises every seat. A lower tier is accepted only when the operator asked for it (COUN-4; decided, not built). Until then it is refused with the console's sentence. |
| `author_family` | a configured family name | The family that drafted the material. Red-team and strategist are kept off it. An unknown family is refused. |
| `require_families` | 1 to 3 | See COUN-8. |
| `earlier_rulings` | boolean, default `true` | See COUN-68. |

[123/6#2, 123/6#3, 123/6#4, 123/6#5, 123/6#6, 123/6#7, 123/16#3, 123/17#4]

**COUN-8. `require_families`.** If fewer families are usable than asked, the Council is refused at once, before anything is spent, with `seats_unavailable: only N model famil(y/ies) usable now; require_families asked for M`. A value of 4 is refused with a sentence that says why: only three seats sit. Otherwise the plan must seat at least M families, by moving seats onto unused usable families before Round 1. It never puts a critic on the author's family and never lowers a tier. The card says "require_families = M: met" or "NOT met". The argument can only refuse or label. The config key `[seats] require_families` applies to the Panel only. [123/6#6, 123/16#3, 123/11#5]

**COUN-9. Asynchronous.** `council_status(id)` returns the round and state. `council_result(id)` returns the ruling when it is done. With `wait: true`, `council_result` waits at most 25 seconds and the server sends MCP progress notifications meanwhile. No call blocks for the whole Council. [062/7.2#2, 062/7.3#3]

**COUN-10. States a host sees.**

| State | Meaning |
| :-- | :-- |
| `convening` | Accepted; the seats are being chosen |
| `deliberating` | Running; the answer gives the round |
| `decided` | A ruling exists |
| `needs_operator` | The Council escalated to the operator |
| `not_decided` | Too few seats answered |
| `failed` | The Council failed |
| `cancelled` | The Council was stopped before it ended |

The state and the ruling are read from the mission's log, so a daemon restart loses nothing, and only the session that raised the Council can read them. [062/7.3#3, review:g3-f22]

## 2. Which model family sits where

**COUN-11. Only configured families are planned.** A family is available when an endpoint of it is allowed and has a usable model. Each role gets the family that `role_family` gives it. A seat moves off that family only so that the Council spans two families, because `require_families` asks, or because of the spread below. With three or more usable families, a seat that shares a family with another moves to a family no seat holds yet, unless the operator chose two (`[seats] spread = "two"`). An endpoint with no role mapped to it may still sit idle. [131/7#3, 131/7#4, review:g3-f21]

**COUN-12. At least two families, and an independent red-team.** When two or more families are configured, each seat gets the best-fit model for its role from the capability matrix, under two constraints. The seats span at least two families, and red-team is never on the family of the proposal's author (the architect). One family served by two providers still counts as one. [003/1#5, 003/4.1#4]

**COUN-13. The author's family does not review its own work.** When a model family drafted the material, at least two critic seats (red-team and strategist by default) come from other families whenever those are configured. [003/4.1#6]

**COUN-14. One family still runs, and says so.** The Council is never blocked for lack of a second family, because access to several families cannot be assumed. The critics then use a different model of the same family from the one that drafted the material (another tier or version from the capability matrix). They share the author's model only if no other is configured. The verdict is labelled `homogeneous`, so the operator knows the diversity guarantee did not hold. The Minority Report notes that the author's family reviewed its own work. The operator may wait for a second family before approving. No refusal is added; a host that wants more uses `require_families`. [003/4.1#5, 003/4.1#6, 123/15#10]

**COUN-15. Seats that cannot prove their family.** A Codex `exec` run reports no served model, so its receipt's family is `unknown` and it never counts toward `require_families`, even when heard. A Copilot endpoint must name its model and set `family` to that vendor. An answer from a different model is a `model_mismatch` receipt, not a seat that sat. Codex and Copilot reader seats are read-only, get no Delphi tools and start at L0. [131/7#5, 131/7#6]

## 3. Round 1: blind stances

**COUN-16. The blind barrier.** During Round 1 the daemon holds each seat's answer in its own memory. Nothing is written to any path an agent can read or write. That includes `events.jsonl`: Round 1 events are buffered and appended only after the barrier releases. No seat can read a peer's stance until every seat has finished or timed out. This removes first-speaker anchoring. The barrier is daemon code, not a script or command an agent chooses to call. [003/4.1#2, 003/4#3]

**COUN-17. A seat that times out abstains.** A timed-out seat is recorded as `abstained`, and the barrier no longer waits for it. [003/4.1#2]

**COUN-18. Clean framing.** Round 1 seats get only the proposition and pointers. They do not get the orchestrator's preferred answer. They do not get earlier Council verdicts on the topic. A seat is also excluded from the passages that other agents get at start. Past Council records are left out of everything a Round 1 seat can search: the knowledge base, file search and remembered notes `(decided, not built: today the knowledge base search returns them)`. All of this keeps Round 1 blind, because a ruling is worth more when the first opinions are independent. The accepted cost: a seat may repeat ground already covered. If the question names a ruling, or the operator attaches one, the seats may read it. [003/4.1#3, 123/1#12, 123/9#4, review:g3-d18]

**COUN-19. Stances are not shown while the Council runs.** A status call stays fixed-form. The stances are on the decided ruling, in `seat_positions`. [123/10#3]

## 4. Round 2: critiques

**COUN-20. What a Round 2 seat gets.** It gets every Round 1 stance (at most 6,000 characters each), the pointers again, and any matching earlier rulings (section 11). It gets no tools (COUN-85). [003/4#3, 131/1.1#7, 123/9#4, 128/2~S1-A-seat-that-reads-p#2]

**COUN-21. What it returns.** It returns a structured critique: a recommendation, findings with a severity (`P0`, `P1` and lower), and whether it concurs. Every Round 2 seat is given the critique schema. The Round 2 objective says that a seat answering through the structured-output tool sends nothing else, neither a restatement nor a second copy, and keeps the whole reply under 600 words. [003/4.1#8, 003/4.1#10, 099/2~R2-Ask-and-repair-once#2, 099/2~R2-Ask-and-repair-once#3]

**COUN-22. Named options.** Options the caller supplies carry stable ids, `A` to `H`, in the Round 1 and Round 2 briefs. A Round 2 recommendation may name an id, and two seats naming the same id agree whatever their prose. A free-text `ALTERNATIVE:` that matches no id is a distinct position; there is no similarity matching. The ruling card lists which label each seat chose. [003/4.1#11]

### Reading the reply

**COUN-23. The first critique wins.** The reader takes the first complete, valid critique in a reply: an object, or the line format up to its first `ROUND 2 COMPLETE`. It drops what follows. An identical repeat is tolerated. No later block is ever merged into the kept critique, so an injected second object is never accepted. [003/4.1#9, 099/1.1#3, 099/3#3]

**COUN-24. Markdown is tolerated.** This holds for the first block and for what follows it:

- Asterisks, backticks and underscores around a `RECOMMENDATION` or `CONCUR` value are removed before parsing.
- A colon may follow the closing emphasis (`**Recommendation**: PROCEED`).
- `CONCUR` reads its first word: `false (blocked on 3 defects)` is `false`.

[099/2~R1-The-reader-built-in#3, 099/2~R1-The-reader-built-in#4, 099/2~R1-The-reader-built-in#5, 099/2~R1-The-reader-built-in#2]

**COUN-25. What counts as a conflict.** After the first critique:

| Later text | Read as |
| :-- | :-- |
| A restatement whose value does not parse (`Recommendation: see above`) | Prose, no conflict |
| A restatement that parses and differs | Conflict |
| A block that restates the verdict and lists no findings | No conflict: it contradicts no finding |
| A block that lists findings | Must list the same set, or it is a conflict |

[099/2~R1-The-reader-built-in#6, 099/2~R1-The-reader-built-in#7, 099/2~R1-The-reader-built-in#8]

**COUN-26. A conflict in a structured reply: kept and flagged.** When the reply starts with a schema-valid object and a later block disagrees, the first critique stands. `concur` is forced to `false`. One finding is added: `P1`, "the reply carried a conflicting block after the critique; it was dropped". The seat cannot contribute to unanimity, the P1 appears in the verdict, and the event records `conflict`. The accepted cost: if a seat sends a draft object and then a different final one, the draft stands, and the final survives only in the record's text. [099/2~R1-The-reader-built-in#9, 099/2~R1-The-reader-built-in#12, 099/3#4]

**COUN-27. A conflict in a line-format reply: refused.** With no leading object, a later block that differs in recommendation, `CONCUR:` or findings makes the whole reply unreadable. The reason for the difference: the first object of a structured reply is the carrier's schema output, and an attacker cannot place text ahead of it. A line-format reply has no such anchor. [003/4.1#9, 099/2~R1-The-reader-built-in#10, 099/2~R1-The-reader-built-in#11, 099/1.1#2, 099/3#2]

**COUN-28. Dropped text is counted, never stored in the event.** The `council.critique` event records in `trailer` only counts and lengths (`bytes`, `lines`, `blocks`) and `conflict`. [003/4.1#9, 099/1#11, 099/3#6]

**COUN-29. One repair turn.** When a seat answered but its Round 2 could not be read, the daemon starts one more span for that seat. It is one turn, not the Panel's two rejections, because each call to a Council seat is billed.

- The message is fixed text beginning `COUNCIL, ROUND 2 REPAIR.` and holds nothing the seat wrote.
- The seat's earlier reply is attached as a fenced slice, `council/round2-unread/<role>`, at most 6,000 characters, tier L3.
- The span has no tools.
- It runs inside the Council's timeout and budget, and is skipped when the budget is spent.
- A seat that declined or abstained is never asked.
- If the repaired reply reads, it replaces the first. Otherwise the seat stays unreadable. There is no second repair turn.

`council.critique` carries `repair`: `repaired`, `failed`, or null when none was asked. [099/2~R2-Ask-and-repair-once#4, 099/2~R2-Ask-and-repair-once#5, 099/3#5, 128/1.1#5, 128/2~S1-A-seat-that-reads-p#2, 128/2~S1-A-seat-that-reads-p#6]

**COUN-30. The cause is named.** The event and the ruling card name one cause from a closed list: `conflicting_block`, `no_recommendation`, `empty`, `declined`, `abstained`. They say whether the first critique was kept ("kept; conflicting block dropped") or the reply was unreadable, and point to the record section that holds the text. [099/2~R3-Say-why-a-separate#2, 099/3#7]

## 5. The ruling

**COUN-31. When a Council escalates.** The orchestrator does not decide whether there is a deadlock. The daemon escalates to the operator, as a structured decision gate, on any of these:

- an unresolved `P0`;
- conflicting recommendations in Round 2;
- a red-team Round 2 that could not be read;
- a red-team that does not concur and lists no `P0` or `P1`;
- a ceiling reached (COUN-55).

A `P1` is serious but does not block: it goes into the Minority Report and does not by itself send the decision to the operator. Another seat's unreadable Round 2 also goes into the Minority Report, and does not escalate. A Council in which fewer than two seats were heard is not an escalation: it ends as `not_decided` (COUN-42). [003/4.1#11, 003/4#3, 099/1#2, 131/3.4#5, 123/4#2, review:g3-c29, review:g3-c30, review:g3-c31]

**COUN-32. A decision and next steps.** The synthesis ends in a fixed shape that the daemon parses, because a verdict that ends in prose moves nothing forward:

```
DECISION: <what we do, in one sentence>
NEXT <role>: <one concrete step, for that role, in one sentence>
```

There are one to five `NEXT` lines, in order. [003/4.2#2]

**COUN-33. When it escalated.** The decision is `needs the operator: <the question>`. Each option has its own steps under a line `IF <the option's label, exactly>`. Labels match exactly before they match loosely, so `PROCEED` is not `DO-NOT-PROCEED`. Steps outside an option are dropped. [003/4.2#2]

**COUN-34. Bad or missing steps.** A step naming the orchestrator, or a role that does not exist, is dropped. If the arbiter gives no usable steps and the Council did not escalate, the open P0 and P1 findings become the steps, for the architect to resolve. The verdict is never only a description. [003/4.2#2]

**COUN-35. The Minority Report is required and copied by the daemon.** The record must contain `## Accepted Risks & Minority Report (Red-Team / Dissent)`; `lint_artifact`, the check that `delphi lint` runs on a Council record, rejects it otherwise. `delphi-core` fills the section by copying every unresolved `P0` and `P1` verbatim from the critics' Round 2 output. The orchestrator can add context, but cannot edit or drop an item. [003/4.1#7, 003/4.1#8, 003/4#3, review:g3-f20]

**COUN-36. No invented dissent.** If the critics raised no unresolved items, the section must read exactly `Unanimous — no unresolved P0/P1 (Red-Team concurs).`, which requires red-team's explicit `concur: true`. This removes the incentive to invent dissent to satisfy the linter. [003/4.1#10]

**COUN-37. The record and the event.** The record has a `## Decision and next steps` section. `council.verdict` carries `decision` and `steps`. The operator is shown the steps and how to start them. [003/4.2#3]

**COUN-38. `/follow` starts the steps.** `/follow` (`council.follow`) starts the last verdict's steps as ordinary tasks, one after the other, each with the Council's record to read. For an escalated Council, `/follow <n>` picks the option. The chain stops at the first step that is cancelled, fails or hands back to the operator. The same steps are not started twice without `/follow again`. [003/4.2#3]

**COUN-39. What a host gets.** The result is structured, not console layout: the decision, the options considered, each seat's position, the dissent verbatim from the record, the reasoning and the Council id. A ruling is advice to the host and binds nothing in the host. The record stays in the host mission for the operator to read. [062/7.3#2, 062/7.3#3]

**COUN-40. What a host may not do through a Council.** A host cannot approve an action, raise its own trust or start work. It cannot resolve a decision, except by relaying the operator's choice as COUN-64 allows. [123/11#2, 123/15#8]

## 6. Who was heard

A family counts only when one of its seats was heard. Before this rule, seats that failed or complained of a cut prompt still made the card say "two families met".

**COUN-41. Heard.** Round 1: non-empty text that is not a decline and not a complaint that the prompt was cut. Round 2: a readable critique. `council.stance` and `council.critique` carry `heard` and, when it is false, `why`: `declined`, `cut_complaint`, `unreadable`, `empty` or `abstained`. [131/3.4#4, 131/11#6]

**COUN-42. Fewer than two heard: not decided.** The Round 1 threshold counts heard seats. Below two, the Council ends as `not_decided`, with a sentence that names the seats and the cause, for example "the red-team's Round 1 says its prompt was cut". It is not reported as needing the operator, because there are no options to choose between. When a small local model fills a seat because nothing else could, its answer is labelled and does not count toward the two `(decided, not built)`. [131/3.4#5, review:g3-c29, review:g4-d28]

**COUN-43. Families are counted on heard seats.** `families`, `require_families_met` and `homogeneous` in the ruling come from the served families of the seats heard in Round 1. A seat heard only in Round 1 counts its family too, and the ruling labels it "round 1 only" `(decided, not built: today a seat must be heard in both rounds)`. The reason: its first answer was still an independent opinion, and Round 2 is skipped when the token ceiling is reached. A seat that ran but was not heard in Round 1 is listed under `seats_run_by_delphi` with `heard: false` and its `why`, and does not count toward families. Its tokens still count as spent. [131/3.4#6, review:g3-c33]

**COUN-44. The orchestrator is not a seat.** The synthesis writes a receipt too, but only the planned seats' receipts count for the families, the per-seat block and diversity. [123/16#5]

**COUN-45. Recognising a cut complaint.** A fixed matcher reads the first 1,200 characters of an answer, and skips one that is long or full of code. It looks for a `<truncated N bytes>` marker in a few spellings, "was truncated", "cut off", or "missing" next to "task", "objective" or "output contract". It reads English only; a complaint in another language falls under `unreadable` or `empty`. [131/3.4#3, 131/13#4]

**COUN-46. The truncation check for any carrier.** Codex, Copilot and Claude may print no marker, so a cut is suspected when any of these holds:

- the answer matches the matcher of COUN-45;
- the seat's reported `tokens_in` is under one quarter of `prompt_bytes / 4` (a starting ratio, to be tuned on recorded data);
- the answer says nothing about the task and no asked-for shape was found.

It sets `cut_suspected` on the receipt and the stance, and feeds `heard` and the failure line. It never changes a budget. [131/3.4#2]

**COUN-47. What `heard` cannot do.** It is derived by fixed matchers and the existing reader. It can lower a count; it never approves anything and never admits a seat, and a seat's words cannot make themselves count. It says who was heard, not who was right. [131/4#4, 131/8#9, 131/13#5]

**COUN-48. `ask_family` follows the same test.** A cut complaint or a decline is `unanswered` with the reason, not `answered`. [131/3.4#7]

## 7. What the operator sees

**COUN-49. Per seat, while it runs.** Each entry of `seats` in a `council_status` answer gives `family`, `model`, `family_source` and `tokens`, beside role, state, times and calls.

- `family` is the served family from the seat's receipts, otherwise the planned one. `family_source` is `receipt`, `plan` or `host-reported`.
- `model` is the served model of the seat's latest `agent.usage` event or receipt, or null.
- Family and model are checked as plain identifiers (letters, digits, `.`, `-`, `_`, `:`, `/`, at most 64 characters); anything else shows as `other`.

A status call stays fixed-form: it never carries text a model wrote. [123/3#2, 123/4#4, 123/1#6, 123/11#3]

**COUN-50. A held Panel seat.** Until the Round 1 barrier releases, a Panel seat that Delphi runs shows `waiting_on_barrier`, not `answered`. It shows `abstained` as soon as it abstains; an abstention carries no stance text, so this does not break the blind round. [123/17#3]

**COUN-51. The card.** The Council's card has a block "Seats (from the receipts)" with, per seat: served model, served family, carrier, round 1 parsed, round 2 readable, declined, and tokens. The header has a one-phrase summary with the family names: "seats on 2 families: anthropic, google". `seats_run_by_delphi` is built for both venues. The card is built from structured fields only; none of this ranks a seat or changes a decision. [123/3#3, 123/3#7]

**COUN-52. One family, said on its own line.** When the families are one, a line directly under the header says so:

- Council: "**One model family only** (`<family>`): the seats may share blind spots, and the diversity guarantee did not hold."
- Panel: "**One model family only** (`<family>`): every seat ran on the host's family. Treat a unanimous ruling as a quick check, not an independent review."

While a Council deliberates, its status carries `homogeneous` from `council.started`, so a host can say so before the card. [123/3#4, 123/3#5, 123/3#6]

**COUN-53. Why a seat failed.** An abstention from a timeout or an error names the family and endpoint: "no answer within 600s (family google, endpoint gemini-pro)". The endpoint comes from the seat's routing directive and last receipt, or, if it has no receipt, from the seat's last event in the task that names one. The error text kept on the stance is at most 300 characters and redacted. When cut, it ends "(cut; the whole error is in `delphi logs --mission <id>`)". A seat whose calls all fail comes back escalated, and its reason is treated the same way. The card's "Who sat" lists "`red-team`: abstained: <reason>". [123/5#2, 123/5#4, 123/16#4]

**COUN-54. The whole error is logged.** It goes to the error log at `error` level with the mission, task, role and endpoint, redacted. A timeout writes no entry, since it has no error text. [123/5#3, 123/16#4]

## 8. What it costs

**COUN-55. A token ceiling.** `[budget] council_budget_tokens` is the ceiling of one Council. The default is 400,000; 0 turns it off. It counts the input plus output tokens of every `agent.usage` event of the task. It is checked after Round 1, before the repair turn and before the synthesis. What happens at the ceiling depends on whether the operator is present:

- **Present:** the Council pauses, shows the tokens used, and lets the operator continue in one step `(decided, not built)`. Only a Council with the operator present can go past the ceiling.
- **Unattended:** it stops and escalates with "the Council token ceiling (N tokens) was reached after <step>; nothing was decided". The seats' answers stay in the record, so that the operator can finish the Council later without paying for them twice `(decided, not built)`.

Until the pause is built, every Council stops as an unattended one does. [123/4#2, 123/15#11, review:g3-d21]

**COUN-56. A money ceiling only when the operator sets one.** `[budget] council_budget_usd` has no default `(decided, not built: today the default is 20.0)`. A value set in `config.toml` is still checked. The reason: limits are in tokens or counts, and the token ceiling already covers a Council. The example config marks the key as kept for compatibility and names the token key first. [123/4#3, 123/16#6, 123/1#7, review:g3-c32]

**COUN-57. Spend shown while it runs.** `council_status` gives `tokens: {spent, ceiling}`, with a null ceiling when it is off. The progress line ends "; 62k of 300k tokens" when a ceiling is set, and "; 62k tokens" otherwise. For a Panel, `spent` counts only the seats Delphi ran, and `tokens.scope: "delphi_seats"` says so. The card's **Cost** line includes the ceiling: "62,000 of 300,000 tokens on Delphi's seats". [123/4#4, 123/4#5]

## 9. Following a Council from a terminal

**COUN-58. The command.** `delphi council watch [<council_id>] [--mission <id>] [--once] [--interval <secs>] [--home <dir>] [--workspace <name>]` follows a Council or Panel without relying on the host model to relay. It reads the mission's event log from disk, asks no daemon, calls no model and writes nothing. With no id it picks the latest Council or Panel, a running one if any, across the workspace's missions, host missions included. `--mission` narrows it. It is in the `CMDS` table. [123/7#2, 123/7#3, 123/7#7, 123/11#6, 123/1#14]

**COUN-59. What it prints.** First a header: id, venue, planned seats with planned family and tier, and the ceiling. Then every new fixed-form line as it happens (`HH:MM:SS role kind name`). A progress line (phase, tokens) follows every `--interval` seconds when anything changed; the default is 10, the range 2 to 300. Seat text is never printed. [123/7#4]

**COUN-60. How it ends.** It ends when the Council is decided, needs the operator, is not decided, failed or was cancelled. It prints only the state and the record's path, never the escalation or error reason, which may be model text. It exits 0. `--once` prints the current state and exits. [123/7#5, 123/16#7]

**COUN-61. Plain lines.** No spinner, and nothing redrawn in place. Colour appears only when the terminal supports it and `NO_COLOR` is not set. This is the reduce-motion rule. [123/7#6]

## 10. When the operator must choose

**COUN-62. An escalation raises a decision.** When a host Council or Panel escalates, the daemon raises one decision of kind `council` in the same mission, as `orchestrator`, through `decision_raised::admit`:

| Field | Value |
| :-- | :-- |
| title | "Council <n>: <the escalation reason>", the reason being fixed text |
| summary | the escalation and the record path |
| choices | the ruling's options, ids `opt_1` to `opt_5`, labels as offered, not reversible |
| recommendation | none |
| `related` | the Council's task id |
| tier | Amber |

The card of the escalated Council ends "Raised for your decisions pane as RD-00n in mission `<id>`". The cap of ten open decisions applies: when it is full, nothing is raised and the card says so. Only an escalation raises a decision; a ruling that decided raises none. [123/8#2, 123/8#4, 062/7.3#3]

**COUN-63. Console Councils do not raise one.** A Council run from the console ends in the console's own escalation flow. [123/8#5]

**COUN-64. A choice the host relays.** `council_choose` records `council.host_choice`. When that Council's decision is still open:

| Council | Effect |
| :-- | :-- |
| Delphi-orchestrated: a daemon Council, or a Panel in which, by the receipts, Delphi ran at least one seat on a family other than the host's | The choice **resolves** the decision. `decision.resolved` has `by: "host-relayed"`, `surface: "host"` and the host session, so the record shows it did not come from a console. |
| Same-family Panel: every seat on the host's family | The choice **resolves** the decision with the same fields, and the record also says that the Panel was one family `(decided, not built: today the decision stays open until the operator confirms it in Delphi)`. The label replaces a second question. |

The operator can reopen a decision resolved this way. The effect is still only `record`: nothing starts, and it never approves a spec, a merge or a card. The answer to `council_choose` says what happened and where the decision is. This covers only decisions of kind `council`; a host can resolve no other raised decision. [123/15#5, 123/15#6, 123/15#7, 123/15#8, 123/8#3, review:g3-d20]

## 11. Earlier rulings

**COUN-65. Which are shown.** When a Council starts, the daemon looks for up to two earlier Council records whose proposition headline shares the most words with this one. It compares lowercase words of four letters or more, without stop words. A match needs at least three words in common, and at least half of the shorter headline's words. Ties go to the newer record. No model is asked. [123/9#2]

**COUN-66. What is shown, and when.** From each, the Decision section and the Minority Report, at most 1,500 characters each, go in as a fenced slice labelled `council/earlier/<file>` at tier L3. They enter Round 2, the repair turn and the synthesis, never Round 1, which stays blind. For a Panel, only the moderator's Round 3 brief gets them. [123/9#3, 123/9#4, 123/9#5, 123/11#4]

**COUN-67. The record says so.** It lists the records under "Earlier rulings shown", and `council.started` lists their paths. [123/9#4]

**COUN-68. Turning it off.** `[council] earlier_rulings = false` turns it off everywhere. A caller of `council_open` or `request_council` can pass `earlier_rulings: false` for one call, whatever the config says. The record's front matter then has `earlier_rulings_off: by the caller`, and a daemon Council's `council.started` has `earlier_off: true`. A value that is not a boolean is refused before anything is recorded. Its use is an experiment whose runs must not see each other's rulings. [123/9#6, 123/17#4]

**COUN-69. Agents can search the records.** Council records stay untrusted and stay out of the zones a span starts from, so no span starts on model-written text. The search an agent calls (`kb_search`, and `search_kb` for a host) returns them, labelled as a Council record with venue, number, date, decided or escalated, and tier. The one exception is a Round 1 seat, whose searches leave them out (COUN-18). [123/15#9, review:g3-d18]

**COUN-70. Records stay in their project.** For both COUN-65 and a host's search, only records from missions the reader may see are used. A record of a mission with no project scope is shared. A record of a project's mission is shown only inside that same project, never in another. [123/16#8]

## 12. What a seat is sent

A command-line carrier can cut a long prompt without saying so. In one test the Antigravity CLI (`agy`) dropped the last 69,110 bytes of its prompt, and the task went with them. So Delphi counts the prompt and shortens file text itself. It says what it cut, and puts the task at both ends.

### Pointers

**COUN-71. What one pointer shows.** The daemon turns each context pointer into a context slice. A pointer shows at most 400 lines: from line 1, or from the start of a range in its URI (`path#La-Lb`). At most 256 KiB of the file is read. A Council question carries at most ten pointers. The window stays at 400 lines by default because a wider one would move the cut from a visible line boundary to the byte budget of COUN-75. A setting, off by default, allows a wider excerpt of up to 1,000 lines `(decided, not built)`. [099/2~R3-Say-why-a-separate#3, 099/8.1#7, 099/8.3.1#2, 099/8.3.1#3, 131/1.1#6, 128/2~S1-A-seat-that-reads-p#5, review:g3-c34]

**COUN-72. A cut excerpt says so.** The slice ends with one fixed line: `[excerpt cut: lines 1 to N of M; read the rest with read_file]`, or a line in bytes when the byte cap applied. A caller's range that fits the window gets no notice. This is for seats that Delphi runs. A Panel's host seats have their own file tools and can read past an excerpt. [099/2~R3-Say-why-a-separate#3, 099/8.2#4]

**COUN-73. Better pointer reports (approved, not built).** Today a cut line can name a tool the seat does not have, a range past the byte cap is refused with a wrong file length, and an unknown pointer field is dropped silently. The change:

1. **The tools say how.** `ask_family`, `request_council`, `council_open`, `council_frame` and `handoff_put` each carry: "a range goes in the uri, `path#L401-L800`; one pointer shows at most 400 lines; a longer file takes several ranged pointers".
2. **An unknown field is named, not refused**, because refusing it would break existing callers. The pointer is read as if the field were absent, and the answer names it: ``pointer field `lines` was ignored; put a range in the uri, as path#L401-L800``. A key is shown only if it matches `[A-Za-z0-9_]{1,32}`; any other is counted. The daemon checks, so every caller of the host socket is covered. [review:g3-c35]
3. **`read_pointer` returns what it cut**: `requested`, `shown`, `kind` and `next`. A partial last line of the 256 KiB prefix is never shown.

   | `kind` | When | `next` |
   | :-- | :-- | :-- |
   | `line_window` | The 400-line window stopped, and a further complete line of the request lies in the prefix. Decided first when both caps apply. | The URI of the next reachable lines |
   | `byte_prefix` | No further complete line of the request can be reached. A range that starts past the prefix is this kind, with nothing shown. | None; the notice says the rest is past the read limit |

   Only what was omitted from the request is reported. The carrier-budget cut stays separate, in `context_cut`.
4. **The notice fits the reader.** For a seat with no file-reading tool it is `[excerpt cut: lines a to b of the lines asked for; this seat cannot read more; the caller can pass <next>]`, or for `byte_prefix`, `...; the rest is past the 256 KiB read limit`. The seat's actual tool grant decides which form applies, not an argument. A seat that can read files keeps today's line.
5. **The host is told.** The receipt gains `pointer_cuts` (path, numbers, kind; never file text). The answers of `ask_family`, `request_council` and a daemon-run foreign seat of `council_open` carry `N pointer(s) were cut: <path> (lines a..b of the lines asked for; next: <next> | past the read limit), ...`.
6. **One preamble, in order:** the ignored-key line, the cut line, a blank line, the answer. With neither line, the answer is byte-identical to today's.

[099/8.3#2, 099/8.3#3, 099/8.3#4, 099/8.3#5, 099/8.3#6, 099/8.3#7, 099/8.3#8, 099/8.3#9, 099/8.3#10, 099/8.3#11, 099/8.3#12, 099/8.3#13, 099/8.3#14, 099/8.1#4, 099/8.1#5, 099/8.1#11, 099/8.9#5]

**COUN-74. What that change leaves alone.** The read guard, taint and the byte cap stay. A pointer the guard denies stays an error and never appears as cut metadata. A toolless seat gets no new reading tool. `request_help` keeps its own excerpt limits: 200 lines without a range, 12,000 characters an excerpt and 40,000 a request. [099/8.2#2, 099/8.2#3, 099/8.2#5]

### The prompt budget

**COUN-75. A byte budget per carrier.** `[harness.<cli>] max_prompt_bytes` limits a seat's whole prompt, system text plus user text. A carrier whose ceiling has not been measured gets the conservative default of 150,000 bytes; only a measurement or the operator's key replaces it. The default lives in code. Delphi reads the key from the ratified config and never writes it.

| Carrier | Key | Default |
| :-- | :-- | :-- |
| `agy` | `[harness.agy] max_prompt_bytes` | 150,000 |
| `codex-cli` | `[harness.codex] max_prompt_bytes` | 150,000 |
| `copilot-acp` | `[harness.copilot] max_prompt_bytes` | 150,000 |
| `claude-cli` | `[harness.claude] max_prompt_bytes` | 150,000, a ceiling no observed Claude prompt has approached |
| `api` | not a harness key | none: the provider rejects an oversize request loudly |

The token estimates in `carrier_plan.rs` are plan figures for the operator, not limits, and the budget does not read them. [131/3.2#2, 131/3.2#4, 131/3.2#5, 131/3.2#6, 131/3.2#7, 131/3.2#8, 131/3.2#9, 131/4#7, 131/11#2, 131/11#3]

**COUN-76. The prompt is counted before the CLI starts.** `harness.started` records `prompt_bytes`, `fixed_bytes` (system text plus the contract), `slice_bytes` and `slices`. The seat's receipt records `prompt_bytes`. [131/3.1#2]

**COUN-77. Over budget, only pointer text is shortened.** Each pointer slice is cut to a fair share of what is left, `(budget - fixed_bytes - stances_bytes) / slices`; a share a small slice does not use passes to the larger ones. The cut is from the end, at a line boundary, and ends with `[cut by Delphi: the carrier takes at most N bytes of prompt; lines 1 to K of M shown; ask for the rest with a pointer such as path#L<start>-L<end>]`. The system sections, the contract and peer stances are never cut. A cut never adds a caller's text or raises a trust tier. A prompt within budget is unchanged. [131/3.2#10, 131/4#2]

**COUN-78. A prompt that cannot fit never starts.** If the fixed text and stances alone exceed the budget, the seat abstains before any tokens are spent, with "the prompt cannot fit the carrier's budget (fixed text N bytes, budget B)". [131/3.2#10]

**COUN-79. A cut is reported, not a failure.** The receipt and `harness.started` carry `context_cut`: `{budget, prompt_bytes_before, prompt_bytes_after, slices_cut: [{label, kept_lines, total_lines}]}`, with labels and never contents. The card names a seat whose context was cut. `ask_family` and a Panel's foreign seat use the same function, and the `ask_family` answer carries `context_cut`. A cut can remove lines that mattered; a host that cares passes the lines it needs with `#L`. [131/3.2#11, 131/3.2#12, 131/13#3]

**COUN-80. The task at both ends.** For `agy`, `codex-cli` and `copilot-acp`, the prompt opens with a `task` section holding the objective and the output contract, and one fixed sentence saying the task is repeated at the end. The contract at the end is unchanged. A lost tail therefore still leaves the task. The head copy holds no context and is never larger than the contract. It is escaped like every section, so a caller's text cannot close it or forge another. Claude seats are unchanged. [131/3.3#2, 131/3.3#3, 131/3.3#4, 131/3.3#5, 131/3.3#6]

**COUN-81. Measuring the real ceiling.** The operator runs an extension of `delphi endpoints test --probe`. It sends no-tool prompts of 100, 150, 200 and 250 KB of filler with a code word at the very end, and records the largest size answered correctly and the smallest that was not. It costs about four calls, so it runs only on the operator's yes or the ratified standing consent. The record is keyed to the endpoint and the `agy --version`, and never writes config. It is trusted for as long as the `agy` gate record is, by the same constant in the code (`GATE_TTL_SECS`). A new version falls back to the default. The effective budget is then the smaller of the config key and 80 percent of the largest size answered. `delphi doctor` prints the budget and its source, for example "150,000, default, unmeasured". [131/8#3, 131/4#6, 131/11#7, review:g3-f18, review:g3-f37]

**COUN-82. A complaint never lowers a budget.** A model's words are not a measurement, so a complaint only makes `heard` false. The one use of a smaller budget is the single retry of COUN-88. [131/8#3, 131/3.4#2]

**COUN-83. Bytes stand in for the real limit.** If a carrier limits tokens, a dense prompt can still be cut under the byte budget. The probe measures plain filler only. [131/13#2]

## 13. What a seat may do

**COUN-84. Reading tools only.** A seat of a Council or Panel that has tools is offered only `read_file`, `read_doc`, `list_dir`, `search`, `kb_search`, `recall_memory`, `xenia_search` and `check`. Not offered: every `write_*` tool, `request_research`, `record_finding`, `raise_decision`, `record_change`, `note`, `suggest_rule`, `name_thread`, `propose_admin_action`, `request_test_authorization`, `inspect_system`, `flag_wrong` and `external_available`, nor dispatch, timers and connectors. The reason: no Council seat needs to write or to queue research into the project, and doing so once caused a good answer to be discarded. A call to a tool that was not offered is still denied. The `agy` native web tools stay; a seat that reads the web drops to L0. [131/3.5#2, 131/3.5#3, 131/3.5#4, 131/3.5#5, 131/4#3, 131/11#5]

**COUN-85. No tools once a seat reads its peers.** Round 2 and repair seats run with the handoff marked `toolless`: the mark is set before the seat runs and removed after, on every path out. The `agy` gate allows nothing, the bridge is empty, a Claude seat keeps only its structured-output tool, and the receipt lists no tools. The accepted cost: a seat cannot check a claim with a tool in Round 2, so a verification belongs in Round 1. An instruction alone was not enough; seats ignored it. [128/2~S1-A-seat-that-reads-p#2, 128/2~S1-A-seat-that-reads-p#3, 128/2~S1-A-seat-that-reads-p#6, 128/3#2, 128/1.2#2, 128/8#4]

**COUN-86. The synthesis seat.** It receives the Round 2 words as fenced data and keeps its read tools, so that it can check a fact before it writes the ruling. This is safe because its tools only read, and because the daemon, not this seat, works out whether to escalate and writes the Minority Report. [128/2~S1-A-seat-that-reads-p#4, 062/7.4#4, review:g3-d27]

**COUN-87. A host's Council is read-only from its first turn.** Every seat runs under the limits of a host-raised task: no write globs or write tools, `execute` cut, no connector tools, and a call to a tool it was not offered refused. The reason: a seat holding its role's write tools could write the very records that later moderators read. Round 1 and synthesis seats keep read tools, because pointers are read as each seat's role. The host mark is kept by mission and task id, so it narrows only the host's own task. Which tools a read-only task keeps is in "Where agents run, and the MCP server". [062/7.4#3, 062/7.4#4, 062/7.4#5, 062/7.4#6]

### Failed runs and retries

**COUN-88. One retry for an empty finish.** A run that ends with success, no structured answer and no words is `AnswerNotFound`, for any seat, with or without a schema. It is retried once, in a fresh process, when it used no tool that acts and enough of the seat's deadline remains (`RETRY_MIN_REMAINING`). The first run's usage is logged. A second one is final and the seat abstains.

- A run without a schema that used an acting tool and then ended without words counts as success: its work is in what it did.
- If the first answer was a cut complaint, the same single retry runs with half the carrier's budget. A second failure abstains.
- A timeout, a quota error, a guard failure and a second failure are never retried by this rule.

[128/2~S2-One-retry-for-an-em#2, 128/2~S2-One-retry-for-an-em#5, 128/3#4, 128/1.1#5, 131/3.4#9, 131/6#5]

**COUN-89. `harness.no_answer`.** It is written when a run ends as `AnswerNotFound`. It holds counts and names only: the result's `status`, the number and names of tool calls, the number and bytes of text events, `output_tokens`, whether `structured_output` was present, the exit code, `prompt_bytes`, `budget` and `gate_decisions`. If the CLI reports calls the daemon never decided, the gate's hook did not reach the daemon; this is the only way to tell that case from a cut tail without reading stderr. [128/2~S2-One-retry-for-an-em#4, 128/3#7, 131/3.4#8, 131/4#5]

**COUN-90. The failure says why.** The line is "the CLI finished without the answer that was asked for (prompt N bytes; budget B; K tool calls; M words)", with counts only. [131/3.4#8]

**COUN-91. Failures reach the log at its default level.** `harness_failed` is written at `error` for a failure and at `warn` only for a spent quota, and the check that gates it uses that same level. It carries the reason, the exit code and the redacted stderr tail. [128/2~S2-One-retry-for-an-em#3]

### The checkout guard and Delphi's own writes

The checkout guard notices when a registered project's `git status` changed during an `agy` seat's run. What then happens to the answer is one rule for Councils and Panels, in "Panels and seats from other families", section 12. In short: the answer is kept. If the seat could have made the change, the answer opens with a warning and does not count toward the Council's result until the operator accepts it `(decided, not built)`. The rules here stop Delphi's own research writes from being blamed on the seat. [review:g3-c39, review:g3-d25]

**COUN-92. A ledger of Delphi's own writes.** `research_record::write_atomic`, the one writer of `research/topics/<id>/` files, records each path it writes: absolute path, time, and the blake3 of the bytes. The ledger is process-wide and keeps the last 4,096 entries, none older than one hour. Only Delphi's own writer can add to it, never a tool a seat is offered. [128/2~S3-The-checkout-guard#2, 128/3#6]

**COUN-93. The guard subtracts the ledger.** A changed path is left out when the ledger holds it with a time at or after the seat's start **and** the file's current blake3 equals the ledger's. If those are the only differences, the run is kept. A path edited after Delphi wrote it, or one the ledger does not hold, counts as a change, and the answer is then handled as "Panels and seats from other families" says. `.claude/worktrees/` is also ignored, and no other prefix is: ignoring `research/topics/` whole would hide a seat that wrote there. [128/2~S3-The-checkout-guard#3, 128/2~S3-The-checkout-guard#5, 128/3#5, 128/1.1#3, 128/8#2]

**COUN-94. The writer's temporary file.** `write_atomic` notes its temporary file (`.<name>.<pid>.<n>.tmp`) before creating it, marked as temporary, with the hash of the bytes it will hold. It is left out when it still has exactly those bytes, or when it is gone. The name pattern alone excuses nothing. A half-written file does not match and counts, so the guard fails closed. [128/2~S3-The-checkout-guard#6]

**COUN-95. The guard says what it ignored.** `harness.checkout_guard` carries `own_writes_count` beside `ignored_count`, and a note such as "ignored 2 paths Delphi wrote itself". [128/2~S3-The-checkout-guard#4]

## 14. What is written down

**COUN-96. No secrets and no home folder.** One redaction runs before any of these reaches disk or the event log:

- every field of a Council, Panel or agenda record (question, decision, seats, stances, Minority Report, transcript), including the agenda that `propose_council_record` writes to `missions/agendas/<id>.md`;
- the text of `council.*` events that carry seat or moderator text.

Secrets are masked. The operator's home path becomes `~`, only where it is followed by `/` or ends the path, so `/Users/al` inside `/Users/alice` is untouched. A `file://` URL under home becomes `~/...`. Paths under the workspace root may be made relative to it; this is optional. The reason: a record with a home path cannot be shared until someone cleans it by hand, and it puts the operator's username in workspace files. [123/18.2#2, 123/18.2#3, 123/18.2#4, 123/18.2#6, 123/18.2#7, 123/18.2#8, 123/18.1#6]

**COUN-97. One helper.** The home step is one shared helper in `delphi-core`. It is not `elog::sanitize`, which also truncates and masks and is for logs only. [123/18.2#9]

**COUN-98. What it does not cover.** Records written before the rule are cleaned by hand. Other writers that quote model text (research records, findings, traces) are not covered. [123/18.5#2]

## 15. The scorecard (draft, not approved)

This whole section is a proposal and no permission to build.

**COUN-99. A join, not a store (draft, not approved).** The scorecard is computed on demand from existing daemon events, never from a span's own report. There is no store, no saved view and no `state.db`. `council.verdict` stays append-only and gains no field. A full score of seat accuracy is not proposed: there is no ground truth, and it invites the seats to play to the target. [078/0#2, 078/1#2, 078/2#2, 078/3#2, 078/5#2]

**COUN-100. What it shows (draft, not approved).** Per Council: seats, rounds used, cost, `family_diversity`, `homogeneous` and the choice.

- Cost is the sum of `cost_usd` over `agent.usage` events with the Council's `task_id`, with **no `mode` filter**. Seat usage is stamped `dag`, so a filter on `council` would return zero.
- Cost is shown beside `family_diversity` and `homogeneous`. The family rules apply whatever the cost, and the report never recommends fewer seats or families to save money.

[078/1#3, 078/2#2]

**COUN-101. The operator's choice (draft, not approved).** It is read from `council.followed {path, option, steps}` and joined to the verdict by `path`.

| Value | Meaning |
| :-- | :-- |
| `followed` | The option the Council's own resolution favours. The exact rule for "favours" is open. |
| `escalated_choice` | An offered option picked after an escalation. This is a success, not a failure. |

There is no `rejected` value, because no event tells a refusal from "not yet answered". [078/1#4, 078/1#5, 078/1#6, 078/1#7]

**COUN-102. No seat sees it (draft, not approved).** The scorecard is never in a prompt, because a score becomes a target. It is read-only and never alters the Minority Report. Counts of overrides and escalations are not targets. [078/3#2]

**COUN-103. Companions (draft, not approved).** `delphi council report` would print one line per Council, only if the join proves useful. A `/retro` footer would count `learn.*` events for the period: proposed, accepted, rejected, withdrawn. A recipe would count `span.taint` events by cause; it must not be published until slice S1 of spec 079 has passed. [078/1#7, 078/1b#2, 078/1b#3]

## Acceptance checks

| Check | Proves | Sources |
| :-- | :-- | :-- |
| During Round 1 no stance exists on disk or in any tool result an agent can reach. An agent with `read: ["*"]` and write access to `missions/**/councils/**` can neither see nor alter one. | COUN-16 | 003/5#2 |
| With three families, one served by two providers, a 4-seat Council spans at least two families, counts none twice, and keeps red-team off the architect's family | COUN-12 | 003/5#5 |
| A verdict without the Minority Report heading, or omitting an unresolved red-team P0 or P1, fails | COUN-35 | 003/5#6 |
| An empty Minority Report without red-team `concur: true` fails lint; so does one that differs from red-team's Round 2 P0 text | COUN-35, COUN-36 | 003/5#4 |
| An object followed by Markdown that restates the same verdict reads as that object, `conflict = false` | COUN-24, COUN-25 | 099/5#3 |
| An object followed by one with different findings is kept: `concur = false`, one P1, `conflict = true` | COUN-26 | 099/5#4 |
| An object followed by a restated `DO-NOT-PROCEED` that differs is a flagged conflict, first critique kept | COUN-26 | 099/5#5 |
| A line-format block followed by a differing block is refused | COUN-27 | 099/5#6 |
| `Recommendation: see above` after an object changes nothing | COUN-25 | 099/5#7 |
| Prose first, then the object: repair runs once, with the fixed text, inside the budget and timeout, and the second reply is read | COUN-29 | 099/5#9, 099/6#4 |
| The repair message and the Round 2 objective match their fixed text byte for byte | COUN-21, COUN-29 | 128/5#11 |
| The event and the card show each cause name; an excerpt cut by a cap says so | COUN-30, COUN-72 | 099/5#10, 099/6#5 |
| The five tool descriptions carry the `#L` sentence (approved, not built) | COUN-73 | 099/8.5#3 |
| A pointer with an unknown key is read as without it and the key is named; a key outside the pattern is counted; the same through `handoff_put` and a direct host-socket call (approved, not built) | COUN-73 | 099/8.5#4 |
| `line_window` has a working `next`; `byte_prefix` has none; a range that starts past the prefix shows nothing and is not "past the end of the file"; a range inside the window reports none (approved, not built) | COUN-73 | 099/8.5#5 |
| With both caps, following `next` shows every complete line of the prefix once and no partial line; only the last page is `byte_prefix` (approved, not built) | COUN-73 | 099/8.5#6 |
| A toolless reader's notice names no tool; a reader with a file tool keeps today's (approved, not built) | COUN-73 | 099/8.5#7 |
| A denied pointer gives its error and no cut record (approved, not built) | COUN-74 | 099/8.5#8 |
| The receipt's `pointer_cuts` holds paths, numbers and kinds only; the preamble keeps its order when both lines apply (approved, not built) | COUN-73 | 099/8.5#9 |
| Status names each seat's family (plan, then receipt) and model; the card has the per-seat block | COUN-49, COUN-51 | 123/14#2 |
| A one-family Council and a one-family Panel each print the one-family line | COUN-52 | 123/14#3 |
| An unattended Council over `council_budget_tokens` escalates with the token sentence and decides nothing; status shows `spent` and `ceiling` | COUN-55, COUN-57 | 123/14#4 |
| With the operator present, a Council at the ceiling pauses, shows the tokens used, and goes on after one step. An unattended one keeps the seats' answers in its record, and finishing it later does not run those seats again (decided, not built) | COUN-55 | review:g3-d21 |
| With no `council_budget_usd` set, no money ceiling is checked (decided, not built) | COUN-56 | review:g3-c32 |
| A timed-out seat's abstention names family and endpoint; a long error is cut at 300 characters with the pointer; the whole error is in the log | COUN-53, COUN-54 | 123/14#5 |
| `tier`, `author_family` and `require_families` reach the Council; an unmeetable `require_families` is refused before any event is written | COUN-7, COUN-8 | 123/14#6 |
| `delphi council watch --once` prints header, tail and state; on a live log it exits 0 when the Council ends; a marker in seat text never appears | COUN-58, COUN-59, COUN-60 | 123/14#7 |
| An escalated host Council raises one `council` decision with the ruling's options; a relayed choice resolves it for a Delphi-orchestrated Council. After a same-family Panel it also resolves it, is recorded as reported by the host and one family, and can be reopened (decided, not built) | COUN-62, COUN-64 | 123/14#8, 123/15#6, 123/15#7, review:g3-d20 |
| A matching earlier record appears in Round 2 and the synthesis, never in Round 1, and is listed in the record | COUN-65, COUN-66, COUN-67 | 123/14#9 |
| A Round 1 seat's knowledge base search, file search and memory search return no Council record; the same searches by another agent do; a ruling named in the question can be read (decided, not built) | COUN-18, COUN-69 | review:g3-d18 |
| A lower tier that the operator asked for runs, and the record says the ruling was run on smaller models; without that request no seat is planned below its default (decided, not built) | COUN-4, COUN-7 | review:g3-d19 |
| A seat answer with `$HOME/x`, `file://$HOME/x` and `$HOME` is written `~/x`, `~/x` and `~`; `/Users/alice2` is unchanged for home `/Users/alice` | COUN-96 | 123/18.3#2 |
| The same holds for an agenda, and a fixture token in it is masked | COUN-96 | 123/18.3#3 |
| `council.*` event payloads carry the redacted text, Round 2 included | COUN-96 | 123/18.3#4 |
| The doctor's links check (REV-SEC-05) finds nothing in a new record whose seats cite home paths | COUN-96 | 123/18.3#5 |
| On a fake `agy`, Round 2 and repair show `harness.started.gated = true` and empty `tools_offered`; the toolless mark is present while the seat runs and absent after | COUN-85 | 128/5#2 |
| A toolless Round 2 Claude seat with a schema returns its object through the structured-output tool | COUN-85 | 128/5#3 |
| An empty first run then a valid one gives a readable Round 2, one `harness.retry` with `attempt = 2`, and both usages; two empty runs abstain after one retry; under `RETRY_MIN_REMAINING` no retry runs | COUN-88 | 128/5#4 |
| A timeout, a quota error, a guard failure and a run that used an acting tool are not retried | COUN-88 | 128/5#5 |
| With `DELPHI_LOG` unset, a failed run writes one `harness_failed` with the stderr tail; a spent quota is `warn` and absent at `error` | COUN-91 | 128/5#6 |
| `harness.no_answer` carries the counts and no text | COUN-89 | 128/5#7 |
| A run during which Delphi's writer wrote a topic is kept, with `own_writes_count = 2` | COUN-93, COUN-95 | 128/5#8 |
| For a run the guard judges, a file the ledger does not hold, or one edited after Delphi wrote it, counts as a change; the same run with a ledger write does not | COUN-93 | 128/5#9, 128/5#10 |
| The ledger obeys its hash match, age bound and size bound | COUN-92 | 128/6#5 |
| `prompt_bytes` equals the bytes written to the CLI, on the event and the receipt, Claude included | COUN-76 | 131/9#2 |
| Under budget the prompt is byte-identical; each CLI carrier defaults to 150,000 and `api` to none; one carrier's key changes only that carrier | COUN-75, COUN-77 | 131/9#3 |
| A seat whose `tokens_in` is under a quarter of `prompt_bytes / 4` has `cut_suspected`, with no marker in its answer; one with matching tokens does not | COUN-46 | 131/9#3 |
| Ten 40 KB pointers for an `agy` seat fit the budget; every slice ends at a line boundary with the cut line; fixed text and stances are unchanged; `context_cut` holds no contents | COUN-77, COUN-79 | 131/9#4 |
| With fixed text over the budget the CLI is not started, the seat abstains with the reason, and no tokens are recorded | COUN-78 | 131/9#5 |
| With the last 70 KB removed, the objective and output contract remain; a caller's `</task>` or `<contract` is escaped; a Claude prompt is unchanged | COUN-80 | 131/9#6 |
| The pinned list of section tags includes `task`, and exactly one `<contract` appears | COUN-80 | 131/9#7 |
| A decline, each form of cut complaint and an empty answer are `heard: false` with the right `why`; a normal stance is `heard: true` | COUN-41, COUN-45 | 131/9#8 |
| The matcher does not tag a long answer about truncation or a code-heavy answer | COUN-45 | 131/10#6 |
| Two of three seats not heard gives `not_decided` and names them, with no decision raised; two heard deliberate | COUN-42 | 131/9#9, review:g3-c29 |
| A `P1` alone does not escalate and appears in the Minority Report. An unreadable Round 2 escalates for the red-team only. A red-team that does not concur and lists no `P0` or `P1` escalates | COUN-31 | review:g3-c30, review:g3-c31 |
| A second family that was heard only in Round 1 counts, gives `require_families_met = true` and is labelled "round 1 only"; one not heard in Round 1 gives false and `heard: false`, and its tokens still count (decided, not built) | COUN-43 | 131/9#10, review:g3-c33 |
| `ask_family` returns `unanswered` for a cut complaint and carries `context_cut` for a cut prompt | COUN-48, COUN-79 | 131/9#11 |
| A cut complaint is retried once at half the budget; a second one abstains; the failure line carries counts and no text | COUN-88, COUN-90 | 131/9#12 |
| A Round 1 seat's `tools_offered` is exactly the reading set; a call to another tool is denied; a span outside a Council is unchanged | COUN-84 | 131/9#13 |
| Round 2 seats stay toolless and the ledger tests still pass alongside the reading-only offer | COUN-84, COUN-85, COUN-93 | 131/9#14 |
| With a fake CLI that cuts at a known size, the probe records that size within one step, `doctor` prints the budget and its source, and another version's record is ignored | COUN-81 | 131/9#15 |
| Scorecard: a test Council's cost equals the sum of its usage rows and is not zero; `council.verdict` is byte-identical before and after the answer; each choice gives its value and no answer gives none; the report never reaches a seat; the `/retro` footer matches a manual count (draft, not approved) | COUN-99 to COUN-103 | 078/6#2 |
