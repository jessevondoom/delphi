---
id: x4-reply-inference-eval-2026-12-14
title: "Spike X4 of spec 138a: a labelled eval of reply inference"
author: builder
timestamp: 2026-12-14T00:00:00Z
source_type: internal_generated
confidence: low
status: active
source_mission: 2026-12-03-app-control-plane-138a
tags: [spec-138a, app, reply-inference, reranker, eval, spike]
---

# Spike X4: a labelled eval of reply inference

Spec 138a §13.3 item 2 and OD-A2-1: before D5, score "always orchestrator", "latest agent", the short-reply rule alone, and the rule plus the reranker on 100 to 200 labelled operator turns from mission event logs, short and long turns apart. D5 ships the reranker step only if it beats the rule alone.

**Result: no gain for the reranker. D5 is the short-reply rule alone.** The sample is too small to set the margin (46 turns, not 100 to 200), and on it the rule alone does no better than always sending to the orchestrator.

## What was run

- **Harness:** `crates/delphi-engine/tests/reply_inference_eval.rs`. Its checks on invented logs run with the workspace tests; the measured run is `#[ignore]`d (command in the file's doc comment) because it reads the operator's own event logs and the reranker package.
- **Turns:** every mission and session event log in the two Delphi homes on this machine (135 files). An operator turn is a `task.created` that is not `ask_family`, not a Council flow and not sent by a host (`source` absent or `operator`). There are **57**; **47** have a previous reply in their mission (inference runs only then); one carries an `@` mention (routed before inference) and is excluded: **46 labelled turns**.
- **Labels:** `crates/delphi-engine/tests/fixtures/reply_inference_labels.jsonl`, written by the builder before any scoring: the role the operator meant (`intended`), keyed by mission and task id, with a reason and no prompt text. The gold answer is the intended role when it is a candidate, else the orchestrator (inference may choose nothing else, §13.6 item 1); 42 of 46 gold answers equal the intended role.
- **Candidates and the rule**, as §13.3 item 2: the authors of the last eight chat messages (the operator's own messages count towards the eight), role ids only (`council` and `review` are not roles), `builder` only when it wrote the message just before. Short: five words or fewer, or opening with a reply word (`yes`, `y`, `yeah`, `yep`, `no`, `n`, `nope`, `ok`, `okay`, `go`, `option`, `sure`, `agreed`, `approved`, `proceed`), a reply phrase (`do it`, `go with`, `go ahead`, `sounds good`) or a number.
- **Reranker:** the shipped package, `ms-marco-minilm-l12-v2-q8` (`cross-encoder/ms-marco-MiniLM-L12-v2@7b02352`, 34.6 MB), loaded from file with candle on the CPU, release build. Each author's score is its best message's; the top author wins when it leads the next by the margin; with one candidate author there is no runner-up, so both readings were run ("single author chosen" and "single author gives the orchestrator"). A call over 300 ms gives the orchestrator.
- **Tokens:** none. The reranker is local; no model was called through a provider.
- **Machine:** Apple M1, load average 12 to 18 during the run (other sessions building).

## Results (window 8, five words: the spec's values)

46 turns: 18 short, 28 long. Turns with two or more candidate authors: 9.

| Strategy | All | Short | Long |
| :-- | --: | --: | --: |
| Always orchestrator | 38/46 | 18/18 | 20/28 |
| Latest agent | 38/46 | 16/18 | 22/28 |
| Short-reply rule alone | 36/46 | 16/18 | 20/28 |
| Rule + reranker, any margin 0 to 5, single author chosen | 37/46 | 16/18 | 21/28 |
| Rule + reranker, any margin 0 to 5, single author gives the orchestrator | 36/46 | 16/18 | 20/28 |

With the 300 ms budget ignored, the rule plus the reranker reaches 24/28 on long turns at margin 0 (single author chosen), 22/28 at margin 2 and above, and 20 to 22/28 when a single author gives the orchestrator. Latency of the 27 scoring calls: median 229 ms, max 579 ms, 9 over 300 ms (under load).

Variants (full output from the measured run, same labels): a window of 16 changes nothing in accuracy; a three-word short rule gives rule alone 37/46 and rule plus reranker 37 to 38/46, against 38/46 for always orchestrator and for latest agent.

## What it means

1. **No gain to ship the model for.** The best reranker reading beats the rule alone by one turn of 46 (one of 28 long turns), only when a lone candidate author is chosen (which is "latest agent" for those turns), and the margin makes no difference between 0 and 5. That is not a gain on this sample. By §13.3 item 2 and OD-A2-3, **D5 is the rule alone**, and the reranker's use is not widened.
2. **The sample cannot set the margin, the list or the window (OD-A2-1).** 46 turns against 100 to 200; 38 of them come from chats where only the orchestrator had spoken, so every strategy agrees on them; only 9 have two or more candidate authors, all from one scripted mission (2026-11-05-session, whose turns were sent with an explicit role and are long briefs, not typed replies). Of those 9, 6 are long; on the 6, with the budget ignored, the reranker picked the gold author 3 times at margin 0 and twice at margin 1 (it chose the architect, by topic, for briefs meant for the red-team or the strategist); the rule alone gave the orchestrator each time (right once).
3. **The short-reply rule's own errors.** It loses two short turns that always-orchestrator gets right: a four-word new question after the architect had spoken, and a three-word ratify command after the architect had spoken. Both are a short turn that is not a reply. D5 should keep the list in code and add tests for both shapes; whether to narrow "five words" to replies that open with a reply word is a question for the spec, not answered here.
4. **The 300 ms budget is tight under load:** a third of the calls ran over it on this machine at load 12 to 18. If a later model is tried, measure it on an idle machine too.
5. **A defect the harness found:** the tokenizer refuses a pair whose first half (the operator's turn) is longer than the pair limit ("Sequence to truncate too short to respect the provided max_length"). §13.3 cuts only the candidate messages to 512 tokens; the turn must be cut too (the harness cuts both to 1,000 characters). D5 needs this only if it ever scores.

## Not verified

- The labels are one reader's judgement (the builder's), not the operator's; no second reader checked them.
- The source logs are not committed (they hold the operator's prompts and this repository is public); the labels name turns by id only, so the run can be repeated only on this machine.
- Latency was measured under load, not on an idle machine.
- No real app turn exists yet: every turn was typed in the console or sent by `delphi run`, where the operator picked the role, so "who the operator meant" is read from the chosen role and the text.
