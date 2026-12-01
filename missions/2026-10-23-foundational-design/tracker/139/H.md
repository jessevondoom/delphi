---
state: built
date: 2026-11-29
title: "learning from validation, trimmed (A2, H′): the page history, a health line, the disputes queue, refresh by unit and the note on repeated classes"
eval_waived: "this slice touches no retrieval file (kb.rs, retrieval.rs, research_index.rs and config.rs come from knowledge-v2's diff against main); it changes topic-page marks, their history, health line, disputes and staged notes, not ranking, chunking or the index"
---

Built 2026-11-29 on the branch `build/139-h` (based on `knowledge-v2`; no pull request), to amendment 139-A2 (§11), on the marks of 144-A4 (§13).

**1. `delphi pages history <slug> [--json]`.** `library_page_learn.rs` `Library::page_history` reads the topic's record and the record each version was kept with (`versions/<slug>/<stamp>.json`). Each version, the current one first, shows:
- its date, outcome and tokens (`page_tokens.total`);
- its units by class: supported, supported (repaired), unchecked, citation needed, failed verification, and contested when any;
- `citations_repointed`;
- the spot-check line.

The marks go through `stored_marks`, so a stale one reads `unchecked`. It reads only, so it is allowed in an agent seat.

**2. The health line.** `knowledge_health::Health::page_marks` (`MarksHealth`) adds one line to `delphi kb health` and the doctor when any topic page carries current marks. It gives the units of each class and the pages that hold each class, the units and pages still waiting for idle validation, and the disputes that wait. `page_marks` is also in the JSON.

**3. The disputes queue.**
- **What is in it.** `Library::page_disputes` lists every unit of a published topic page whose current mark is `failed verification`, or that is listed under Contested, and that the operator has not answered for this version.
- **`delphi pages disputes [--json]`** reads only, and an agent may read it.
- **`delphi pages disputes resolve <slug> <unit> --keep | --drop | --note <text>`** is refused inside an agent seat, both in `main.rs` (before the workspace is opened) and in `pages_cmd.rs`. It calls the daemon's `pages.dispute_answer`, which needs the console scope. That call runs as the job `validation` started by a command: it takes `bridge.preflight` for `validation`, the typed confirmation past a limit, never the ceiling, and `in_command`.
- **What the daemon does with an answer** (`Engine::page_dispute_answer`):
  - `Library::answer_dispute` records the answer in the topic's record (`page_disputes`: version, unit, a hash of the unit's words, answer, note of at most 500 characters, mark, time).
  - That unit alone goes back to `unchecked`, not judged. Its inline mark is taken out of the page file, and the banner's spot-check line is updated.
  - The validator then judges it alone: `Library::mark_units(..., only = Some(&[unit]))`, the idle pass narrowed to that unit.
  - When no model may judge, or pages are off, the answer stands and the unit waits for the idle pass.
- **What each answer means.**
  - `--keep`: the statement stands.
  - `--drop`: it is wrong, and `topic_due` makes the page due ("the operator dropped statement n"), so its next build is judged anew.
  - `--note`: the operator's words, kept with the answer.
- **No MCP or host tool was added.** A host tool would hand page text, generated from untrusted sources, to a host, and would need its own taint and private-read classification. The read-only CLI fits.
- **It extends `pages dispute`.** That command files a contested mark on a claim and is unchanged. The queue is per unit of a page.

**4. Refresh by unit.** `Library::refresh_unit_marks` runs over every topic page whose marks are current. A unit goes back to `unchecked` (not judged, inline mark and count updated) when a record it cites:
- changed (a source's `content_hash`, version or status, a claim's status or text, a knowledge-base passage's hash), or
- is a source that gained a live, non-private claim the page was not built with.

Only the units that cite that record are touched. The page keeps its version and body. Its record takes the new print (`material[].hash`) and the claim (`marks_refreshed_claims`), so the same change is counted once.
- **`topic_due`.** It no longer makes such a page due for a changed record that a unit cites, or for a research topic's new claim anchored in a source a unit cites. A record that is gone, or changed material no unit cites, still makes the page due as before.
- **Shared code.** `material_print_now` is now shared by `topic_due` and the refresh.
- **When it runs.** `Engine::page_marks_idle_tick` runs the refresh first (no model call). The idle pass then judges the units.

**5. Repeated classes become a staged note.** Four classes are watched: supported (repaired), citation needed, failed verification and contested.
- **The threshold.** A class stands out on a page when at least one in ten of the page's counted units carries it, and at least one does. It repeats when it stands out on 3 or more of the latest 10 topic pages with current marks, by build time. This is 139 §2.7 item 4's "three or more of the last ten", with a tenth of the units as the share. The constants are `REPEAT_WINDOW`, `REPEAT_PAGES` and `REPEAT_SHARE_OF`.
- **The note.** `Library::stage_repeated_classes` writes one provisional note for the role `writer`, kind `pitfall`, trigger `page_marks`, mission `page-marks`. It goes through the daemon's own entry point, which is now general: `provisional_notes::keep_daemon_note`, with `keep_daemon_fact` (140) built on it. This is 139 §2.7 item 2.
- **The words** are made by code from the fixed numbers only, so a class always gives the same note. It is one note however often the pass runs, and a note marked wrong stays out for 180 days through its fingerprint.
- **Never applied.** No code path writes a lesson. The note reaches the writer's lessons only by the digest, `/retro` and the operator's `delphi learn keep` (GOVERNANCE §7).
- **When it runs.** In the idle tick, before the idle pass.

**Decisions where the spec was silent.**
- **Who may resolve.** §11 item 3 says "the operator or an agent can resolve". This build follows the stricter brief: an agent reads the queue and never resolves.
- **`--drop` does not edit the page.** A page is generated and never edited (057), so dropping makes it due.
- **A Contested section is kept.** A reset unit loses its `contested` flag until it is judged again, but the page's **Contested** table stays until the next build.

**Tests.**
- Engine (`library_topics_evidence_tests.rs`):
  - `history_lists_each_version_with_its_marks`;
  - `a_failed_unit_is_in_the_disputes_queue_and_its_answer_re_validates_only_that_unit`;
  - `a_dropped_statement_makes_the_page_due`;
  - `a_changed_source_sends_only_its_units_back_to_unchecked`;
  - `a_repeated_class_stages_exactly_one_note_which_is_not_applied` (with the health line).
- `library_page_learn.rs`:
  - `a_class_repeats_on_three_of_the_last_ten_pages_at_a_tenth_of_their_units`;
  - `a_unit_s_inline_mark_is_taken_out_as_the_renderer_put_it`.
- Changed to the new behaviour:
  - `rebuild_tests::a_new_research_claim_makes_the_page_due_and_the_rebuild_keeps_one_file_and_a_version`: a cited claim that changes now refreshes its units instead of making the page due.
  - `topic_gather::tests::a_topic_page_gathers_and_cites_a_passage_and_a_finding`: a changed knowledge-base passage now refreshes its units instead of making the page due.
- CLI:
  - `pages_cmd::pages_history_prints_the_versions_with_their_marks`;
  - `tests/cli.rs` `an_agent_seat_reads_the_disputes_queue_and_cannot_resolve`.

Not run against a live model or the daemon's idle loop. The `pages.dispute_answer` call is not tested end to end through the daemon.
