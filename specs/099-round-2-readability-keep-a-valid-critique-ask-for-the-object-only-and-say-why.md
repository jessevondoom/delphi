---
id: spec-099-round-2-readability-keep-a-valid-critique-ask-for-the-object-only-and-say-why
title: "099: Round 2 readability: keep a seat's valid critique, ignore Markdown restatements, ask for the object only, repair once, and say why a reply was unreadable"
author: architect
timestamp: 2026-11-10T00:00:00Z
status: approved   # by the operator, 2026-11-10 ("build the round 2 fix first please yes") for the five-point fix the operator was shown, and again after it was merged and read ("approve spec 099 and spec 100", 2026-11-10).
approved_by: operator (2026-11-10)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # the cause is read from the event logs of three Councils on one machine; the repair turn and the agy structured-output mode are untested
source_mission: 2026-11-10-session
tags: [spec, council, round-2, reader, red-team, agy]
---

# Spec 099: Round 2 readability

> **Status: approved by the operator, 2026-11-10.** Amends [`specs/003`](003-collaboration-and-council.md) §4.2 (the Round 2 reader). Builds on [`specs/089`](089-panel-hardening-from-e2.md) (the Panel's shape check and rejections) and [`specs/086`](086-outside-council-panel-and-host-subagents.md) (briefs and pointers). **Widens no authority**: it changes how a seat's own reply is read, and nothing a seat may do.

## 1. Scope and objectives

A daemon Council escalates when a seat's Round 2 cannot be read. For the red-team seat it has happened every time it was raised lately, and the cause is the reader, not the seat's silence.

**Evidence (Councils `t_0004`, `t_0005`, `t_0006`, 2026-11-10).** In all three, the red-team seat (a Gemini model through the `agy` carrier) returned a valid compact JSON critique first. It then wrote 26 to 38 KB of Markdown prose after it (25,908, 36,727 and 38,092 bytes; 112, 166 and 256 trailing lines). The daemon marked the whole Round 2 `unreadable` (`trailer.conflict = true`), and the Council escalated each time with "Red-Team's Round 2 could not be read". The architect and strategist (Claude) answered with the object only, about 2 KB, and were readable.

Two causes, both in `crates/delphi-engine/src/council.rs` (`critique_read`, `trailer_check`):

1. **A Markdown restatement reads as a conflict (`t_0004`).** A trailing line such as `**Recommendation:** **`PROCEED-WITH-CHANGES`**` starts with `RECOMMENDATION`, so it is read as a recommendation line. Its value, `** **`PROCEED-WITH-CHANGES`**`, does not parse, and an unparseable value counts as a disagreement with the first critique.
2. **A later JSON line that differs counts as a conflicting block (`t_0005`, `t_0006`: 1 and 8 such lines).** The seat re-emitted the object in its prose with slightly different finding titles.

The first critique was valid in all three. The earlier red-team Round 2 of `t_0002` was readable only because its trailer repeated the same block four times.

**What exists, so it is not rebuilt.**

- The reader of spec 003 §4.2: the first complete critique (an object, or the line format up to its first `ROUND 2 COMPLETE`) wins; an identical repeat is tolerated; a later block that differs makes the reply unreadable.
- Spec 089: a Panel's `council_submit` rejects a Round 2 of the wrong shape (two rejections, then the third is accepted and flagged unreadable).
- The `council.critique` event, which carries `trailer` counts (`bytes`, `lines`, `blocks`, `conflict`) and never the text.

### 1.1 Non-goals

- No change to the strictness of the **line-format** reader (§2, R1 point 2).
- No later block is ever merged into a kept critique.
- No new tool and no change to which seats sit.

### 1.2 Simpler alternative considered

Only tell the seat to be shorter. Rejected as the whole answer: the question of `t_0006` said "keep Round 2 under 600 words" and the seat still wrote 38 KB. The instruction stays, as part of R2.

## 2. The changes

### R1. The reader (built in the same pull request as this spec)

1. **Markdown tolerance**, in the first-block reader and in the trailer reader:
   - Emphasis marks (asterisk, backtick, underscore) around a `RECOMMENDATION` or `CONCUR` value are removed before it is parsed.
   - A colon may follow the closing emphasis (`**Recommendation**: PROCEED`).
   - `CONCUR` reads its first word: `false (blocked on 3 defects)` is `false`.
   - A restatement in a trailer whose value still does not parse is **prose**, not a conflict.
   - A restatement that parses and differs from the first critique is still a conflict.
   - A later block that restates the verdict and lists **no findings** contradicts none of the first critique's findings. A block that lists findings must list the same set. (Found while testing R1: without this, every prose restatement of the verdict was a conflict, because it listed no findings.)
2. **A structured reply keeps its first critique.** When a reply **starts with** a schema-valid object (the carrier's structured output) and a later block disagrees, the first critique stands instead of the whole reply being refused. Nothing from the later block is merged. `concur` is forced to `false`. One finding is added: `P1`, "the reply carried a conflicting block after the critique; it was dropped". The seat therefore cannot contribute to unanimity, the P1 appears in the verdict, and `conflict` is recorded in the event trailer.
3. **A line-format reply keeps the 003 §4.2 rule exactly.** With no leading object, a differing later block still refuses the reply.

The reason for the difference: the first object of a structured reply is the carrier's schema output, and what follows is the seat's own free prose, so an attacker cannot place text ahead of it. A line-format reply has no such anchor.

**A cost this accepts.** If a seat emits a draft object and then a different final object, the draft is the one that stands (flagged, no longer concurring), and the final one survives only in the record text. The P1 finding makes the operator look. R2's repair turn is the answer to this: it asks the seat for one object instead of picking between two.

This amends spec 003 §4.2 for structured replies. The amendment takes effect when this pull request merges.

### R2. Ask, and repair once (a separate pull request)

1. The Round 2 objective (`round2_objective` in `council.rs`) says that when the seat answers through the structured-output tool it sends nothing else (no restatement of the verdict, no second copy of the object), and keeps the whole reply under 600 words.
2. Every Round 2 seat is already given the critique schema (`critique_schema()`), so the `agy` carrier is already asked for schema output. The daemon still records any text after the first complete object, and ignores it for the verdict. Nothing changes here; whether the carrier can be made to emit nothing else is not verified (§7).
3. **One repair turn.** When a seat answered but its Round 2 could not be read (no critique, or a line-format conflict), the daemon starts one more span for that seat with a message of **fixed text** (`repair_objective`, which begins `COUNCIL, ROUND 2 REPAIR.`). Nothing the seat wrote is in the message. Its earlier reply is attached beside the Round 1 stances as a fenced context slice (`council/round2-unread/<role>`, capped at 6,000 characters, tier L3), so the seat can reformat it. The message tells the seat to do no new research and use no tools; that was a request, not an enforced limit, because the span ran under the seat's role scope; **since spec 128 S1 the span is toolless** (`run_seat_toolless`), so it is enforced. The turn runs inside the Council timeout and budget, and is skipped when the budget is already spent. A seat that declined or abstained is never asked. If the repaired reply reads, it replaces the first; otherwise the first stays and the seat is unreadable as today. The `council.critique` event carries `repair`: `repaired`, `failed`, or null when no repair was asked.

This follows the 089 Panel pattern (two rejections) but allows one turn, because a daemon Council seat is billed per call.

### R3. Say why (a separate pull request)

1. The `council.critique` event and the ruling card name a **cause** from a closed list: `conflicting_block`, `no_recommendation`, `empty`, `declined`, `abstained`. They show whether the first critique was kept ("kept; conflicting block dropped") or the reply was unreadable, with a pointer to the record section that holds the text.
2. **An excerpt that the cap cut says so.** The cap is in `tools::read_pointer`, which turns each context pointer of a daemon seat's handoff into a slice: 400 lines with no range, a 400-line window for a range, and 256 KiB of bytes read. When a cap cut the text, the slice ends with one fixed line: `[excerpt cut: lines 1 to N of M; read the rest with read_file]`, or, when the byte cap applied, a line that says so in bytes. A range the caller chose that fits inside the window gets no notice. The seats of Council `t_0006` read spec 098 only up to about its section 15.1 (line 400) and never said how much was cut. A Panel's seats read pointers with their own tools (`council_brief` attaches none), so no notice applies there.

   *Note, 2026-12-19: draft amendment 099-A1 (§8) proposes changes to this item. Until it is approved, this item stands as written.*

## 3. Authority invariants (what the tests prove)

1. The line-format reader refuses a differing later block, as before.
2. No later block is ever merged into the kept critique.
3. A kept-but-conflicted critique has `concur = false` and a `P1` finding, so it cannot produce unanimity.
4. The repair message is fixed text, contains nothing a seat wrote, and counts against the Council budget and timeout.
5. Trailer fields remain counts and lengths, never text.
6. The cause names in the event are from a closed list.

## 4. Slices (one pull request each)

| Slice | Content | Hours | State |
| :-- | :-- | --: | :-- |
| S0 | this spec | 4-6 | approved when its pull request merges (the same pull request carries R1) |
| R1 | the reader: Markdown tolerance and the kept first critique | 6-10 | built in this pull request |
| R2 | the object-only objective and the one repair turn (the `agy` structured request already exists) | 8-12 | built (stacked pull request) |
| R3 | the cause in the event and on the card; the cut-excerpt notice | 6-10 | built (pull request open) |

## 5. Acceptance criteria

Fixtures have the shape of the three real replies and generic synthetic text.

1. **Restatements read.** An object followed by prose that holds `**Recommendation:** **`PROCEED-WITH-CHANGES`**`, `**Concur:** **`false`** (blocked on 3 defects)` and `**Concurrence:** false` reads as that object, with `conflict = false`.
2. **A later differing object is kept-first.** An object followed by a later JSON line with different findings keeps the first critique, `concur = false`, one `P1` conflict finding, and `conflict = true`.
3. **A differing restatement is flagged.** An object followed by a Markdown restatement of `DO-NOT-PROCEED` is a flagged conflict, with the first critique kept.
4. **The line format is unchanged.** A line-format block followed by a differing block is refused exactly as before.
5. **An unparseable restatement is prose.** `Recommendation: see above` after an object changes nothing.
6. **The existing reader tests that guard the line format still pass.**
7. **R2:** a fake carrier that returns prose and then the object triggers the repair turn once, the second reply is read, the message is the fixed text, and the budget counts it.
8. **R3:** the event carries the cause and the card shows it; an excerpt cut by the cap says so.

## 6. Verification Plan

| Item | How it is verified |
| :-- | :-- |
| R1 | Unit tests in `crates/delphi-engine/src/council.rs` over the fixtures of section 5, items 1 to 6, run with `cargo test -p delphi-engine council::`. The existing strict-reader tests are kept for the line format and rewritten only for structured replies. |
| R2 | An engine test with a fake carrier (prose, then the object): the repair turn fires once, its text is asserted to be the fixed text, and the budget and timeout are charged. |
| R3 | An event test for each cause name; a ruling-card golden; a brief test that a cut excerpt carries the "lines 1 to N of M" notice. |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, and `delphi check spec` on this file. |

No slice here is verified by a live run. The three Councils above are the evidence, not the test.

## 7. Decisions and what is not verified

- **Decided by the operator, 2026-11-10:** build the Round 2 fix first.
- **Not verified:** whether the `agy` carrier's structured-output mode can suppress trailing prose (R2's tests use a fake model, not the carrier); whether one repair turn is enough; the token cost of the repair turn, which is a second full span for that seat (the red-team seat made 33 tool calls in one Round 2), so a repair is expensive until the "no tools" request is enforced or the span is resumed instead of restarted.

## 8. Amendment 099-A1 (draft): pointer windows a seat can act on

**Status: draft.** Not approved. The rest of spec 099 keeps its approval of 2026-11-10; nothing in this section takes effect until the operator approves it. It amends §2 R3 item 2. An architect subagent drafted it on 2026-12-19 from lessons recorded by host sessions; the writer filed it after checking every code citation below at `main` 3f1ec1fa7. It applies to every Delphi install: the window, the notice and the pointer schema are the same everywhere.

### 8.1 Problem

R3 item 2 already describes the cut notice: each context pointer of a daemon seat's handoff shows at most a 400-line window (from line 1, or from the start of the range in its URI, `path#La-Lb`) and at most 256 KiB read, and a cut excerpt ends with a fixed line. Three things about it fail the reader it is written for, and a fourth fails the caller.

What is true at `main` 3f1ec1fa7:

1. **The notice names a tool the seat may not have.** `tools::read_pointer` (`crates/delphi-engine/src/tools.rs:1594-1624`) applies the window `POINTER_WINDOW_LINES = 400` (`:1627`) and the byte cap `MAX_READ_BYTES = 256 * 1024` (`:15`). `excerpt_cut_notice` (`:1631-1639`) ends a cut excerpt with `[excerpt cut: lines a to b of N; read the rest with read_file]`, or the byte form, which also ends `read the rest with read_file`. An `ask_family` seat is toolless: the tool description says "no tools beyond the pointers you give it" (`crates/delphi-engine/src/mcp_host.rs:947`). For that seat the notice's last words name a tool it does not have.
2. **The cut exists only as text.** `read_pointer` returns `(String, Tier)` (`tools.rs:1594`). The receipt's `context_cut` comes from the carrier's byte budget alone: `prompt_budget::fit` and `fit.record(budget)` (`crates/delphi-engine/src/harness_run.rs:1192-1193`), written into `harness.started` (`:1244-1246`) and the seat's receipt (`:1868`; the field is `seat.rs:207`). The `ask_family` answer carries that same `context_cut` (`crates/delphi-engine/src/service.rs:2246`). A pointer cut by the line window or the byte cap of `read_pointer` appears in none of these. The host that asked reads an answer that does not say the seat saw only part of a file.
3. **An unknown pointer field is dropped without a word (traced).** Every tool that takes `context_pointers` advertises items of `{uri, reason}` with `additionalProperties: false`: `handoff_put` (`mcp_host.rs:628`, at most 20), `request_help` (`:675`, at most 10), `council_frame` (`:711`, 10), `council_open` (`:736`, 10), `request_council` (`:806`, 10) and `ask_family` (`:960`, 10). Nothing enforces it on either side:
   - The MCP process checks arguments against a schema for `propose_kb_page` only (`page_args`, `mcp_host.rs:185-220`, called at `:1709`). `ask_family` goes to `ask_job` (`:1739`, `:1805-1818`), which sends the arguments to the daemon as they came.
   - In the daemon, `host_ask_family` (`service.rs:2090`) builds the question with `host_rpc::council_proposition` (`service.rs:2105`; `crates/delphi-engine/src/host_rpc.rs:855`). That calls `pointer_lines` (`host_rpc.rs:530-532`), which calls `pointer_args` (`:535-549`). `pointer_args` reads `v["uri"]` and `v["reason"]` from each item and nothing else; any other key is ignored. `request_council` and `council_open` (`service.rs:1919`, `:1956`) and `council_frame` (`host_rpc.rs:915`) take the same path. `request_help` takes it through `help_brief` (`host_rpc.rs:502-503`), and `handoff_put` through `handoff_from`, whose loop also reads only `uri` and `reason` (`host_rpc.rs:1541-1546`).
   - The pointer lines then go into the seat's question, are parsed back by `handoff::pointers_from_prompt` (`crates/delphi-engine/src/handoff.rs:219`), and are read with `tools::read_pointer` (`crates/delphi-engine/src/engine.rs:1744`). `ContextPointer` (`handoff.rs:6-15`) has no `deny_unknown_fields`, but it is not what parses the MCP arguments.
   - So a pointer sent as `{uri: "x.md", reason: "...", lines: "401-800"}` is read as `x.md` from line 1. The seat sees lines 1 to 400, its notice says so inside its own context, and the host is not told. In a host session this was taken to mean the tool ignores ranges.
4. **The descriptions do not say how to pass a range.** `ask_family`'s description says "a pointer shows at most 400 lines" (`mcp_host.rs:947`) but does not give the `#La-Lb` form. `request_help`'s does (`:675`, `src/y.rs#L40-L120`).

### 8.2 Non-goals

- No change to `request_help`'s own excerpt path (`host_rpc::Excerpts`, 200 lines without a range, 12,000 characters an excerpt and 40,000 a request, `host_rpc.rs:551-555`), which already reports what it did not read.
- No new reading tool for seats. A toolless seat stays toolless.
- No change to how a Panel's host seats read pointers: they read with their own tools, and R3 item 2 already exempts them.

### 8.3 Design

1. **The notice fits the reader.** `read_pointer` learns whether its reader has a file-reading tool. For a toolless reader the last line reads `[excerpt cut: lines a to b of N; this seat cannot read more; the caller can pass path#L<b+1>-L<b+400>]`, and the byte form says the same in bytes. For a reader with tools the line is unchanged.
2. **The cut is structured.** `read_pointer` also returns a `PointerCut {uri, shown: (a, b), total, unit: lines | bytes}`, or none when nothing was cut. The seat's receipt gains `pointer_cuts: [...]`, holding the URI's path and numbers only, never file text.
3. **The host is told first.** An `ask_family` or `request_council` answer, and the answer of a daemon-run foreign seat of `council_open`, opens with one fixed line when any pointer was cut: `N pointer(s) were cut to their window; the seat did not see: <path> lines b+1..N, ...`, followed by what to pass next (`#L` ranges, up to 10 pointers a call).
4. **Pointer fields are refused by name.** Before anything is sent, the MCP process checks every `context_pointers` item of `ask_family`, `request_council`, `council_open`, `council_frame`, `request_help` and `handoff_put` against that tool's advertised item schema. An unknown key is refused with its name and the cure, for example: `invalid arguments: a pointer takes uri and reason, not lines; put a range in the uri as path#L401-L800`. The limits are read from `tools()`, as `page_args` reads them, so what is advertised and what is enforced cannot drift. The daemon's `pointer_args` refuses an unknown key the same way, so a caller that bypasses the MCP process gets the same answer.
5. **The descriptions say how.** `ask_family`, `request_council`, `council_open` and `council_frame` each carry one sentence: "a range goes in the uri, `path#L401-L800`; one pointer shows at most 400 lines; a longer file takes several ranged pointers".

#### 8.3.1 Should the window be raised? (recommendation)

- **The trade-off.** A seat's whole prompt must fit its carrier's byte budget (spec 131 S2): 150,000 bytes unless the operator sets `[harness.<cli>] max_prompt_bytes` (`crates/delphi-engine/src/prompt_budget.rs:15`). Over the budget, the fitter shortens the slices that came from pointers and records `context_cut`. Ten pointers of 400 lines of code are roughly 160 to 240 KB (an estimate at 40 to 60 bytes a line, not measured), already over the default. A wider window would not give such a seat more text. It would move the cut from a visible line boundary to the byte fitter, which may shorten the very slice the host cared about.
- **Recommendation.** Keep 400 lines as the default and fix the notice, the record and the refusal (items 1 to 5). Make the window budget-aware only as an option (OD-1): when the whole prompt fits the carrier's budget, a ranged pointer may show up to 1,000 lines; when it does not fit, the window stays at 400. This changes R3 item 2's "a 400-line window for a range", so it needs this amendment approved; a code change alone is not enough.

### 8.4 Simpler alternative considered

Only item 5: document the `#L` form in the four tool descriptions and in the skills. It costs an hour and would have prevented the host session's mistake. It is not the whole answer because an unknown key would still be dropped without a word, the toolless seat would still be told to use a tool it lacks, and the host would still not learn from the answer that a pointer was cut. Item 5 ships first, in slice S1.

### 8.5 Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A1-1 | A toolless reader's cut excerpt names no tool and names the next range | `tools::tests::cut_notice_for_a_toolless_seat_names_the_next_range` |
| AC-A1-2 | A reader with tools keeps the existing notice, in both units | `tools::tests::cut_notice_with_tools_is_unchanged` |
| AC-A1-3 | `read_pointer` returns a `PointerCut` for a line cut and for a byte cut, and none for a range inside the window | `tools::tests::pointer_cut_is_structured` |
| AC-A1-4 | The receipt carries `pointer_cuts` with paths and numbers only | `harness_run::tests::receipt_records_pointer_cuts_without_text` |
| AC-A1-5 | An `ask_family` answer with a cut pointer opens with the fixed line | `mcp_host::tests::ask_answer_opens_with_the_cut_line` |
| AC-A1-6 | A pointer with `lines`, or any key not in the item schema, is refused by the MCP process before the daemon is called, naming the key and the `#L` form; the daemon's `pointer_args` refuses the same pointer | `mcp_host::tests::unknown_pointer_field_is_refused_by_name`, `host_rpc::tests::pointer_args_refuses_unknown_keys` |
| AC-A1-7 | The four tool descriptions carry the `#L` sentence; the golden tool list is updated | `mcp_host::tests::pointer_tools_document_the_range_form` |
| AC-A1-8 (OD-1 only) | With room in the budget a ranged pointer shows up to 1,000 lines; without room, 400 | `tools::tests::window_widens_only_within_the_budget` |

### 8.6 Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| A1-S0 | this text | none | 2 |
| A1-S1 | refuse unknown pointer fields in the MCP process and the daemon; the `#L` sentence in four descriptions | AC-A1-6, AC-A1-7 | 2-3 |
| A1-S2 | the notice by reader kind; `PointerCut`; `pointer_cuts` in the receipt; the answer's first line | AC-A1-1 to AC-A1-5 | 5-7 |
| A1-S3 | the budget-aware window, only if OD-1 is yes | AC-A1-8 | 4-6 |

### 8.7 Not verified

- Whether hosts other than Claude Code enforce `additionalProperties: false` on the client side before calling. If any does, the stray `lines` key would have been refused there; the host session's report suggests its host did not.
- That a council_open foreign seat with `tools: readonly` has a file-reading tool in every carrier, so that the unchanged notice is right for it. A1-S2 decides the reader kind from the seat's actual grant, not from the argument.
- That a 1,000-line window helps any carrier. Not measured.
- The 160 to 240 KB figure in 8.3.1 is an estimate.

### 8.8 Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | A budget-aware window of up to 1,000 lines | yes, off by default for one release, then on | yes |
| OD-2 | Refuse unknown keys for pointers only, or for every tool's arguments | pointers only now; every tool in a later slice, since some hosts may add keys of their own | yes |
