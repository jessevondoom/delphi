---
state: built
date: 2026-12-01
title: "console answers bound to workspace, card, exact action hash and expiry; the enforcement-map row"
---

Built 2026-12-01 (draft pull request, stacked on the spec's PR #939). Added in revision 5 on the architect's review (t_0006): GOVERNANCE §5.4 as amended promises the binding. Before this slice the console's answer already carried the card id and the payload hash, first answer won under the broker's lock, and the timer denied; the workspace and an expiry check at answer time were missing.

What changed:

- `approval::workspace_id`: `ws_` and 16 hex of the blake3 of the workspace's canonical path; the broker is built with it (`Broker::new_unique(workspace)`), every card carries it (`workspace` in `approval.requested` and `approval.list`), and the path itself is never put in a card.
- `Broker::resolve_bound(workspace, id, hash, answer, by)`, under one lock: refused when the card is gone (already answered, replayed, unknown), names another workspace (`WrongWorkspace`), is past its deadline (ended there as timed out, so a late answer never beats a slow timer), or shows another action (`PayloadMismatch`: a changed target or argument). The unbound `resolve` is test-only.
- `approval.resolve` (console) and `approval.relay_resolve` (relay, spec 014) both require `workspace`; the relay process keeps each card's workspace and echoes it. The `delphi` line console (`chat.rs`), `delphi run` and the Ink console (`ui/src/run.ts`, `fold.ts`) send it.
- `context/invariant-enforcement.md`: the row for this invariant.

Verified (tests named after the criterion): `approval::tests::spec_137_ac_20_a_card_carries_its_workspace_and_an_answer_for_another_workspace_is_refused`, `…the_workspace_id_is_stable_short_and_carries_no_path`, `…an_answer_after_the_cards_expiry_is_refused_even_before_the_timer_runs`, `…an_answer_for_a_changed_target_or_argument_is_refused`, `…a_replayed_or_duplicate_answer_is_refused_and_learns_who_answered`, `…of_many_concurrent_answers_exactly_one_commits` (8 threads, 20 rounds); over the console socket `service::tests::approval_cards_are_answered_over_rpc_with_bound_payloads_and_first_answer_wins` (no and another workspace refused, wrong hash refused, second console too late); relay `service::tests::a_relay_can_approve_amber_deny_anything_and_never_approve_red` (another workspace refused); ui `run.test.ts` (the answer carries the workspace).

Not verified: a live console answering a real card against a running daemon (tests only); the app's answer method (spec 138a tests it against the same check); spec 092 authorizations are unchanged (they approve inside the daemon by exact manifest match, not by an answer, so the binding does not apply); `decision.resolve` and the digest stay bound by id and hash only (one daemon per workspace, they are not approval cards); spec 014's text of `approval.relay_resolve`'s parameters does not yet name `workspace`.
