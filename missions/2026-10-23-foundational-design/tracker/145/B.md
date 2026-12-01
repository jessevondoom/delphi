---
state: built
date: 2026-11-29
title: "the switch on: TAINT_TABLE is WhatLeaves; held text and research for every role; include_held and include_research kept as no-ops"
eval_waived: "no ranking term, weight, chunking rule, fusion or index changes; what changes is which default search admits held text and research material: every role's now, where 142 B gave it to the roles that do not act. That set was already measured as the `reading` view (`specs/140` §10, 144 S5's eval note), which is now every role's default; the golden set is re-run in both views on a real install as the trial's step"
---

Built 2026-11-29 on the branch `build/145-b` (from `knowledge-v2`; pushed, no pull request; the lead integrates). Spec 145 slice B, with 145-A1 item 5 (the order) and AC-6.

**Ratification.** The operator ratified slice G, GOVERNANCE §4.3's new bullet ("Taint gates what leaves") and `specs/001` §5.2's table, by merging PR #915 on 2026-11-29 (merged 2026-11-30T00:18Z). **Found while building:** #915's base was `fix/charter-excerpt-test-prefix` (#914's branch), and #914 had merged into `main` 41 seconds earlier, so #915's merge commit (`27248ff5`) landed on that branch only. As of this build neither `origin/main` (`4775b035`) nor `origin/knowledge-v2` (`3bb039d7`, whose message names #915) carries the new §4.3 text or the new `specs/001` row; both still read "Taint gates actions, not only memory". The code here follows the ratified text; the charter text on `main` must be brought in (the operator re-merges `27248ff5` or `d57a7f42` into `main`) before this branch merges. This branch does not touch `GOVERNANCE.md` or `specs/001` (gate-changing paths are not mixed with code).

## What was built

- **The switch:** `delphi_core::provenance::TAINT_TABLE` is `TaintTable::WhatLeaves`. Nothing else turns it; `Settings::taint_table` is still always the constant outside tests. `TaintTable::Ratified` stays, used only by the daemon's own tests of the old table (`Span::under`, `Settings::taint_table`, `gate_in`).
- What that turns on, all built and tested earlier behind the switch: 145 A's gate (tainted local writes allowed and marked, with the notice; outbound a Red gate no mode waives; dispatch allowed, the child at the parent's taint; host-run files and unsandboxed commands refused when tainted; the full outbound payload, console-only); 145 A2's workspace provenance record (read and written under both tables already); 142 B's and 144 B's held text, and 144 A4-S5's research material, for every role through `retrieval::held_for`.
- **`held_for` / `held_by_default` collapsed** (`retrieval.rs`): `held_by_default(role, write, execute)` is now `held_for(TAINT_TABLE, ..)`, true for every role (145 §2.2 item 4). 142 B's role rule is kept as `retrieval::does_not_act`, used by `held_for` under the old table only. `kb_search`'s `include_held` and `include_research` are accepted and documented as no-ops in the tool schema ("Accepted for compatibility; it changes nothing"); a span of the old table (tests) can still opt in with them.
- **Docs:** `docs/features.md`, a new section "Untrusted text gates what leaves, not what stays"; `docs/guides/using-delphi-from-other-tools.md`, the line on the daemon's own agents' search. No generated reference changes (no command, option, schema, role or execute name changed).
- Comments that said the switch was off (`provenance.rs`, `engine.rs` `Settings::taint_table`, `tools.rs`, `kb.rs`, `kb_eval.rs`) now say it is on.

## Tests changed, by category

**Changed on purpose** (they test behaviour the new table changes; updated to the new behaviour):
- `delphi-core` `provenance::tests::the_taint_gated_action_table`: at `L1`/`L0`, `WorktreeWrite` Allow, `Outbound` Red, `DispatchAgent` Allow.
- `delphi-core` `provenance::tests::spec_145_the_switch_is_off_and_gate_is_the_ratified_table` → renamed `spec_145_the_switch_is_on_and_gate_is_the_what_leaves_table`: `TAINT_TABLE`, `Span::root` and `Span::with_ceiling` are `WhatLeaves`; `gate` equals 145's table written out for every tier and action; `gate_in(Ratified, ..)` still equals the old table written out; a tainted span marks writes, under `Ratified` it does not.
- `delphi-core` `provenance::tests::connector_writes_are_red_at_every_taint_level_and_never_denied`: tainted ordinary outbound is Red (was Deny); the old table still Deny. The connector half is unchanged.
- `tools::tests::spec_144_with_the_switch_on_every_roles_default_search_returns_held_text_and_off_142_bs_rule_stands` (the AC-6 test): asserts the switch is on; `held_by_default` is true for every shipped role; `held_for(Ratified)` equals `does_not_act`.
- `tools::tests::spec_144_s5_every_roles_search_returns_research_with_its_marks_behind_the_switch`: asserts the switch is on (it already ran both tables explicitly).
- `tools::tests::spec_145_ac_a2_a_file_written_at_l0_reads_at_l0_in_the_next_mission_until_a_clean_span_rewrites_it`: asserts the switch is on (it already ran both tables).
- `tools::tests::a_tainted_span_writes_only_where_its_output_stays_l0`: a tainted span's mission notes and specs now go through marked `L1`; `context/domains/**` is still refused (still holds); the old table's refusal of all three kept in a pinned second half.
- `artifacts::tests::a_tainted_artifact_goes_only_where_it_reads_back_as_l0`: a tainted `write_html` into `missions/m1/specs/` goes through, the file and its sidecar stamped `L0`; the old table's refusal kept in a pinned second half.
- `engine::tests::a_tainted_span_needs_a_red_approval_to_dispatch` → renamed `a_tainted_span_dispatches_without_a_card_and_the_child_starts_at_its_taint`: no card, the child's `dag.node.added` ceiling is `L0`.
- `timer_tests::a_wake_from_a_timer_set_under_untrusted_input_starts_untrusted_and_needs_a_red_card_to_dispatch` → renamed `…_starts_untrusted_and_its_child_does_too`: no card; the wake's span and its child both start at `L0` (what still holds: waiting launders nothing). Its now-unused `approval` import removed.
- `xenia_read::tests::a_span_that_quarantine_reads_an_l1_record_is_gated_and_one_that_reads_an_l2_summary_is_not` (spec 011 test 22): after the quarantine read, worktree write Allow and marked, outbound Red, dispatch Allow; the child still inherits `L1`, and the clean half is unchanged.

**Pinned to the old table** (they exist to test it; now set `TaintTable::Ratified` explicitly):
- `retrieval::tests::held_text_is_the_default_only_for_the_shipped_roles_that_do_not_act`: the role split through `held_for(Ratified, ..)`; it also asserts every role is on under the table in force.
- `tools::tests::kb_search_gives_held_text_to_a_role_that_does_not_act_and_to_a_builder_only_when_it_asks`: spans under `Ratified`, `held_for(Ratified, ..)`, `Span::gate` instead of the global `gate`.
- `held_text_tests::a_role_that_does_not_act_is_given_held_text_by_default_and_a_builder_only_when_it_asks`: `held_for(Ratified, ..)`. Its private-source and exit assertions are unchanged.
- `tools::tests::spec_145_switched_off_the_laundering_rule_still_refuses`: the span `under(Ratified)`.
- `engine::tests::spec_145_switched_off_a_tainted_dispatch_is_red_and_a_tainted_write_is_refused`: `Settings::taint_table = Ratified` (a new `ratified` helper beside `what_leaves`).
- `connector_run::tests::spec_145_a_tainted_connector_write_is_red_shows_everything_and_only_the_console_approves_it`: its third ("switched off") part runs under `Ratified`.
- `harness_run::tests::spec_145_ac3_a_tainted_web_request_nobody_answers_is_denied_and_switched_off_it_is_refused`: its second ("switched off") part runs under `Ratified`.

**Still holds, unchanged and passing** under the new default: every 145 A test with the switch on (AC-2 to AC-5, AC-7 to AC-10, including `spec_145_ac4_promotion_never_writable_and_git_paths_stay_refused_when_tainted`, `spec_145_ac8_a_tainted_span_may_not_write_a_host_run_file_by_any_path`, `spec_145_ac7_tainted_code_never_reaches_the_network_and_a_clean_spans_command_is_unchanged`, the AC-10 chain); every 145 A2 test; `held_text::tests::every_sender_is_listed_and_every_exit_asks` and every exit test of 142 B (AC-9); `a_span_given_held_text_cannot_promote`; 144 B's private-material tests (`no_search_returns_a_private_source_or_an_answer_record_or_pack_of_a_run_that_read_one_or_cannot_be_traced`, `spec_144_host_reads_…`); `evidence_pack_tests::answers_and_packs_are_labelled_…` (it already ran both tables); `gate_write`'s promotion tests; the tainted-proposal and tainted-command tests.

**No rule that still holds failed after the flip.** The seven engine failures and one core failure of the first run were all tests of the old table's tainted Deny/Red outcomes (above).

## Gates (2026-11-29)

`forge finish --gates --spec 145 --slice B`: tests passed, clippy passed, lint passed; generated files current; no rerun needed. Flaky, unrelated, in an earlier full run: `delphi` `train_run::tests::routing_arms_set_the_assignment_and_a_run_over_its_token_cap_counts_as_not_passed` failed once under a full workspace run (the cap was caught at a look, "stopped at", instead of after the run, "went over"), and passed alone.

## Not verified

- No live run with the switch on.
- The marks through copies by commands, clean commands over marked files, and other write routes stay the accepted risks of 145 §7.
- The golden set was not re-run (see `eval_waived`).
