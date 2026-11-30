---
state: built
date: 2026-11-30
title: "the app's retrieval-quality panel (kept late)"
eval_waived: "adds a read of the eval ledger to the retrieval service and the app's panel; no ranking term, search path, chunking or index change"
---

Slice H of spec 140 (§2.6 item 6, AC-14, with amendment A1's two views), built 2026-11-30 on `build/pre-release-writer-app` (from `knowledge-v2`).

## What was built

- **The read-only method.** `kb_eval::history_json` gives the ledger's series as data: per set, path and view its name, trend, run count and runs (oldest first, the newest 200) with recall@10, recall@20, nDCG@10, the change in nDCG@10, MRR, p50, p95 and the vector leg, from the same `read_history`, `series` and `trend` that `delphi kb eval history` prints; and how many lines were skipped. It is served by the retrieval service as `/v1/eval/history`, **to the operator's view only** (the console, the narrator socket and the paired app through `kb.get`); a program on `kb serve`'s HTTP port gets 403. It reads the ledger and writes nothing.
- **The app** (`app/src/quality.ts`, `app/src/RetrievalQuality.tsx`): the knowledge view's start page has a "Retrieval quality" section. Each set and path (newest set first, service, hybrid, lexical) shows its `default` and `reading` views side by side: the newest nDCG@10 and recall@10, the trend, the gap between the views in words, and every run of each series in a table (the newest ten, then all). The bridge allows the new read (`KB_READS` in `app/src-tauri/src/bridge.rs`); the fixture answers it with both views. Nothing animates.

## Acceptance criteria and tests

- **AC-14** (the panel's half; the command's half is slice G's):
  - `kb_eval::tests::the_apps_panel_reads_the_same_series_and_numbers_as_kb_eval_history_in_both_views`: every series' name and trend and every run's row equal `kb eval history`'s, both views, the torn line counted; `/v1/eval/history` serves the same body to the operator, 403 over HTTP, and the ledger is byte-identical after.
  - `app/test/quality.test.ts`: the rows, the views side by side, the numbers as the ledger prints them, the gap, a series with one view, a malformed body, and the fixture's read.
  - `bridge::tests::only_the_listed_knowledge_base_reads_pass` (the app's Rust bridge) allows `/v1/eval/history` and nothing else new.
- `eval_every_days = 0` makes no scheduled run: unchanged, slice G's test.

## Deviation: no new grant

The spec names "a read-only daemon method" and `app_grants.toml` **if the method needs a grant**. It does not: the history is a path of the retrieval service's read, `kb.get`, which the app's `read` grant and the narrator scope already hold, as `/v1/image` is. So no gate file changes, and this slice is not gate-changing. The new path is limited to the operator's view, like `/v1/image`. It holds numbers and run stamps only (the same ledger whose view `retrieval-quality.md` any agent's search already finds).

## Not verified

- The built app was not run against a live daemon; the panel was checked by type check, the app's tests and the fixture.
- The writer-quality numbers that 139 §2.7 item 3 puts beside this panel are not part of it.
