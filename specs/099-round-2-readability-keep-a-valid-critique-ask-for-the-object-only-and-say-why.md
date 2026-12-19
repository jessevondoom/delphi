---
id: spec-099-round-2-readability-keep-a-valid-critique-ask-for-the-object-only-and-say-why
title: "099: Round 2 readability: keep a seat's valid critique, ignore Markdown restatements, ask for the object only, repair once, and say why a reply was unreadable"
author: architect
timestamp: 2026-11-10T00:00:00Z
status: approved   # by the operator, 2026-11-10 ("build the round 2 fix first please yes") for the five-point fix the operator was shown, and again after it was merged and read ("approve spec 099 and spec 100", 2026-11-10).
approved_by: operator (2026-11-10; 099-A1 approved 2026-12-19, PR #1336, at 90c42c7d3, "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8")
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

   *Note, 2026-12-19: amendment 099-A1 (§8, approved 2026-12-19) changes this item.*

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

## 8. Amendment 099-A1 (approved 2026-12-19): pointer windows a seat can act on

**Status: approved** by the operator on 2026-12-19 (PR #1336, at 90c42c7d3), in their words: "approve 099-A1 at 90c42c7d3, 105-A11 at b77c7e440, 155 at 36deb6bb0 and 156 at 32a56d7a8". The rest of spec 099 keeps its approval of 2026-11-10; nothing in this section takes effect until the operator approves it. It amends §2 R3 item 2. An architect subagent drafted it on 2026-12-19 from lessons recorded by host sessions. The writer filed it, checked every code citation below at `main` a6c80e813, and revised it after a cross-family red-team read and a re-read (8.9). It applies to every Delphi install: the window, the notice and the pointer schema are the same everywhere.

### 8.1 Problem

R3 item 2 already describes the cut notice: each context pointer of a daemon seat's handoff shows at most a 400-line window (from line 1, or from the start of the range in its URI, `path#La-Lb`) and at most 256 KiB read, and a cut excerpt ends with a fixed line. Several things about it fail the reader it is written for, and the caller.

What is true at `main` a6c80e813:

1. **The notice names a tool the seat may not have.** `tools::read_pointer` (`crates/delphi-engine/src/tools.rs:1594-1624`) applies the window `POINTER_WINDOW_LINES = 400` (`:1627`) and the byte cap `MAX_READ_BYTES = 256 * 1024` (`:15`). `excerpt_cut_notice` (`:1631-1639`) ends a cut excerpt with `[excerpt cut: lines a to b of N; read the rest with read_file]`, or the byte form, which also ends `read the rest with read_file`. An `ask_family` seat is toolless: the tool description says "no tools beyond the pointers you give it" (`crates/delphi-engine/src/mcp_host.rs:947`). For that seat the notice's last words name a tool it does not have.
2. **The byte cap comes before the line window.** `read_pointer` reads at most the first 256 KiB of the file (`ctx.guard.read_file(path, MAX_READ_BYTES)`, `tools.rs:1599`; `pathguard.rs:412-415`) and only then selects lines from that prefix (`:1604-1623`). A range that starts past the prefix is refused as `line N is past the end of the file (M lines)`, where M counts only the lines read (`:1616-1618`). So a "next range" is not always reachable, and that refusal misstates the file's length.
3. **The cut exists only as text.** `read_pointer` returns `(String, Tier)` (`tools.rs:1594`). The receipt's `context_cut` comes from the carrier's byte budget alone: `prompt_budget::fit` and `fit.record(budget)` (`crates/delphi-engine/src/harness_run.rs:1192-1193`), written into `harness.started` (`:1244-1246`) and the seat's receipt (`:1868`; the field is `seat.rs:207`). The `ask_family` answer carries that same `context_cut` (`crates/delphi-engine/src/service.rs:2297`). A cut made by `read_pointer`'s line window or byte prefix appears in none of these, so the host does not learn that the seat saw only part of a file.
4. **An unknown pointer field is dropped without a word (traced).** Every tool that takes `context_pointers` advertises items of `{uri, reason}` with `additionalProperties: false`: `handoff_put` (`mcp_host.rs:628`, at most 20), `request_help` (`:675`, at most 10), `council_frame` (`:711`, 10), `council_open` (`:736`, 10), `request_council` (`:806`, 10) and `ask_family` (`:955`, 10). Nothing enforces it on either side:
   - The MCP process checks arguments against a schema for `propose_kb_page` only (`page_args`, `mcp_host.rs:185-220`, called at `:1710`). `ask_family` goes to `ask_job` (`:1740`, `:1806-1819`), which sends the arguments to the daemon as they came.
   - In the daemon, `host_ask_family` (`service.rs:2114`) builds the question with `host_rpc::council_proposition` (`service.rs:2137`; `crates/delphi-engine/src/host_rpc.rs:855`). That calls `pointer_lines` (`host_rpc.rs:530-532`), which calls `pointer_args` (`:535-549`). `pointer_args` reads `v["uri"]` and `v["reason"]` from each item and nothing else. `request_council` and `council_open` (`service.rs:1943`, `:1980`) and `council_frame` (`host_rpc.rs:915`) take the same path, and `request_help` takes it through `help_brief` (`host_rpc.rs:502-503`). `handoff_put` has its own parser, `handoff_from`, whose loop also reads only `uri` and `reason` (`host_rpc.rs:1541-1546`).
   - The pointer lines then go into the seat's question, are parsed back by `handoff::pointers_from_prompt` (`crates/delphi-engine/src/handoff.rs:219`), and are read with `tools::read_pointer` (`crates/delphi-engine/src/engine.rs:1748`).
   - So a pointer sent as `{uri: "x.md", reason: "...", lines: "401-800"}` is read as `x.md` from line 1. The seat sees lines 1 to 400, its notice says so inside its own context, and the host is not told. In a host session this was taken to mean the tool ignores ranges.
5. **The descriptions do not say how to pass a range.** `ask_family`'s description says "a pointer shows at most 400 lines" (`mcp_host.rs:947`) but does not give the `#La-Lb` form. `request_help`'s does (`:675`, `src/y.rs#L40-L120`).

### 8.2 Non-goals

- No change to `request_help`'s own excerpt path (`host_rpc::Excerpts`: 200 lines without a range, 12,000 characters an excerpt and 40,000 a request, `host_rpc.rs:551-555`), which already reports what it did not read.
- No new reading tool for seats. A toolless seat stays toolless.
- No change to how a Panel's host seats read pointers: they read with their own tools, and R3 item 2 already exempts them.
- No change to the read guard, taint or the byte cap. A pointer the guard denies stays an error and never appears as cut metadata.

### 8.3 Design

1. **The descriptions say how (first).** `ask_family`, `request_council`, `council_open`, `council_frame` and `handoff_put` each carry one sentence: "a range goes in the uri, `path#L401-L800`; one pointer shows at most 400 lines; a longer file takes several ranged pointers".
2. **An unknown pointer field is named, not refused.** A pointer item with a key other than `uri` and `reason` is still accepted and read exactly as today, so no existing caller breaks. The answer's preamble (item 6) carries one fixed line naming each ignored key, for example: ``pointer field `lines` was ignored; put a range in the uri, as path#L401-L800``. The key is shown only if it matches `[A-Za-z0-9_]{1,32}`; any other key is counted, not shown. The check is in the daemon, in `pointer_args` and in `handoff_from`, so it covers the MCP path and any other caller of the host socket alike; the MCP process adds nothing of its own. Refusal is OD-2, opt-in and later.
3. **`read_pointer` reports what it cut, and of which kind.** It returns, beside the text, a `PointerCut` or none:
   - `requested: (a, b)` as the caller asked (`b` absent when no range), and `shown: (a, b)` as returned;
   - **Complete lines first.** Only complete lines inside the 256 KiB prefix are reachable; a line that the prefix ends in the middle of is never shown, in part or whole.
   - `kind`: `line_window` when the 400-line window stopped and at least one further complete line of the request lies inside the prefix; `byte_prefix` only when no further complete line of the request can be reached, because the request goes on past the last complete line of the prefix. When both caps apply, the line window decides first: the caller pages with `next` through every reachable line, and only the last page reports `byte_prefix`;
   - `next`: on a `line_window` cut, the ranged URI of the next reachable lines, which always works. A `byte_prefix` cut has no `next`: the notice says that the rest of the file is past the read limit and cannot be reached through a pointer.
   - A range that starts past the last complete line of the prefix is reported as a `byte_prefix` cut with nothing shown, not as "past the end of the file".
   - Only what was omitted from the request is reported. A range that fits inside the window gets nothing.
   - The carrier-budget cut stays where it is (`context_cut`); it is a third kind and is not merged into this record.
4. **The notice fits the reader.** For a seat with no file-reading tool, the last line of a cut excerpt names no tool: `[excerpt cut: lines a to b of the lines asked for; this seat cannot read more; the caller can pass <next>]`, or for a `byte_prefix` cut, `...; the rest is past the 256 KiB read limit`. For a seat with a file-reading tool the line is unchanged. The reader kind comes from the seat's actual tool grant, not from an argument.
5. **The host is told first.** The seat's receipt gains `pointer_cuts: [...]` (the URI's path, the numbers and the kind; never file text). An `ask_family` or `request_council` answer, and the answer of a daemon-run foreign seat of `council_open`, carries in its preamble (item 6) one fixed line when any pointer was cut: `N pointer(s) were cut: <path> (lines a..b of the lines asked for; next: <next> | past the read limit), ...`.
6. **One preamble, in a fixed order.** Items 2 and 5 each add a line before the answer; neither replaces the other. The preamble is, in this order and each only when it applies: (a) the ignored-key line, (b) the cut line, then (c) a blank line and the answer. With neither, there is no preamble and the answer is byte-identical to today's.

#### 8.3.1 Should the window be raised? (recommendation)

- **The trade-off.** A seat's whole prompt must fit its carrier's byte budget (spec 131 S2): 150,000 bytes unless the operator sets `[harness.<cli>] max_prompt_bytes` (`crates/delphi-engine/src/prompt_budget.rs:15`). Over the budget, the fitter shortens the slices that came from pointers and records `context_cut`. Ten pointers of 400 lines of code are roughly 160 to 240 KB (an estimate at 40 to 60 bytes a line, not measured), already over the default. A wider window would move the cut from a visible line boundary to the byte fitter.
- **Recommendation.** Keep 400 lines. A wider window (up to 1,000 lines, only when the whole prompt fits the carrier's budget) is OD-1: opt-in through a config key, off by default, with the read guard, taint and the 256 KiB cap unchanged. Turning it on changes R3 item 2's "a 400-line window for a range", so this amendment must be approved first.

### 8.4 Simpler alternative considered

Only item 1: document the `#L` form in the tool descriptions and in the skills. It costs an hour and would have prevented the host session's mistake. It is not the whole answer because an ignored key would still be silent, the toolless seat would still be told to use a tool it lacks, a "next range" past the byte prefix would still fail with a misleading message, and the host would still not learn that a pointer was cut. Item 1 ships first, in slice S1.

### 8.5 Acceptance criteria

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-A1-1 | The five tool descriptions carry the `#L` sentence; the golden tool list is updated | `mcp_host::tests::pointer_tools_document_the_range_form` |
| AC-A1-2 | A pointer with `lines` (or any key other than `uri` and `reason`) is read exactly as without it, and the preamble's ignored-key line names it; a key outside `[A-Za-z0-9_]{1,32}` is counted, not shown; the same holds through `handoff_put` and through a direct host-socket call that skips the MCP process | `host_rpc::tests::unknown_pointer_keys_are_named_not_refused`, `service::tests::ignored_pointer_key_is_named_on_direct_ingress` |
| AC-A1-3 | `read_pointer` returns a `line_window` cut with a working `next` for a long file; a `byte_prefix` cut with no `next` for a range that reaches past 256 KiB; a `byte_prefix` cut with nothing shown, not "past the end of the file", for a range that starts past it; and none for a range inside the window | `tools::tests::pointer_cut_kinds_and_next_only_when_reachable` |
| AC-A1-3b | Both caps together: on a file of several thousand long lines whose 256 KiB prefix ends in the middle of a line, following `next` from line 1 shows every complete line of the prefix exactly once, no partial line, `line_window` on every page but the last, and `byte_prefix` with no `next` on the last | `tools::tests::both_caps_page_complete_lines_then_report_the_prefix` |
| AC-A1-4 | A toolless reader's cut excerpt names no tool; a reader with a file-reading tool keeps today's notice | `tools::tests::cut_notice_by_reader_kind` |
| AC-A1-5 | A denied pointer produces its error and no `PointerCut` | `tools::tests::denied_pointer_is_not_cut_metadata` |
| AC-A1-6 | The receipt carries `pointer_cuts` with paths, numbers and kinds only, and an `ask_family` answer with a cut pointer carries the fixed cut line; with an ignored key and a cut pointer together, the preamble is the ignored-key line, then the cut line, then a blank line and the answer | `harness_run::tests::receipt_records_pointer_cuts_without_text`, `service::tests::ask_answer_opens_with_the_cut_line`, `service::tests::preamble_order_keeps_both_notices` |
| AC-A1-7 (OD-1 only) | With the key on and room in the budget a ranged pointer shows up to 1,000 lines; without room, or with the key off, 400; the guard and the byte cap are unchanged | `tools::tests::window_widens_only_when_opted_in_and_within_the_budget` |

### 8.6 Verification Plan

| Item | How it is verified |
| :-- | :-- |
| AC-A1-1, AC-A1-2 | unit tests in `mcp_host.rs` and `host_rpc.rs`; a daemon test that calls the host socket directly |
| AC-A1-3 to AC-A1-5 | unit tests in `tools.rs` on fixture files of 300 lines, 1,000 lines and over 256 KiB (one whose 256 KiB prefix ends mid-line), and a guarded path |
| AC-A1-6 | a harness test with a fake carrier and an `ask_family` service test |
| Gates | `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .` |

### 8.7 Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| A1-S0 | this text | none | 2 |
| A1-S1 | the `#L` sentence in five descriptions; ignored keys named in the answer | AC-A1-1, AC-A1-2 | 2-3 |
| A1-S2 | `PointerCut` with its kinds and reachable `next`; the notice by reader kind; `pointer_cuts` in the receipt; the answer's first line | AC-A1-3 to AC-A1-6 | 6-8 |
| A1-S3 | the opt-in wider window, only if OD-1 is yes | AC-A1-7 | 4-6 |

### 8.8 Not verified

- Whether hosts other than Claude Code enforce `additionalProperties: false` on the client side before calling.
- That every carrier's `tools: readonly` grant for a `council_open` foreign seat includes a file-reading tool; A1-S2 reads the actual grant.
- That a 1,000-line window helps any carrier. Not measured.
- The 160 to 240 KB figure in 8.3.1 is an estimate.

### 8.9 Options considered and review

**Options.** (1) Document the range form only (8.4; shipped first as S1). (2) Refuse unknown pointer keys by name (the first draft): rejected after review, because it breaks any existing caller that sends extra keys, and a warning tells the caller the same thing. (3) Name ignored keys and report cuts by kind, with a reachable next range (chosen).

**Cross-family red-team read t_0003** (Copilot carrier, `gpt-6.2-sol`, verdict `changes`), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P0: the seat read stale code, because its pointers resolved against an outdated checkout | Not a defect of the text: every citation was checked again at `main` a6c80e813 and updated where lines moved. One earlier correction was itself wrong: `ask_family`'s pointer schema is at `mcp_host.rs:955`, as the architect had it, not `:960` |
| P0: refusing unknown pointer keys breaks existing callers | Changed: an unknown key is accepted, read as today and named in the answer's first line (8.3 item 2); refusal is opt-in and later (OD-2). Covers `pointer_args`, `handoff_from` and direct daemon ingress (AC-A1-2) |
| P1: the window reads a capped byte prefix before selecting lines, so a next range past it cannot work | Changed: `PointerCut` records the requested and shown bounds and the kind (`line_window`, `byte_prefix`; the carrier cut stays `context_cut`); `next` is offered only when reachable; only what was omitted is reported (8.1 item 2, 8.3 item 3, AC-A1-3) |
| P1: keep the wider window opt-in with guards, taint and byte caps unchanged; denied pointers are not cut metadata | Changed: OD-1 is an opt-in config key, off by default, guards and caps unchanged (8.3.1, AC-A1-7); a denied pointer yields no `PointerCut` (8.2, AC-A1-5) |

**Cross-family red-team re-read t_0009** (verdict: earlier P0s resolved, no new P0), and how each finding was handled:

| Finding | Handling |
| :-- | :-- |
| P1: with both caps, page complete reachable lines first and report the byte-prefix cut only when no further complete line can be reached; test both caps and a prefix that ends mid-line | Changed: 8.3 item 3 shows complete lines only, lets the line window decide first, and reports `byte_prefix` only on the last reachable page; new AC-A1-3b covers both caps and a mid-line prefix end |
| P1: items 2 and 5 both claimed the answer's first line | Changed: new 8.3 item 6 defines one preamble in a fixed order (ignored-key line, cut line, blank line, answer); AC-A1-6 tests the combined case |

No guard was added that a process with the operator's own reach could bypass: the change only makes what the seat saw visible to the caller.

### 8.10 Open decisions

| # | Decision | Recommendation | Reversible |
| :-- | :-- | :-- | :-- |
| OD-1 | An opt-in, budget-aware window of up to 1,000 lines | yes, as a config key off by default | yes |
| OD-2 | Refuse unknown pointer keys instead of naming them | not now; at most an opt-in strict mode after a release of warnings | yes |
