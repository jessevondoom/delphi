---
state: built
date: 2026-11-30
title: "sources reextract and the extractor's pinned output (kept late)"
eval_waived: "the slice adds an operator command that makes a stored text again from its kept bytes, and two pinned-output tests; what is indexed, how it is chunked and how a search ranks are unchanged (a re-made text is a new version, indexed as every new version is)"
---

Built 2026-11-30 on the branch `build/pre-release-sources` (from `knowledge-v2`; pushed, no pull request; the lead integrates). Spec 142 slice F, §2.1 items 4 and 5, AC-15.

## What was built

- **`Library::reextract(id, apply, budgets)`** (`library_capture.rs`): reads the current version's `raw`, checks it against the record's `raw_sha256`, runs the library's extractor (`fact_fetch::extract_text`) on it with the recorded media type, and composes the stored text exactly as a capture does (`capture::stored_text`, which `Library::capture_text` now calls). The same `text_sha256`: `Same`, nothing written. Other text: `Changed`; with `apply` it goes through `Library::store` as a new version, with the same `raw`, the same `captured_by` and fetch details, the extractor's current name and version, the record's level, its assets and excerpts carried forward, and `reanchor_claims` re-resolving every anchor by quote and then context (no old position is used). The earlier version's files move under `versions/<n>/` unchanged. Logged `reextracted`.
- **`Capture::remade`**: the one change to `store`. The same bytes normally make a revisit; a re-extraction brings the same bytes with other text on purpose, so `store` skips the "same capture" branch for it. Every other caller sets `remade: false`.
- **Skipped, with why:** a host's capture (its text is the host's word), text made by another extractor (`plain-text` for a file, `bundle`, `host`, `unknown` for an adopted record), a capture with no record, no `raw`, a `raw` that does not match its record (`sources verify` says more), text or `raw` evicted or purged, a source taken down.
- **`delphi sources reextract <id> | --all [--apply] [--json]`** (`sources_cmd.rs`, the `CMDS` row, `docs/reference/` regenerated): prints first and writes with `--apply`; a second run changes nothing. `--apply` is refused inside an agent seat. One named source that is skipped exits 1.
- **The pinned output** (AC-15, the fitness function "the extractor's version changes when its output does"):
  - `fact_fetch::tests::the_extractors_output_is_pinned_to_its_version`: a fixed HTML page (title with an entity, style, script with markup inside it, a comment, `noscript`, `template`, an upper-case `SCRIPT`, entities) and a plain-text case; the hash of the output is pinned beside `EXTRACTOR_NAME` and `EXTRACTOR_VERSION`.
  - `research::html::tests::the_conversions_output_is_pinned_to_its_version`: the same for `html-markdown` (`to_markdown` over the module's fixture page, and `to_markdown_with_images` for a linked picture).
  Changing either output without raising the version fails its test; the message says to raise the version and pin the new hash with it.

## Decisions where the spec was silent

1. **Only the library's own extractor is re-run.** The library's stored text is made by `fact_fetch::extract_text` (tracker `142/A.md`); `html.rs`'s `html-markdown` makes no library capture's text today, so it is pinned but nothing re-runs it.
2. **A host's capture is skipped**, even one whose file the daemon extracted: its confirmation (`confirmed_by_daemon`) is bound to the text it was confirmed for, and re-making that text would quietly change what was confirmed.
3. **The re-made version keeps the captured date** (`retrieved`): the bytes were not fetched again. `last_checked` is the time of the re-extraction, as for any new version.
4. **A new text is summarised again**, as any new text version is (§2.6; `summary_week_tokens` bounds it). `reextract --all --apply` after a version bump can queue many summaries; they wait for the week's budget like any other.

## Deviations from the spec text

- **The start condition.** §4 says D2 and F are not started before half of the last ten written pages pass validation (139 OD-9). Since 144 A4 a written page is no longer passed or failed as a whole; the lead asked for this slice in the pre-release build. Wording only.

## Acceptance criteria and tests

- AC-15: `library::capture::tests::reextract_makes_a_new_version_from_the_same_raw_and_a_second_run_changes_nothing` (a text made by "version 0" of the extractor: the dry run writes nothing; `apply` makes version 2 with the same `raw_sha256`, the current extractor, the first version byte for byte under `versions/1`, the anchor re-resolved with the new `text_sha256` and no orphan, `verify` clean; a second run is `Same`; a plain-text file is skipped), the two pinned-output tests above, and `cli::sources_reextract_skips_text_it_did_not_make_and_writes_nothing_without_apply`.
- 142 A's tests (`only_store_writes_a_versions_files`, the revisit tests) unchanged and passing.

## Gates (2026-11-30)

`forge finish --gates --spec 142 --slice F`: tests, clippy and lint passed on the second run. The first run failed under load (other builders' cargo on the machine) in tests this slice does not touch: `train_run::tests::routing_arms_set_the_assignment_and_a_run_over_its_token_cap_counts_as_not_passed` (the known flake, 145 B's tracker) and six `harness_run::tests` timing tests (`a_run_that_produced_an_event_and_then_went_quiet_is_not_retried`, `a_seat_with_no_first_event_is_tried_once_more_then_moves_to_the_familys_next_endpoint`, `an_agy_seat_is_not_retried_after_a_tool_a_quota_error_a_guard_failure_a_timeout_or_with_no_time_left`, `every_tool_but_delphis_own_is_stopped_at_the_call_before_it_can_run`, `an_outbound_request_is_one_ordinary_card_when_approvals_are_delegated_and_a_red_one_otherwise`, `one_stall_then_an_answer_keeps_the_endpoint_and_cools_nothing`); all passed alone and in the second full run.

## Not verified

- No run on the operator's library. No extractor version has been raised yet, so on a real library every source reads `the same text` today.
