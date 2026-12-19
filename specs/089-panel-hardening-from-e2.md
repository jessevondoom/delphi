---
id: spec-089-panel-hardening-from-e2
title: "089: Panel hardening from the E2 run: a server-side Round 2 shape check, honest question handling and confirmation, scorer and record fixes, agy seat reliability, and a matcher that can tell findings apart"
author: architect
timestamp: 2026-11-06T22:00:00Z
status: approved   # by the operator's instruction of 2026-11-06 ("begin work on the remaining slices"); OD-1, OD-2, OD-3 and OD-5 take the recommendations; P4b and the E3 run wait for the operator's explicit go (§10)
approved_by: "operator (2026-11-06); erratum §19 (idle clock): operator (2026-12-14, PR #1234, \"the revised erratum work is approved.\"); 089-A1 approved 2026-12-18, PR #1300, at f95c5d829a0a, \"approve […] 089-A1 (#1300), […]\""
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # evidence is one experiment (E2, 8 questions, one host); causes marked "known" were read in code, those marked "hypothesis" were not reproduced
source_mission: 2026-10-23-foundational-design
tags: [spec, council, panel, mcp, host-agents, reliability, measurement]
---

# Spec 089: Panel hardening from the E2 run

> **Amendment 089-A1 (approved 2026-12-18 by the operator, §20):** with complete gate evidence, a seat whose gate allowed no write outside its own worktree keeps its answer when another session changes the checkout; a seat whose gate allowed a command, and no write outside its own worktree, keeps it, flagged; a known write outside its worktree, and incomplete evidence, keep the guard.

> **Status: approved, 2026-11-06,** on the operator's instruction to begin work on the slices. That instruction did not answer the five decisions one by one, so this spec reads it as follows (§10): OD-1, OD-2, OD-3 and OD-5 take the recommendations; **OD-4 and the E3 run are not taken** and need the operator's explicit go, because one narrows a safety guard and the other spends about 1.5M tokens. P1, P2, P3, P4a and P5 may be built now; P4b and P6 wait.
> **Amended 2026-11-21:** OD-4 decided by the operator; the guard no longer discards a toolless seat's answer (§18).
> **Erratum 2026-12-14 (approved, PR #1234):** the idle clock becomes a per-CLI key; agy defaults to 900 s (§19).
> **Extends:** [`specs/086`](086-outside-council-panel-and-host-subagents.md) (the Panel, its skill and its S5 experiment), and its pre-registered experiment `dev/train/e2/` (`dev/train/e2/REPORT.md`, saved by PR #518, and `dev/train/e2/PREREG.md`). Reads [`specs/003`](003-collaboration-and-council.md) §4 and [`specs/047`](047-codex-harness-and-coverage.md) only where named.
> **Origin:** the E2 report (2026-11-06): verdict `INCOMPLETE`, and nine concrete defects and gaps, seven in the product and two in the measurement.

---

## 1. Scope and objectives

E2 asked whether a Panel run by a host's subagents is as good as a daemon Council. It could not say: only 4 of 8 questions qualified (6 needed), and the finding matcher matched nothing even between two runs of the same Council. What it did show, at a cost of 2.10M tokens, is a short list of defects that make both arms less reliable than they should be. This spec plans their fixes, in an order that spends as few model tokens as possible and measures each fix without rerunning E2.

It does **not** change the Panel's default (086 OD-1), the host-support wording (086 §15), or any authority rule. A Panel stays advice; nothing here lets a seat, a host or a ruling raise its own trust.

### 1.1 Non-goals

- No rerun of E2 as designed. A rerun (E3) is planned in §8 and needs its own pre-registration and the operator's go.
- No change to what a host may do, to the Minority Report rules (verbatim, line-start anchored, lint-checked) or to the deterministic escalation. A parse failure stays "unresolved", never "agreement".
- No new default tier, model or family.

### 1.2 Simpler alternative considered

*Fix nothing, and only reword the skill.* Rejected as the whole answer: three of the defects are in code (the server accepts an unreadable Round 2; the scorer disagrees with the records; the `agy` guard can throw away a good answer), and prose cannot fix them. It is kept as part of F2, where the cause is the host's behaviour.

---

## 2. Evidence (from `dev/train/e2/REPORT.md` and `data/`)

| # | Observation in E2 | Count | Cause |
| :-- | :-- | :-- | :-- |
| E-1 | The Panel's red-team seat ended its Round 2 reply in prose with no `RECOMMENDATION:` line; the server accepted it, parsed it as unreadable, and the Panel escalated | 4 of 9 Panel runs (q1 attempt 1, q1, q7, q8) | **Known.** `council_submit` stores any non-empty text; the shape is only checked later by `parse_critique`, when the seat can no longer fix it |
| E-2 | The moderator reworded the question and invented options and stakes | 1 of 9 | **Known** to be the host's behaviour; the skill does not forbid it |
| E-3 | The host never asked the operator the cost confirmation | 5 of 8 final runs | **Known.** The runs named a Panel explicitly; the skill says to confirm anyway |
| E-4 | `score.py` expects `venue: host` for a Panel; Panels write `venue: panel`; daemon records have no `venue` line | every Panel record | **Known.** A constant in the scorer, and no `venue` on a daemon record |
| E-5 | `request_council` refused a question over 2,000 characters | q8 (2,303) | **Known.** `MAX_QUESTION = 2000` in `host_rpc.rs`; the message does not say what to do instead |
| E-6 | The `agy`/Gemini red-team seat failed in 7 of 21 daemon sessions: 5 times "the CLI reported an error" after a 20-25 minute hang, 2 times "the agy run changed a project checkout; its output is discarded" | 7 of 21 | **Hypothesis**, see F4 |
| E-7 | The 0.5-Jaccard finding matcher matched 0 of 40 reference findings, for the Panel and for a Council against its own repeat | all 4 qualifying questions | **Known.** Whole-sentence word overlap; findings that say the same thing in different words fall below 0.5 (examples in the report: 0.45 and 0.35 for evident pairs) |
| E-8 | The Panel recommended GO on 8 of 8 questions, including two where both daemon runs said ALT; it escalated 8 of 8 | 8 of 8 | **Open.** Not a defect by itself; may be an effect of E-1 (a lost red-team critique removes the seat most likely to dissent). Only measurable after F1 |
| E-9 | `REPORT.md` was missing | once | Fixed by saving the report (PR #518) |

---

## 3. F1: the server checks a Round 2 reply's shape when it arrives (E-1, E-8)

**Problem.** A seat that writes a good critique in prose, as the red-team did in q7, has its work thrown away because nothing told it the closing lines were missing, and the Panel then escalates for lack of a "readable" critique.

**Change.**
1. In `panel_step`, a non-abstaining **Round 2** answer from a **host** seat (not Delphi's own foreign seat: Delphi cannot re-ask it without another model call, which is the `agy` retry of P4b) is run through `council::parse_critique`. If it does not parse, the call fails with an `INVALID_PARAMS` error that says what is wrong and quotes the exact closing lines required (`RECOMMENDATION:`, one `FINDING P0|P1|P2|P3 <title>` per defect, `CONCUR: yes|no`, `ROUND 2 COMPLETE`), and the seat's answer is **not** consumed: it may resubmit.
2. The Panel counts rejections per (seat, round). After **two** rejections the third submission is accepted as it stands and recorded as unreadable, exactly as today (so a stuck seat cannot block a Panel, and strictness downstream is unchanged). The stance event records `format_retries`.
3. The generated seat files (086 S3) end their round-2 instruction with the exact closing lines, and say that a reply without them is rejected.
4. Round 1 and the verdict (round 3) are not shape-checked: Round 1 is free text by design, and the verdict's steps already fall back to the open findings (003 §4.2).

**Not changed.** `parse_critique` itself, `decide`, the Minority Report and the escalation rule. A reply that never parses still escalates.

**Tests.** Unit: prose-only reply is rejected with the template in the message and is not stored; the corrected reply is accepted; the third attempt is accepted and flagged `unreadable`; an abstain is never rejected; rejection counts are per seat and round. Service test over the host socket: a Panel whose red-team first sends prose and then the shape reaches a readable Round 2 and no escalation. The seat-file drift test also checks the closing lines are present.

**Verification beyond tests.** One live Panel with a prose-prone question (q7's file in `dev/train/e2/data/records/q7.txt`), as a smoke test: the red-team's Round 2 is readable on the first or second submission. About 20,000 host tokens (E2's Panel cost); no Delphi tokens.

**Risk.** A host could loop on rejection; the two-rejection cap bounds it. A seat could learn to emit the template with empty content: the content is still the seat's, and an empty critique still shows as an empty critique.

**Size.** About 5 hours.

---

## 4. F2: the skill stops the moderator rewording the question and fixes the confirmation rule (E-2, E-3)

**Problem.** The moderator invented options and stakes in q1, and in 5 of 8 runs the host took "run a Panel" as the go-ahead and did not ask again, against the skill text.

**Change.**
1. The `delphi-council` skill and the `council_frame` description say: pass the operator's words as `question` exactly as given, add no options, stakes or framing the operator did not give, and if options would help, ask the operator for them. `council_open` records, as host-reported, whether options were given by the operator (`options_source: operator | host`).
2. **Confirmation (decision OD-1, §9).** Recommended rule: ask for a yes **only when the host is proposing a Panel the operator did not ask for, or when the Panel includes a foreign seat or stakes `high`** (the cases that spend something beyond the host's routine tokens). An operator who names a Panel has asked for one; asking again is friction the hosts already skip. `council_open` with `foreign_seat` requires `operator_confirmed: true` (host-reported, recorded in the stance events and on the card).
3. The card shows `options: from the operator | added by the host` so a reworded question is visible to the operator.

**Tests.** Skill text drift test (generated); a service test that `foreign_seat` without `operator_confirmed` is refused; the card shows the options source.

**Verification.** Reading the generated skill, plus the E2 headless harness (`dev/train/e2/data/` shows the exact `claude -p` setup) on two questions: the question in the record is byte-identical to the file, and no options appear that the file lacks. About 40,000 host tokens.

**Risk.** A host can still ignore the text; nothing server-side can see what the operator typed. This is stated in the skill and the card ("host-reported") and is not claimed to be enforced.

**Size.** About 4 hours.

---

## 5. F3: scorer and record consistency, and a useful limit message (E-4, E-5)

**Change.**
1. `score.py` expects `venue: panel` for a Panel (and `venue: daemon` for a Council); its constants and `test_score.py` follow. A mismatch stays a cross-check, not part of the rule.
2. Daemon Council records gain `venue: daemon` in their front matter, beside the Panel's `venue: panel` (the `front` string in `Engine::conclude`). The `council.verdict` event already carries `venue`.
3. The over-long-question error says: put detail in files and pass `context_pointers`; the question is at most 2,000 characters. The limit itself stays (086/062: a question is fenced content from outside).

**Tests.** `test_score.py` with a Panel and a daemon fixture; a record front-matter test; an error-text test.

**Size.** About 3 hours. No model tokens.

---

## 6. F4: `agy` seat reliability (E-6)

**What is known.** `harness_run.rs` (around line 883) compares `project_state` (the `git status` of **every registered project checkout**) before and after each `agy` run, and discards the seat's output if anything differs. It does not ask whether the seat changed anything: any other writer in that checkout during the run trips it, including an editor, another session's commit, a build, or in E2 the experiment's own progress commits. Seat timeouts are 600 s per seat per round (`council_seat_timeout`), so a failing seat can cost up to 20 minutes of wall time per Council (two rounds).

**Hypotheses, to be tested before any fix.**
- H-1: the two "changed a project checkout" failures were false positives caused by unrelated writes to the registered checkout during a 10-20 minute run.
- H-2: the 20-25 minute hangs followed by "the CLI reported an error" are `agy` stalling (no output) until the per-seat timeout, then failing. Possible causes: a quota or rate limit on the account (only one daemon ran `agy` in E2, one Council at a time, so concurrency is unlikely but not ruled out), or a protocol change in the installed `agy` (the doctor already reported `agy 1.5.1` has flags and a command with no disposition).

**Plan (diagnosis first, about 3 hours, then the fix slice).**
1. **Reproduce H-1 without a model call**: a unit test that runs the guard's before/after comparison around a fake `agy` that does nothing while a file in a registered project is touched; show the output is discarded. Then make the guard compare only what an `agy` run could have changed: the seat's own working directory, plus the registered checkout **restricted to the changes made while this seat ran by this process** (e.g. record the set of paths whose status changed and keep the guard for paths under the seat's cwd and the `.agents` gate), or take the before/after snapshot per project only for projects the seat's gate could reach. The exact rule is chosen after the reproduction, and the operator sees it before it is built (it touches a safety guard: spec 047 and 020).
2. **H-2**: run `delphi endpoints test --probe` for the `agy` endpoint on this machine; read `delphi logs` (the central error log records the reason, exit code and the redacted tail of stderr for a failed harness run: `specs/039`) for one failing seat run in a scratch home with `DELPHI_LOG=debug`; classify the stall. Add a **first-output watchdog** (a seat that has produced nothing for N seconds is failed early, not at 600 s) only if the logs show a stall, with N set from observed first-output times.
3. **One automatic retry** of a harness seat on a CLI error (not on a timeout, not on a guard failure), in a fresh process, tokens counted. This is decision OD-2 (§9).

**Not changed.** The guard stays for the cases it exists for (an `agy` run that really modifies a checkout). Its output-discarding behaviour on a real change is kept.

**Tests.** The reproduction test above (red before the fix, green after); a test that a real modification of the seat's cwd still discards the output; a watchdog test with a fake CLI that never prints; a retry test with a fake CLI that errors once.

**Verification.** After the fix, one Council on the E2 q4 question (which failed once before) with a deliberate unrelated `touch` of a file in the registered project during the run: the seat's answer is kept. About 110,000 tokens of the operator's.

**Risk.** Loosening a safety guard is the riskiest change in this spec. It is therefore the last code slice, behind its own review, and the diagnosis may show H-1 is false, in which case only the watchdog and the retry are built.

**Size.** Diagnosis 3 hours; fix 6 to 10 hours.

---

## 7. F5: a finding matcher that can tell findings apart (E-7)

**Problem.** A matcher that finds nothing between a Council and its own repeat cannot be used to compare anything.

**Change (no model tokens).**
1. Matcher v2, deterministic: normalise words (lowercase, strip punctuation, drop a fixed stop-word list); extract **anchors** (ids such as `D-2`, `H-008`, `§5.5`, `spec 071`, `P0`); two findings match if they share an anchor and their content-word Jaccard is at least 0.2, or their content-word Jaccard is at least 0.4; pairing is greedy and one-to-one as in v1. The thresholds are fixed before they are applied to any data.
2. **Validate before trusting it, on data E2 already produced, labelled post hoc:** (a) *agreement*: B1 against B2 on the same question should match a substantial share; (b) *negative control*: B1 of question *i* against B1 of question *j* (different questions) must match almost nothing. Report both. A matcher that passes (a) but also matches across questions fails (b) and is not used.
3. Re-score E2 with v2 as an **exploratory** table in a new file (`dev/train/e2/RESCORE.md`), clearly marked post hoc, never replacing the pre-registered verdict. It cannot turn `INCOMPLETE` into anything; it says whether a future experiment could work.

**Tests.** `test_score.py`: the three pairs quoted in the E2 report (0.45, 0.35 and 0.58 under v1) are scored; the cross-question negative control returns no matches on fixtures; thresholds are constants checked against this spec.

**Size.** About 5 hours. 0 tokens.

---

## 8. F6: an E3, only if the evidence supports it

**Condition.** F1, F3, F4 and F5 are merged and the F5 validation passed.

**Design sketch (a new PREREG before any run).** Six questions chosen by the same written rule as E2 (from the same pool, chosen before looking at outcomes), one Panel run on Claude Code, one daemon Council (B1) and one repeat (B2), matcher v2, the same decision rule shape with the thresholds restated, a per-run cap of 350,000 tokens and a total cap stated in tokens from E2's measured cost: a daemon Council costs 100,000 to 135,000, a Panel about 20,000 in the host. Rough budget: six questions at two Councils and one Panel is about 1.5 million tokens. A more frugal option is to run B2 on three questions only.

**Not decided here.** Whether to run it. It is the operator's go, as E2 was.

---

## 9. Slices (one per pull request)

| Slice | What | Size | Tokens | Depends |
| :-- | :-- | :-- | :-- | :-- |
| P0 | this spec approved; tracker entry | 1 h | 0 | operator |
| P1 | F1: server-side Round 2 shape check, seat-file closing lines | 5 h | ~20k host (smoke) | P0 |
| P2 | F3: scorer and record `venue`, limit message | 3 h | 0 | P0 |
| P3 | F2: skill wording, `operator_confirmed`, options source | 4 h | ~40k host (check) | P0, OD-1 |
| P4a | F4 diagnosis: reproduce H-1, classify H-2 | 3 h | ~110k (one Council, if H-2 needs a live run) | P0 |
| P4b | F4 fix: guard scope, watchdog, one retry | 6 to 10 h | ~110k (verification) | P4a, OD-2, operator review of the guard change |
| P5 | F5: matcher v2, validation, `RESCORE.md` | 5 h | 0 | P0 |
| P6 | F6: E3 pre-registration (the run is separate) | 6 h | 0 until the go | P1, P2, P4b, P5, operator |

Order: P1 and P2 first (small, deterministic, no operator decision); P5 in parallel (no tokens); P3 after OD-1; P4a early because its answer decides P4b; P6 last.

---

## 10. Decisions for the operator

**Status (2026-11-06):** OD-1, OD-2, OD-3 and OD-5 are taken as recommended. OD-4 is **open**: P4a (diagnosis, which changes no guard) goes ahead; P4b (changing the guard) needs the operator's explicit go after the reproduction is shown. The E3 run (P6) also needs an explicit go.

**Status (2026-11-21):** OD-4 is **decided** by the operator ("follow your recommendations"): the guard is narrowed by seat kind, not by timing (§18).


- **OD-1 (confirmation).** Ask for a yes only when the host proposes a Panel the operator did not ask for, or for a foreign seat or high stakes (recommended), or keep "always confirm" and make the skill and card say so more firmly? *Recommendation:* the former; E2 shows hosts skip the second ask anyway.
- **OD-2 (agy retry).** One automatic retry of a harness seat after a CLI error, tokens counted? *Recommendation:* yes, for CLI errors only.
- **OD-3 (question limit).** Keep 2,000 characters and improve the message and skill (recommended), or raise it? *Recommendation:* keep.
- **OD-4 (the guard).** May P4b narrow the `agy` project-checkout guard once the reproduction shows it fires on unrelated writes? It is a safety guard; the change would be reviewed before it is built. *Recommendation:* yes, after the reproduction. **Decided 2026-11-21** (the operator, verbatim: "follow your recommendations"; this reverses the decline of 2026-11-06 in §14): narrow the guard by seat kind only, as §18 describes.
- **OD-5 (E3).** Plan P6 now (a pre-registration, no tokens) and decide the run later? *Recommendation:* yes.

---

## 11. Authority and trust

- F1 adds a check that can refuse a host's submission; it grants nothing and removes nothing. The Minority Report, escalation and trust labels are untouched.
- F2's `operator_confirmed` and `options_source` are host-reported and displayed as such; neither raises trust nor satisfies a gate.
- F4 touches a guard that exists to keep an `agy` run from changing a checkout. It is reviewed on its own (OD-4) and keeps failing closed on a real change. Since 2026-11-21 (§18) it no longer discards the answer of a seat that holds no tool at all; a seat with any tool keeps the guard exactly as before.
- F5 and F6 run no model and take no action outside the repository.

## 12. Not verified

- Every cause marked "hypothesis" (F4's H-1 and H-2) was not reproduced.
- That a seat told its reply was rejected will fix it rather than repeat it: F1's smoke test is the first evidence.
- That the Panel's all-GO result (E-8) disappears once critiques are readable.
- Matcher v2's thresholds are a reasoned start, fixed before use, not tuned.

---

## 13. P4a result (diagnosis only; no behaviour changed)

P4a changed no guard, no timeout and no condition. It added two tests in `crates/delphi-engine/src/harness_run.rs` and read the code. No model, no real `agy`, no daemon Council was run, so H-2 is **not** classified here (see 13.3).

### 13.1 Facts read in the code

| | Fact | Result |
| :-- | :-- | :-- |
| (a) | For an `agy` run, `project_state` is `git status` of **every** entry of `engine.projects` (`harness_run.rs:487-488`), compared after the run (`harness_run.rs:882-887`); any difference sets `failure` with "the agy run changed a project checkout; its output is discarded" and `retryable = false`. It compares anything, not only what the seat could have changed: nothing ties a difference to the seat. What it captures (`worktree.rs:262-267`): `git status --porcelain -z --untracked-files=all` text, so tracked changes (index and worktree state letters), and every untracked path. Not captured: file contents (a file already modified and modified again looks the same), timestamps (a bare `touch` changes nothing), ignored files. A failing `git status` is captured as an error marker, so a change from ok to error (or back) also trips it. | **Confirmed** |
| (b) | `engine.projects` is the `[workspace] projects` list of the operator's `config.toml`, canonicalised once at boot (`boot.rs:31-47`, set at `boot.rs:334`). It is a daemon-wide list, fixed for the daemon's life: it does not depend on who raised the Council, so a Council from a host session or from the console guards the same set, which may be several checkouts and is typically the very checkouts the operator is editing. The seat's own cwd is an empty scratch directory (`harness_run.rs:490-497`), not a checkout. | **Confirmed** |
| (c) | `run_seat` wraps `run_span` in `tokio::time::timeout(council_seat_timeout)` (`council.rs:831`; 600 s at `engine.rs:103,169`, not configurable from `config.toml`). On expiry the future is dropped; the harness `Session` has `kill_on_drop(true)` (`harness.rs:1112`) and a `Drop` that sends SIGKILL to the whole process group (`harness.rs:1325-1332`), so the child **is** killed, not only abandoned. The seat then reads "no answer within 600s" (`council.rs:841`). There **is** an idle watchdog for harness seats: `harness_idle`, 300 s (`engine.rs:90,159`), applied to every `session.next` (`harness_run.rs:675`, `harness.rs:1265-1281`); it kills the process group and ends with "the <cli> CLI stopped responding and was killed" (`harness_run.rs:790`). It is an *idle* clock, reset by any event, including `agy`'s step updates; it is not a "first output" clock. | **Confirmed** (the question's premise "no watchdog" is not true; a first-output one is absent) |
| (d) | "the CLI reported an error: ..." is built at `harness_run.rs:772` from a CLI `result` event with `is_error` (the CLI's own error text, first 200 characters, else the subtype). A failed run is logged to the central error log (`harness_run.rs:889-898`) as component `harness`, code `harness_failed` (or `harness_exhausted` when quota), with `mission`, `task`, `span`, `harness` (program), `model`, `exit_code`, `stderr_tail` (redacted when read; piped only when the log level is `error` or lower, which is the default) and `reason: retryable|final`. | **Confirmed** |
| (e) | There is no retry of a harness seat on the same CLI. A *retryable* failure (CLI error before any tool was used) falls back to the family's API endpoints when one exists (`engine.rs:954-960`, event `harness.fallback`); otherwise the span escalates and the seat abstains. Nothing re-runs `agy`. | **Confirmed** (none) |

One finding that bears on H-2: a CLI error that arrives only after 20-25 minutes does not fit the code's own clocks. A stall with no events would end at 300 s with "stopped responding" (idle) and a seat is cut off at 600 s with "no answer within 600s". "The CLI reported an error" after 20-25 minutes needs either `agy` emitting events steadily (so the idle clock never fires) and then returning an error before 600 s, or the 20-25 minutes being the Council's whole wall time (two rounds, other seats, the fallback and the wait for the slowest seat) rather than one seat's. Which one is not known from E2's report; the logs below settle it.

### 13.2 H-1: reproduced

`characterization_an_unrelated_write_to_a_registered_checkout_during_an_agy_run_discards_a_good_answer` runs a fake `agy` that touches nothing and prints a good answer after two seconds, while the test (not the seat) creates a file in the registered project. The seat is escalated with "changed a project checkout" and its answer is discarded. A companion test shows the same run with no writer is kept. So H-1 is **reproduced at the level of the guard's logic**: the guard cannot tell a seat's write from anyone else's. That the two E2 failures were *in fact* caused by unrelated writes (the experiment's own progress commits, an editor) is consistent but still not proven by E2's data. The test passes today and documents behaviour that P4b is expected to change (it is named `characterization_` for that reason). The existing `an_agy_run_that_touches_a_project_checkout_is_discarded` (the seat itself writes into the project) already covers the case that must keep failing closed after any fix, and was not changed.

### 13.3 What the logs must show to classify H-2, and how to capture it

Per failing seat run, in `<home>/logs/delphi.log.jsonl`, the `harness_failed` entry gives the classification:

| Observed | Reading |
| :-- | :-- |
| `exit_code` set, `stderr_tail` mentions auth, quota, rate limit or 429 | account or quota problem, not a stall |
| `reason` "the CLI reported an error", short elapsed time between the `harness.started` event and the failure, empty stderr | `agy` returned a quick error; the 20-25 minutes were elsewhere (queueing, other seats, rounds) |
| elapsed time near 300 s and "stopped responding" | a true stall, the idle watchdog already catches it (add first-output only if first output is late but *not* idle) |
| elapsed time near 600 s and "no answer within 600s" | seat timeout, child killed by drop; `agy` was alive but slow |
| long elapsed time with step events (`delphi logs --level debug` and the mission's `harness.*` events) and a final error | `agy` was working and failed late: retry may help, a first-output watchdog would not |

The elapsed times come from the event log timestamps of the span (`harness.started` to `agent.usage` with `outcome: error`), which `delphi debug bundle --mission <id>` includes.

Commands (all exist in `docs/reference/cli.md`: `delphi logs` at line 495, `delphi debug bundle` at line 512, `DELPHI_LOG` at line 655), to run on a live scratch home with one Council that exercises the `agy` seat, using the operator's own tokens (about 110,000, spec 089 §9):

```sh
DELPHI_LOG=debug delphi --home <scratch> ...            # raise the log level for the daemon that runs the Council
delphi logs --home <scratch> --level warn --component harness --json --lines 200
delphi debug bundle --home <scratch> --mission <mission-id> -o /tmp/agy-bundle.zip
```

Run the Council only on a scratch home whose `[workspace] projects` is empty or a throwaway repository, so the guard cannot confound a hang with H-1.

### 13.4 Recommended fix design for P4b (a PROPOSAL; awaiting OD-4 and OD-2; nothing here is built)

1. **Guard scope (OD-4).** Keep the guard's fail-closed rule, but compare only what the seat could have changed. Recommended: take a content-aware snapshot (paths in `git status` plus a hash of each listed file) of each project **before and after**, and discard only when a path changed that was *not already changing independently*: sample the status again a short moment before the run's start and after its end, and treat a path as the seat's only if its state changed between the last pre-run sample and the first post-run sample *and* the seat's process group was alive at the time (the run has one process group, `harness.rs` `pgid`). The pure form of this is weaker than the present guard (a concurrent unrelated writer and a real seat write are indistinguishable by status alone); the stronger alternative is to make the seat unable to write at all (OS sandbox, deny-write on registered checkouts, if the existing execution sandbox can be applied to a harness process; not checked in P4a) and then drop the status guard for read-only roles to an advisory event. Risks: the first form can miss a real seat write that coincides with an unrelated one in the same file; the second depends on the platform sandbox (off on some hosts) and is a larger change. Choose with the operator.
2. **First-output watchdog.** Only if 13.3 shows a late-first-output stall (not a quick error, not an idle stall, which the 300 s idle clock already kills). Enforced in the same place as the idle clock: a first-event deadline in `Session::next` (`harness.rs:1265`), set from the observed first-output times (for example 3x the p95), implemented as a shorter `idle` argument for the first call from `harness_run.rs:675`. The child is killed through the same `Session::kill` (SIGKILL to the process group). Risks: a legitimately slow first token (a large context) is killed early and the seat abstains; the value must come from observation, not a guess.
3. **One retry on CLI error (OD-2).** Only for a `result` error that is not quota-exhausted, not a guard failure and not a timeout, before any tool was used (already the `retryable` flag, `harness_run.rs:772`), in a fresh process, tokens counted, event `harness.retry`. Place it in `run_harness`'s caller (`engine.rs:954`) before the API fallback. Risks: double the tokens on a persistent failure; a rate limit made worse by a immediate retry (so add a short fixed delay), and a retried run lengthens the seat within the same 600 s budget, so the retry needs the *remaining* time, not a new 600 s.

Everything in 13.4 waits for the operator's explicit go on OD-4 (spec 089 §10); P4a does not presuppose it.

---

## 14. P4b result (retry and a clearer message; the guard is unchanged by decision)

**Operator decisions, 2026-11-06.** OD-4 (narrowing the checkout guard) is **declined** (superseded 2026-11-21: see §18). The guard keeps deciding exactly what it decided: its conditions, `retryable = false` and the tests that pin it are untouched. Reasons: the verified-gate path that would make a narrower guard safe is not active by default; the change would loosen a safety check for a benefit the default configuration does not get; and only two of the seven E2 failures plausibly came from it, which is unproven. The first-output watchdog is **deferred**: the logs show no first-output stall, and no timeout changed.

**Built.**
- **One retry** of an `agy` Council or Panel seat. It lives in `Engine::drive` around the harness run (`engine.rs`), inside the one span, so there is one node, one set of `injected`/`schemas` entries and one outcome for the seat; `run_seat` records the seat's deadline in `seat_deadlines`, keyed by handoff id, and removes it when the seat ends. The failure is typed (`HarnessErr.cli_error`), not matched on text. Conditions, all required: the CLI is `agy`; the run ended on the CLI's own `result` error; it is not a quota/exhaustion error; the seat used no tool at all (not even a read-only one); the guard did not fire (a guard failure is never `cli_error`); and at least 10 s (`RETRY_MIN_REMAINING`) remain on the seat's own clock, which keeps running (the retry gets the remaining time, not a new 600 s). Never a timeout, a "stopped responding" kill, an empty answer or a second failure. A second failure abstains the seat with the second reason (or falls to the family's API route as any retryable failure does). Event `harness.retry` {task_id, role, attempt: 2, reason (redacted, 200 characters), remaining_ms}. Both attempts log their `agent.usage`, so the first attempt's tokens count. No delay is added between the attempts.
- **Discard message** now ends with the changed paths: "...(`git status` differs from before): a.txt, b.txt", the first five paths whose porcelain entries appear or disappear (prefixed by the project name when several are registered), then "and N more", redacted and capped at 600 characters.

**Tests** (`harness_run.rs`): retry then success; second failure; no retry after a tool, on a quota error, after a guard failure, on a timeout, or with less than 10 s left; both usage events; the message with 2 and 7 paths and through the guard. The P4a characterization test and `an_agy_run_that_touches_a_project_checkout_is_discarded` pass unchanged.

**Held.** The live H-2 capture (about 110,000 of the operator's tokens, one Council, error log on, a scratch home with no registered projects, commands in 13.3) waits until the operator decides on E3. Nothing in this slice ran a model or a real `agy`.


## 15. P3 result (skill wording, confirmation rule, host-reported claims)

**Built.**
- The `delphi-council` skill and the `council_frame` and `council_open` descriptions now say: pass the operator's words as `question` exactly as given; add no options, stakes or framing sentence the operator did not give; if options would help, ask the operator for them. They state the confirmation rule (OD-1, as recommended): ask for a yes only when the host is proposing a Panel the operator did not ask for, the Panel includes a foreign seat, or stakes are `high`; when the operator asked for a Panel or Council by name, state the plan in one line and proceed.
- `council_frame` takes `requested_by` (`operator` | `host`, default `host`) and `options_source` (`operator` | `host` | `none`). Its answer no longer has `ask_the_operator`; it has `confirmation: {needed, why, ask}`. `needed` is true when `requested_by` is `host`, or a foreign seat is present, or stakes are `high`; otherwise `needed` is false and `ask` is null. (A foreign seat keeps its own `ask_the_operator` text inside `foreign_seat`.)
- `council_open` takes `operator_confirmed` and `options_source`. `foreign_seat` without `operator_confirmed: true` is refused before anything is written. Both values are stored on the Panel's `council.started` event (`operator_confirmed` and `options_source` absent when not given; `options_source: unstated` when options came without a source). The Panel ruling card shows `**Options:** from the operator | added by the host | none given | source not stated (host-reported)` and, when a foreign seat sat and was confirmed, `**Foreign seat confirmed by the operator:** yes (host-reported)`.
- Every MCP array schema keeps `items`.

**Not claimed.** This cannot make a host obey the wording. The card shows what the host reported, and nothing server-side sees what the operator typed. The two values raise no trust and satisfy no gate. The headless verification on two questions (byte-identical question, no invented options; about 40,000 host tokens) was not run in this slice.


## 16. P7 result (a headless host can survive the foreign seat's wait)

**Authority.** The operator, 2026-11-07: "do the fix for the foreign-seat wait-flow". Cause, from E3 (8 of 10 A2 attempts, `dev/train/e3/data/notes.md`): the headless `claude -p` host polled `council_status`, or asked `council_brief` for the verdict, while the foreign seat's Round 2 was outstanding, was refused or told "deliberating", did it two or three times and ended its turn, so the process exited and no record was written. A second cause was in our own text: the `delphi-council` skill said of the foreign seat "do not brief, answer for or wait on it".

**Built.**
- `Panel::pending_on_delphi(round)` (pure): the seat Delphi owns, only when every host seat is in for that round (1 = the Round 2 brief, 2 = the verdict brief) and Delphi's seat is not. `waiting_on()` (`delphi_seat` | `host_seats` | none) and `foreign_state()` (`running` | `answered` | `abstained`; a Round 1 abstention shows once the barrier releases) sit beside it.
- `host.council_brief` for round 2 or 3: when the refusal is "not yet" and `pending_on_delphi` holds, it polls every 500 ms for up to 25 s (the panels mutex is never held across a sleep) and returns the brief when it opens. If still not ready it returns a successful `{state: "waiting_on_delphi_seat", waiting_for: "<seat> (run by Delphi)", retry_after_seconds: 5, do_not_end_your_turn: true, note}`. A seat the host owns that is missing stays an error, at once.
- `host.council_status` on a Panel (new optional `wait`, default true): waits up to 25 s while only Delphi's seat is outstanding; reports `waiting_on`, `foreign_seat_state` and the seat's state in `phase`; while Delphi's seat is outstanding it adds `retry_after_seconds` and `do_not_end_your_turn`. `state` stays `deliberating`.
- Text: the skill now says the host must not brief or answer FOR the seat but MUST wait for it (keep calling `council_status` with wait; never end the turn; never write the verdict early; only `decided`, `needs_operator`, `not_decided` or `failed` ends the wait). The same is in the `council_open`, `council_brief` and `council_status` tool descriptions, the `council_open` answer (`next`, foreign note) and `docs/guides/using-delphi-from-other-tools.md`. A test fails if the old "wait on it" wording returns. Spec 086 §6.4 never said to not wait and is unchanged.
- Bound: confirmed in `run_seat` that a seat past `council_seat_timeout` (600 s) abstains ("no answer within 600s"), and a Panel test pins that an abstaining Delphi seat completes Round 2 and opens the verdict brief, so the wait always ends.

**Not changed.** What the foreign seat does or costs, the barrier, the shape check, any authority rule.

**Cannot do.** It cannot make a host keep polling: a host that ends its turn after one waiting answer still loses the Panel. It makes the instruction explicit, the response a success rather than a refusal, and the wait server-side (up to 25 s per call). Whether A2 now completes is unmeasured: no live run was made in this slice (the operator's separate decision). Tests use the scripted model only.


## 17. Amendment (2026-11-21): a first-event clock, one retry of a silent run, then the family's next endpoint

**Why now.** §13.4 item 2 held the first-output watchdog until a log showed a run that produced nothing; §14 deferred it because E2's logs did not. Stage 0 of 2026-11-20 (defect D8 of that investigation) did: two toolless `agy` seats (`ask_family`, `t_0033` and `t_0034` of mission `host-5e4a991baeeff4ee`) logged `harness.started`, then no event at all for 300 s, were killed by the idle clock ("the agy CLI stopped responding and was killed"), spent 0 tokens, and were not tried again, so the seat was simply lost. The daemon was v0.6.4, so the stderr tail that would say why was not written; quota or throttling on the account is likely and not shown.

**Changed.** This amends §14's "watchdog deferred" and widens its retry for one failure only:
1. **First-event clock.** Until a harness run has sent its first event (or made a bridge call), `Session::next` waits `[harness] first_event_secs` (default 90, never longer than the 300 s idle clock; 0 leaves only the idle clock), not 300 s. After the first event the idle clock applies unchanged. A run killed by it ends "the <cli> CLI produced no output in <N>s and was killed" and is a **stall** only when, together: no event, no tool or bridge call, no metered token, no `result`, and the kill was the clock's. The 90 s is NOT measured from first-output times as §13.4 asked (none were captured); it is a bound on a CLI that normally prints its `init` event at start, and it is configurable.
2. **One retry of a stall, on any CLI and any span** (not only an `agy` Council seat: nothing was spent, so another try repeats nothing). Event `harness.retry` {task_id, role, attempt: 2, cause: `no_first_event`, endpoint, reason, remaining_ms (null when the span is not a seat)}. A seat needs at least `RETRY_MIN_REMAINING` (10 s) on its own clock, as in §14.
3. **Then the family's next endpoint.** If the retry also stalls, the route is resolved again as if that pair were cooling down; when it lands on another harness endpoint (the next usable one in `[access] order`, for example `copilot-gemini` after `agy-sub`), the pair is cooled down in the pool for 10 minutes (`Pool::record_stall`: not a throttle, rule 3's count untouched, an exhausted pair stays exhausted), event `harness.fallback` {from, to, cause: `no_first_event`, attempt: 3, cooldown_secs, reason} is written and the span runs there once. With no other harness endpoint the pair is NOT cooled (the only endpoint is not taken away) and the span falls to the family's API route as any retryable failure does, or the seat abstains with the stall reason.
4. **Receipt.** Each stalled run's `seat.receipt` carries `failure: "no_first_event"` (an enum in `schemas/seat-receipt.schema.json`, absent otherwise); the fallback run's receipt names its own endpoint.

**Unchanged.** A run that produced any event, tool call or token is never taken by this path: the idle clock kills it as before and it is not retried here (no double spend). §14's retry after a CLI error, spec 128 S2's retry of an empty finish, the checkout guard and every authority rule are untouched; the stall path runs only when neither of the other retries can (a stall has no `result`).

**Not verified.** Nothing ran a real CLI: tests use a fake `agy` that sleeps without output (retried once, then the second `agy` endpoint answers; one stall then an answer; no next endpoint; a run that printed an event and went quiet is not retried). Whether 90 s cuts off a legitimately slow first event on a large context, whether a second process makes a throttled account worse, and whether `copilot-gemini` serves a Gemini seat as well as `agy` does, are all unmeasured.


## 18. Amendment (2026-11-21): OD-4 decided; the checkout guard is narrowed by seat kind (P4b)

**Authority.** The operator, 2026-11-21, answering OD-4 with this recommendation, verbatim: "follow your recommendations". This replaces the decline of 2026-11-06 (§14). Section 13.4 item 1 (timing samples and process-group inference) is **not** built: the narrowing is by what the seat can do, not by when a path changed.

**Rule.**
1. A **toolless** seat (a span whose handoff is marked toolless: a Panel foreign seat with `tools: "none"`, every Round 2 or repair reader, an `ask_family` seat, any other span in the engine's `toolless` set) holds no tool and its `agy` gate allows nothing (§13.1, spec 128). It cannot write, so a change to a registered project checkout during its run is not its own. The guard no longer discards its answer. It writes the fixed-form advisory event `harness.checkout_changed` {`task_id`, `seat: "toolless"`, `discarded: false`, `changed_paths` (redacted), `ignored_count`, `own_writes_count`, `note`} and the answer is kept.
2. Belt and braces: the advisory applies only when that run also called no Delphi tool and the gate reported no allowed call. A toolless run where either happened is treated as a seat with tools (rule 3).
3. A seat **with tools**, read-only or not, keeps the guard exactly as before: any difference not explained by another session's worktree or Delphi's own writes (spec 128 S3, the own-writes ledger) discards the answer with `retryable = false` and writes `harness.checkout_guard` with `discarded: true`.

**Tests** (`harness_run.rs`): a toolless Panel foreign seat whose run sees an unrelated write to the registered project keeps its answer and writes the advisory; the same seat with tools is discarded; the ordinary architect span (P4a's former characterization test, renamed `a_seat_with_tools_still_discards_its_answer_on_an_unrelated_checkout_write`) is still discarded; the spec 128 S3 ledger tests and `an_agy_run_that_touches_a_project_checkout_is_discarded` are unchanged.

**Not verified.** That the two E2 guard failures were in fact unrelated writes; no live `agy` run was made. The rule rests on the gate denying every tool to a toolless `agy` seat (spec 128, the P0 fix of 2026-11-08); a gate that fails open on a toolless seat would now be seen only by rule 2's checks, not by the checkout guard.


## 19. Erratum (2026-12-14): the idle clock is a per-CLI key; agy's default is 900 s

> **Status: approved** by the operator on 2026-12-14 (PR #1234), in their words: "the revised erratum work is approved." Recorded by the orchestrator in the host session that holds the operator's turn (135 §20.3). The revision answers the cross-family read t_0028; the operator approved it without a delta read.

**Why.** On 2026-12-14 every cross-family read with a batch over about 60 KB (`t_0019` to `t_0025`, red-team seats on `agy`, gemini-4-carbon-medium) ended "the agy CLI stopped responding and was killed". Each had empty stderr, was killed about 300 s after its first event, and spent 0 tokens. Reads of 53-55 KB (`t_0017`, `t_0018`) answered. After its first event the model sends no event until it answers. So the one idle clock, `Settings::harness_idle` (300 s, `engine.rs:252`, which no config key sets), kills it in `Session::next` (`harness.rs:1681`), as passed at `harness_run.rs:1206`. §17's stall retry does not apply, because the run sent an event. Revised after a cross-family `red-team` read (t_0028, gemini-4-carbon-medium, verdict *changes*: 4 P1, 2 P2); every finding is adopted below.

**The clocks today (read in code).** Every seat run by Delphi, including a Council's Round 1, Round 2, repair and synthesis seats, a Panel's foreign seat and each `ask_family` diff batch (`panel_foreign_run_seat_slices`, `council.rs:1668-1671`), is bounded by one clock. `run_seat` (`council.rs:1453`) records `seat_deadlines` (`:1462`) and wraps the span in `tokio::time::timeout(council_seat_timeout, run_span)` (`:1463`). The default is 600 s (`engine.rs:265`), and no config key sets it in `boot::settings_from`. §14's and §17's retries and §17's fallback endpoint all run inside that one clock. A Council round has no clock of its own: it waits for its seats' clocks (`council.rs:1874-1890`). `[harness.agy] print_timeout_secs` (`harness_opts.rs:58-63`) becomes agy's own `--print-timeout` (`harness.rs:1261`). That is a limit on the whole turn, and when unset agy's default is "0s", which waits until the turn completes (`coverage/snapshots/agy.help:22`, agy 1.4.9). `[harness]` is a ratified block (`delphi_core::lock::ACCESS_KEYS`, `lock.rs:44`). `effective_config` (`boot.rs:519-563`) drops the live copy and puts back the ratified one, and the daemon reads it only at start (`RESTART_TABLES`, `boot.rs:461`; `settings_from(&root)` on the effective text, `boot.rs:660-706`).

**Changed.**
1. **Key.** `[harness.<cli>] idle_secs` (`claude`, `agy`, `codex`, `copilot`), read only from the ratified block. It is declared in `delphi-adapter`'s harness profile as a raw `toml::Value` (as `effort` is), so a value of the wrong type never fails the config load. `harness_opts::parse` puts it in `Opts.idle_secs: Option<u64>`.
   - A whole number from 60 to 1800 is used as given.
   - A whole number outside that range is clamped (30 becomes 60, 5000 becomes 1800), with a notice.
   - 0, a negative number, a float, a string or a boolean gives a notice, and the default applies. 0 does not turn the clock off.
   - Clamping keeps the operator's direction (short stays short) instead of jumping to 900.
   - The ceiling is 1800, not 3600: a silent think of half an hour is past anything seen.
   - There is no global `[harness] idle_secs`.
2. **Default and precedence.** `boot::settings_from` fills `harness_agy.idle_secs = Some(900)` when the ratified block sets none, so no edit or ratification is needed. The clock used is `opts.idle_secs.unwrap_or(settings.harness_idle)`, applied at `harness_run.rs:1206` for the run's own CLI. `Settings::default()` leaves every `idle_secs` empty, so engine tests that set a short `harness_idle` keep their meaning.
3. **First-event clock.** §17 item 1 is unchanged. `harness_run.rs:1143` takes the min with the run's own idle value.
4. **The seat's floor.** `run_seat` waits `max(council_seat_timeout, I + 3·F + 60 s)`, where:
   - I is the largest `idle_secs` among the harness endpoints the seat's family can route to.
   - F is `min(first_event_secs, I)`.
   - The 3·F covers §17's two stalled attempts and the fallback run's first event. With agy this is 900 + 270 + 60 = 1,230 s. The case in t_0028 (stall at 90 s, retry first event at 80 s, 885 s silent) ends at 1,055 s.
   - A seat whose family has no harness endpoint keeps `council_seat_timeout`.
   - The floor covers the silent-think path only. A §14 retry after a CLI error still gets only the time left.
5. **A wedged batch.** In an `ask_family` diff read, when one batch's seat ends on the idle clock with 0 metered tokens, batches not yet started are not started. They are listed in `cut` with that reason. Without this, a wedged agy could cost 4 × 1,230 s.
6. **print_timeout_secs.** When `[harness.agy] print_timeout_secs` is set below `idle_secs + first_event_secs`, a notice says agy will end the turn first. The value is kept, because it is the operator's own limit.
7. **Message.** The kill message is unchanged. `harness.started` gains `idle_secs`. The kill event gains `quiet_lines`: complete stdout lines since the last event that parsed to no event. Today only parsed events reset the clock (`harness.rs:1622-1637`).

**Simpler alternatives considered.**
- **(a) An agy flag.** The agy 1.4.9 help snapshot has no flag that streams thinking or sends a keepalive (`coverage/agy.cov`, `snapshots/agy.help`).
- **(b) Batches of 50 KB or less.** Batches are ¾ of the carrier budget (`review_job.rs:205`; `DEFAULT_MAX_PROMPT_BYTES` 150,000, `prompt_budget.rs:15`), so `[harness.agy] max_prompt_bytes ≈ 66000` gives ≤50 KB batches with no code. That is the interim workaround. It is not the fix: it fills `pr_read_max_batches` (4) at about 200 KB and then cuts, it costs a seat per batch, and 55 KB passing against 60 KB failing does not prove where the threshold is. It also does nothing for Council seats with large pointers.
- **(c) Count every stdout line as liveness.** Item 7's `quiet_lines` shows whether agy prints anything while it thinks. If it does, a later erratum can reset the clock on any line and lower 900.

**Files.** `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `crates/delphi-engine/src/harness_opts.rs`, `crates/delphi-engine/src/harness.rs` (`Opts`, the reader's `quiet_lines`), `crates/delphi-engine/src/boot.rs`, `crates/delphi-engine/src/harness_run.rs`, `crates/delphi-engine/src/council.rs` (`run_seat`), `crates/delphi-engine/src/service.rs` (`host_ask_family`, item 5), `schemas/config.schema.json`, `docs/reference/config.md`. No path in `merge-gates.toml`.

**Test contract.** No test uses tokio paused time with a real child: auto-advance fires the clock while the child blocks. The default and floor values are tested as pure functions. The wiring is tested in real time, with `Settings` set directly to seconds-long clocks and a fake CLI that sleeps.

**Acceptance.**
- AC-1: the resolver gives agy 900 and claude, codex and copilot 300 from `settings_from` with no key. With `Settings.harness_agy.idle_secs = 3 s`, a fake agy that prints one event, is silent for 2 s, then answers, is not killed. The same fake with 1 s is killed at about 1 s.
- AC-2: 30 → 60 and 5000 → 1800, each with a notice. 0, -10, 90.5, "x" and `true` each give a notice and the default, and the config still loads.
- AC-3: with `first_event_secs = 1200` and agy's `idle_secs = 900`, the first-event clock is 900 s.
- AC-4: the floor function gives 1,230 s for agy with the defaults. A seat with `council_seat_timeout = 1 s`, agy `idle_secs = 3 s`, and a fake silent for 2 s after its first event returns the answer; it does not abstain at 1 s.
- AC-5 (operator-run, recorded in the PR, not CI): after the build, one live `ask_family` read with a batch over 60 KB on agy, recording the answer or the kill, the elapsed time, `quiet_lines` and the tokens.

**Slice.** One slice, IC1, about 7 hours: 3 h code, 3 h tests, 1 h schema, docs and example config.

**Not verified.**
- Whether 900 s is enough for batches of 60 to 112 KB. AC-5 measures one.
- That a plain `ask_family` seat (no `diff`) runs through `run_seat`. `host_ask_family` in `service.rs` was not read.
- Whether diff batches run one after another or in parallel. Item 5 only matters for the first.
- What `council_stall_secs` (120 s, `engine.rs:266`) bounds.
- Whether agy 1.5.23 added a streaming or keepalive flag: the snapshot is 1.4.9.

## 20. Amendment 089-A1 (approved 2026-12-18): a seat that could not write keeps its answer

**Status: approved.** `approved_by: operator (2026-12-18, PR #1300, at f95c5d829a0a)  # on the operator's words, "approve […] 089-A1 (#1300), […]"`, recorded by the orchestrator session that holds the operator's turn. Cross-family red-team reads (OpenAI family, via Copilot): t_0006, t_0019, t_0023 (the third read was of revision 3; revision 4 answered it); each was answered in a revision of this text. The quote elides the other amendments the operator approved in the same words (the full words are in the approval commit).

**Revision 2 (2026-12-18)** answers red-team read t_0006: a role-independent count of allowed mutations replaces `builder_mutations`, the read set is defined, an ungated native call revokes the exemption, writes confined to the seat's worktree keep the answer, and the ACs use the real gate path.

**Revision 3 (2026-12-18)** answers red-team read t_0019 and records the operator's decision on OD-A1-1 ("Keep, flagged"): the exemption needs complete gate evidence and keeps the guard without it, own-worktree writes are classified by every resolved destination, a kept answer is said not to certify a stable tree, and the banner and AC 089-A1-6 match the rule.

**Revision 4 (2026-12-18)** answers red-team read t_0023: rule 3 is narrowed to the operator's decision (an allowed command with no known write outside the worktree keeps its answer, flagged; a known allowed write outside it keeps today's discard), rule 3 and AC 089-A1-3 agree, each executed call must match an allow decision for the same call or the guard stays, and the advisory says what was allowed and lists the changed paths.

**Authority.** The operator, 2026-12-18, verbatim: "in general, if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely and defeating the point of the system since the tools they work in can simply work around us. there's no point in lowering our capabilities if the security is theater only" / "and only ask if the tool would have been blocked i do not want additional operator hassle" / "relax the tooling rules to ask each time rather than block" / "apply all the findings so far".

**Why.** The checkout guard of §18 discards a seat's answer when `git status` of a registered project changes during its run (`crates/delphi-engine/src/harness_run.rs:1823-1856`). A toolless seat already keeps its answer (§18 rule 1), and paths under `.claude/worktrees/` and paths Delphi wrote are ignored. But a seat with read tools loses its answer whenever another session edits the checkout. With several sessions working at once, that throws away good answers. Discarding an answer also undoes nothing: a write has already happened by then. The real protection is the watchdog of `specs/135` §14.7 item 4, which stops tool calls that never passed the gate.

**Change.** From this amendment, §18's rules read:
1. **A seat that could not change the checkout keeps its answer.** That is any seat whose run meets rule 2 with complete evidence: toolless seats, read-only seats (a Panel's `tools: readonly`, a read-only `ask_family` seat), and seats whose only allowed mutations were file writes the gate placed in their own worktree. When the checkout changed during its run, it writes `harness.checkout_changed` with `discarded: false`, `seat: "toolless"` (as §18) or `seat: "no_writes"`, and the changed paths (redacted, as §14's message). The Panel record and the `ask_family` answer carry one line: "the checkout changed during this seat's run: <paths>; the seat's gate allowed no write outside its own worktree".
2. **What the run may have done, counted for every seat and carrier.** A new per-run counter, `allowed_mutations`, counts calls Delphi allowed that are outside the read set. A call is counted when the gate allows it, before it runs, so a cancelled run or a lost completion report cannot take it off the count:
   - a Delphi bridge call whose tool is not in `READ_ONLY_TOOLS`;
   - a native call the gate allowed (Claude's or Copilot's permission request, the agy hook's decision, an agy Builder's held call) whose tool is not on the carrier's read list (`Read`, `Grep`, `Glob`, `LS`, `NotebookRead`; agy's `view_file`, `read_file`, `list_dir`, `find_by_name`, `grep_search`; Copilot's `crate::harness::COPILOT_READ_TOOLS`). A tool name on no list counts as a mutation.
   A refused call counts nothing. `builder_mutations` keeps its present meaning for agy Builders only.
 **Each counted call is a command, a write, or unknown.** A command is a shell or exec call (Claude's `Bash`, agy's `run_command`, Copilot's shell tool, Delphi's `shell` and `run_command`). A write is any other counted call that names a destination (a native write, edit or patch; a writing Delphi tool). A tool name on no list is unknown.
   **Own-worktree writes.** An allowed write is exempt only when the gate resolved every destination it names (through symlinks, as `harness_run::inside`) and each lies in the seat's own worktree, outside every registered checkout (GOVERNANCE §5.1). A write with one destination the gate did not resolve, or one outside the worktree, is not exempt: it is a known write outside the worktree, and rule 3 keeps today's discard for it.
   **Complete evidence.** Rule 1 holds only when the evidence for the run is complete:
   - a toolless run: §18 rule 2 (no Delphi tool called, the gate allowed nothing);
   - a run with tools: a gate was in force for every tool the carrier could run (the agy hook; Claude's permission requests with the native list on `--tools`; Copilot's `preToolUse` once its probe passed, `specs/135` §14.7 rule 3), the watchdog (`specs/135` §14.7 rule 4) ran and found no ungated call, and every tool call the run reported as executed is matched to an allow decision for that same call: by call id where the carrier gives one, otherwise by tool name and exact arguments, each allow decision matching at most one executed call. Equal totals are not a match, and a deny decision never matches an executed call.
   Missing or incomplete evidence (no gate, no watchdog, an executed call with no matching allow decision, a call reported executed after its denial, a stream that ended before its report) keeps §18 rule 3's guard as today: the answer is discarded when the checkout changed.
3. **A seat whose gate allowed a command, and no write outside its own worktree, keeps its answer, flagged (OD-A1-1).** Rule 2's evidence must still be complete. A command runs outside Delphi's sandbox (`specs/137` §5.1 item 4), so Delphi cannot see what it wrote; this rule applies the operator's decision to an allowed command with no known write. When the checkout changed during its run, the answer is kept and `harness.checkout_changed` is written with `discarded: false`, `seat: "allowed_commands"`, the changed paths (redacted) and the note "the gate allowed commands during this seat's run and the checkout changed: <paths>; Delphi cannot tell whether those commands made these changes, so this answer may describe a tree the seat changed". The Panel record and the `ask_family` answer carry the same line. Nothing asks the operator and nothing is blocked.
 **Known writes keep today's discard.** A seat whose gate allowed a write with a destination outside its own worktree or not resolved (rule 2), whether a native call or a Delphi bridge call, or a tool on no list, keeps §18 rule 3's guard: when the checkout changed during its run, the answer is discarded with `retryable = false` and `harness.checkout_guard` is written with `discarded: true`. A write the gate or bridge refused counts nothing and never takes the exemption away.
4. Unchanged: the seat's own-worktree check (lines 1815-1821) and the watchdog.

**What a kept answer does not certify.** The guard does not try to blame paths on the seat. Keeping an answer does not certify that the seat read one stable state of the checkout: a read-only seat may have read files before and after another session's edit. An unchanged `git status` is not proof of unchanged content either: a file already modified can change again with the same status line (§13.1 (a)). A review that must describe one exact tree reads a pinned copy (the commit-bound copy of the draft amendment of spec 135, PR #1301), not the live checkout; otherwise the advisory's changed-paths list is the reader's signal.

This amendment should merge before read tools are given to `ask_family` seats.

**Simpler alternative considered.** Run every read-only seat in a read-only copy and drop the guard for it. The draft amendment of spec 135 (PR #1301) does that for `ask_family`, but it does not cover Panel seats or seats with write tools, and the guard watches the registered checkout whatever the seat's directory, so the rules above are still needed.

**OD-A1-1. Commands. Decided by the operator, 2026-12-18,** who chose the option "Keep, flagged" from the options put to them in the host session: a seat that ran an approved command which wrote nothing, while another session edits the checkout, keeps its answer, marked with `allowed_commands` and a checkout-change advisory (rule 3). Delphi cannot see what a command wrote, so the rule covers an allowed command with no known write outside the worktree. A known allowed write outside the worktree was not part of the decision and keeps today's discard. Discarding it would add rework and prevent nothing. The option not chosen was to discard it, as revision 2 proposed.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 089-A1-1 | A toolless seat and a read-only seat each keep their answer when another session writes the checkout during the run, and each writes `harness.checkout_changed` with `discarded: false` (`seat: "toolless"`, `seat: "no_writes"`); the Panel record and the `ask_family` answer each carry the advisory line with the changed paths. | `a_seat_that_could_not_write_keeps_its_answer_and_writes_the_advisory` |
| 089-A1-2 | A read-only seat whose command was allowed through the real gate path (a scripted carrier's permission request decided by `harness_decide`, no mocked counter), with complete evidence, keeps its answer when the checkout changed and writes `harness.checkout_changed` with `seat: "allowed_commands"` and `discarded: false`; the Panel record and the `ask_family` answer carry the note, naming the changed paths and saying the gate allowed commands; no card or prompt is raised beyond the command's own. With no change it writes no advisory. | `a_seat_whose_gate_allowed_a_command_keeps_its_answer_flagged` |
| 089-A1-3 | Through the real bridge: a seat whose Delphi bridge write the gate allowed into the registered checkout is discarded when the checkout changed (`harness.checkout_guard`, `discarded: true`); the same with a native write the gate allowed outside the worktree. Separately, a writing call the bridge or gate refused counts nothing, and that seat keeps its answer on an unrelated write as `no_writes`. | `an_allowed_write_outside_the_worktree_keeps_the_discard`, `a_refused_write_counts_nothing` |
| 089-A1-4 | A seat whose only allowed calls were writes the gate placed in its own worktree keeps its answer on an unrelated checkout write as `no_writes`. A write with one destination in the worktree and one outside it, or one the gate did not resolve (a symlink out), is not exempt, and the answer is discarded when the checkout changed. | `worktree_writes_alone_keep_the_answer`, `a_mixed_or_unresolved_write_is_not_exempt` |
| 089-A1-5 | Each of these keeps the guard (the answer is discarded when the checkout changed): an agy run that reports a tool call with no gate decision; a run with tools whose watchdog did not run; a run whose report ended before its calls were matched; equal totals of allowed and executed calls where one executed call matches no allow decision (an allowed call cancelled, a different call reported); a call reported executed after its denial; a nominally toolless run with no watchdog evidence. | `incomplete_gate_evidence_keeps_the_guard` |
| 089-A1-6 | §18's tests pass, with no fixture moved to a wider grant (GOVERNANCE §1.4). The builder reads the fixture of `an_agy_run_that_touches_a_project_checkout_is_discarded` before building: if its fake writes the project with no gate decision on record, the run lacks complete evidence and stays discarded; if the fixture says otherwise, the builder stops and asks. §18's architect characterization test is split: with an allowed command it keeps its answer flagged `allowed_commands`; with no allowed mutation it keeps it as `no_writes`. | `a_seat_whose_gate_allowed_a_command_keeps_its_answer_flagged_on_an_unrelated_checkout_write`, `an_agy_run_that_touches_a_project_checkout_is_discarded` |
| 089-A1-7 | On agy, Claude and Copilot (once its probe passed), a read allowed through the real gate leaves `allowed_mutations` at 0, a refused write counts nothing, and a tool name on no read list counts as a mutation. | `allowed_mutations_counts_the_same_on_each_carrier` |
| 089-A1-8 | A call the gate allowed whose run is then cancelled before its completion report still counts. | `an_allowed_call_counts_even_if_the_run_is_cancelled` |

**Hours:** 7-10.

| Slice | Work | Hours |
| :-- | :-- | :-- |
| A1-S1 | The whole amendment, ACs 089-A1-1 to -8 | 7-10 |

**Not verified.** That `harness_decide` resolves the path of every write it allows on every carrier (rule 2 requires it; where it does not, the write is not exempt). What the fixture of `an_agy_run_that_touches_a_project_checkout_is_discarded` allows (AC 089-A1-6). Whether every carrier reports each executed call with an id, or with its tool name and exact arguments, so it can be matched to an allow decision; a carrier that gives neither keeps the guard (rule 2). Whether the checkout guard (`harness_run.rs:1823-1856`) runs today for carriers other than agy: its message says "the agy run", and how `projects_before` is set was not read.

**Erratum E1 (approved 2026-12-18 by the operator, revision 2):** `approved_by: operator (2026-12-18, PR #1319, at ebbe686b69f6)  # on the operator's words, "approve 1319 and merge 1319 when ready"`, recorded by the orchestrator session that holds the operator's turn; cross-family red-team reads t_0045, t_0047, t_0048 (each answered in a revision) and t_0049 (accept). the build (draft PR #1318) found that this section asks for evidence no seat produces today. The checkout guard runs only for `agy` (`projects_before` is taken for `Cli::Agy` alone, `harness_run.rs`), and the watchdog (`specs/135` §14.7 rule 4) runs only for a forge reader (`sc.forge`). This erratum narrows the section to what can be built and tested now. It keeps the guard wherever evidence is incomplete, widens no authority and adds no operator prompt. Revision 2 answers red-team read t_0045; revision 3 answers t_0047; revision 4 answers t_0048.
- **Scope.** Rule 1's exemption for a seat with tools applies only to an `agy` forge reader: a span whose `forge.tools` event gave access `read` and whose `harness.started` carries a non-null `forge_read`. A toolless span keeps §18's behaviour unchanged: with no tool call reported and nothing allowed, it keeps its answer (AC 089-A1-1, `seat: "toolless"`). Any reported tool call, allowed or not, ends that exemption, and the answer is discarded on a checkout change, whatever other evidence the span carries: a span marked toolless never takes the forge-reader exemption, even if it also carries forge-reader evidence. Every other `agy` seat with tools keeps §18 rule 3's discard. A seat on another carrier runs no checkout guard today, so this section changes nothing for it.
- **Rule 2's "the watchdog ran"** needs positive evidence, not the absence of a stop, and the `forge.tools` event alone is not that evidence. The build records two watchdog acknowledgements in the span: one that the watchdog is armed, written before the first tool call is admitted, and one that it consumed the span's final completion report with no lost or truncated event. The watchdog must not have fired between them. Rule 2's other conditions stay as written: each executed call matches an allow decision for that same call, one to one. Every call the `agy` gate allowed was a tool on the seat's `[forge.tools.agy] read` list or a Delphi tool in `READ_ONLY_TOOLS`. If any of this is missing, the guard holds.
- **Refusals still count nothing** (rule 2). A call the `agy` gate denied, with the evidence otherwise complete, leaves the answer kept as `no_writes`.
- **Deferred** until a seat has both a command or worktree-write grant and the watchdog: AC-2, AC-4's first half (worktree writes only, kept), and AC-6's split (the architect test kept as `no_writes`). Until then, AC-6 means both cases stay discarded: the fixture behind `an_agy_run_that_touches_a_project_checkout_is_discarded`, and `a_seat_with_tools_still_discards_its_answer_on_an_unrelated_checkout_write`. When AC-2 returns, it names the `agy` gate's decision (the `PreToolUse` hook), not `harness_decide`.
- **AC-3** drops its native-write half, because every gate refuses a native write outside the worktree. It keeps its bridge half: a seat whose Delphi bridge write (a tool outside `READ_ONLY_TOOLS`) the gate allowed into the registered checkout is discarded when the checkout changed (`harness.checkout_guard`, `discarded: true`). It keeps its refusal half for an `agy` forge reader: a write or command the gate denied counts nothing, and with complete evidence the answer is kept as `no_writes` on an unrelated checkout write.
- **AC-5** keeps its cases for a run with tools: a missing watchdog, a report that ended early, an executed call with no matching allow, and a call executed after its denial. Its "nominally toolless run with no watchdog evidence" splits in two, and both outcomes are asserted. A span marked toolless that reports no tool call and had nothing allowed keeps its answer as `toolless` (§18, AC-1). A span marked toolless that reports any tool call keeps the guard and is discarded on a checkout change, including a span that also carries the forge-reader marker and both watchdog acknowledgements. That test's fixture is otherwise eligible for the exemption (a read call with a matching allow decision and complete watchdog evidence), so it fails if the toolless marker stops deciding. AC-5 adds two `agy` forge-reader cases that keep the guard: a `forge.tools` event with no arming acknowledgement before the first call, and no acknowledgement of the final report.
