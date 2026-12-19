---
state: built
date: 2026-12-19
title: "135-A8 A8-S1b: Claude reads for ask_family seats (staged filtered copy, MCP isolation, failover, shared budget ledger, served family, watchdog, Claude probe record)"
---

Slice A8-S1b of amendment 135-A8 (`specs/135` §21), as changed by Erratum E1 (E1.3 part b) and Erratum E2. E2 wins over E1, E1 over §21. Builds on A8-S1a (#1341).

## The operator's decisions (dialog, 2026-12-19)

Recorded verbatim. Each one is also listed under "Needs an erratum", because §21, E1 and E2 do not say it.

1. "ask_family only (Recommended)": the item 2a probe evidence, with no grace, is required of `ask_family` seats only. F2 reviewers keep §14.7 unchanged; the two verdicts are kept apart in the shared record.
2. "Keep 089's order (Recommended)": stall failover for `ask_family` seats uses 089 §17's order (same endpoint, next endpoint, API route), plus §21's budget bound, pinned inputs and a receipt per attempt.
3. "Accept both (Recommended)": (a) a fixed output ceiling per carrier for the budget reservation (no family-table field yet); (b) predict the first endpoint before launch and refuse uncommitted pointers only if it reads. Any failover attempt to a read-capable carrier runs toolless.
4. "One PR (Recommended)": one PR over the line guide; it merges on the operator's words naming the PR.

## Contract

Built in `crates/delphi-engine/src/ask_seat.rs` (new), wired in `service.rs` (`host_ask_family`, `diff_read`), `council.rs` (`panel_foreign_run_ask`), `engine.rs` (the span's `ask` context), `harness_run.rs` (`run_harness`) and `forge_tools.rs` (the probe's read-mediation evidence).

- **Claude reads (AC-A8-2).** A `readonly` request whose predicted first endpoint is a Claude CLI endpoint of the seat's family in the ratified `[access.order]`, with a Claude probe record that holds complete item 2a evidence for the installed version and the current launch flags, runs as a forge reader of a staged copy: `--tools` exactly the read list, an empty working directory, every read judged by `harness_decide` through `forge_tools::gate`. Everything else runs `none (carrier)`. agy stays `none (carrier)` (A8-S2), Copilot too (E1.2, A8-S3), Codex deferred.
- **The staged copy.** The filtered copy of A8-S1a (tracked files at the pinned commit, the secret list removed, the redactor over each file) is written into a fresh directory outside every project and given to the seat as its `forge_read` root; removed when the ask ends. Without `diff` it is the registered project's `HEAD`, resolved once; with `diff` it is the pinned head. On a review (`diff`), the copy's `REVIEW.md` and `GOVERNANCE.md` are the ratified copies (filtered), or absent where the rubric is `none`; the base copies ride as slices, as in A8-S1a. A plain ask's copy holds the tree's own files as ordinary files (E1.1 item 2, E2 item 4).
- **`tools` as run, per launch.** Each launch's receipt carries `tools` (`readonly`, `none` or `none (carrier)`), decided in `run_harness`, never the request. The ask receipt's `tools` is `readonly` when any attempt ran with reads.
- **`uncommitted` (E2 item 3, decision 3b).** Only when the predicted first endpoint reads: each `context_pointers` entry that resolves into a registered project is compared with the pinned commit; bytes that differ, or a path the commit lacks (another project included), refuse the ask before anything is spent, naming it.
- **MCP isolation (AC-A8-10, Claude).** A reading Claude seat keeps `--strict-mcp-config` and no other MCP config; an init that reports any server other than Delphi's bridge stops the seat before the objective.
- **Item 2a evidence (AC-A8-17, Claude).** The background probe records, per harness and version and keyed to the launch flags (read list and isolation flags): an allowed read in the copy returned the file; a read, a glob and a grep outside the copy were refused (no data); a glob or grep rooted in the closed copy; a write and a shell call refused. `ask_family` seats read only on a record with all of it for the current key, no grace (decision 1). F2 reviewers keep §14.7 (grace and verdict unchanged).
- **Failover (AC-A8-11, decision 2).** 089 §17's order is kept; only the first launch of a seat may read, so every retry and failover attempt runs toolless (decision 3b). The copy and the diff were made once from the pinned IDs, so every attempt gets the same bytes (AC-A8-16 failover clause).
- **Shared budget ledger (AC-A8-11, decision 3a).** One ledger per ask against `[seats] max_foreign_tokens`, shared by every seat and attempt. Before each launch the attempt reserves its input bytes (one token each) plus the carrier's fixed output ceiling; an attempt that cannot reserve does not start (`budget`). Before each read the gate allows, the attempt reserves the transcript bound so far plus that call's result bound plus the output ceiling; a call whose bound does not fit is refused and the seat stopped with `budget`. A metered report replaces the attempt's reservations; an attempt with none keeps them as spent.
- **Served family (AC-A8-12).** Per answering attempt: a reported model of the caller's family, or of another family than asked, is `model_mismatch` and the batch `unanswered`; an unmapped model is `family: unverified` with no cross-family credit; none reported is `served: unreported`, bound to the endpoint's family on the Claude CLI only, else `unverified`.
- **Watchdog (AC-A8-13).** A reading ask seat is a forge reader, so §14.7 rule 4's watchdog is armed and stops it on an ungated call.
- **Receipts.** One receipt per attempt (endpoint, `tools` as run, served model, pinned IDs); one batch receipt per batch listing its attempts' seat ids in order.

## Acceptance criteria and tests

Tests carry `specs/135 AC-A8-…` in their doc comments.

| AC | In this slice | Test |
| :-- | :-- | :-- |
| AC-A8-2 | Claude: the read list, an empty working directory, a read outside the copy refused by `harness_decide`; through the daemon, a staged copy and `readonly` receipts | `ask_family_on_claude_reads_only_inside_the_copy`, `spec_135_a8_s1b_a_claude_seat_reads_a_staged_copy_and_refuses_uncommitted_pointers` |
| AC-A8-6 (Claude) | a write or shell call refused at the gate | `ask_family_readonly_write_or_shell_is_refused_on_each_carrier` |
| AC-A8-7 (Claude) | a read outside the copy, or through a symlink in it, refused | `ask_family_readonly_reads_outside_the_copy_or_through_a_symlink_are_refused` |
| AC-A8-9 (read cases) | the staged copy carries the ratified rubric on a review; `none` leaves no file at the rubric path | `ask_family_staged_copy_carries_the_ratified_rubric` |
| AC-A8-10 (Claude) | strict MCP config, no other config; an init with another server stops the seat; the bridge offers only read tools | `ask_family_readonly_seat_starts_no_other_mcp_server_and_only_read_tools`, `a_reading_claude_seat_accepts_only_the_bridge_at_init` |
| AC-A8-11 | failover in the same seat slot; per-call bounds, measured on the part of the copy a call names; refused tool loop; concurrent reservations; no report keeps it; no retry without budget; the API route reserves from the ledger and writes its receipt; a batch that cannot fit is refused before any task; a receipt per attempt and a batch receipt. (A late usage report is not reconciled in production: `Ledger::late` exists but no carrier reports late, so the claim is not made.) | `ask_family_silent_seat_fails_over_within_its_family_and_budget`, `ask_family_api_failover_reserves_from_the_ledger_and_writes_its_receipt`, `spec_135_a8_s1b_a_batch_whose_bound_cannot_fit_is_refused_up_front`, `ask_family_batch_receipt_lists_its_attempts`, `the_ledger_reserves_bounds_and_settles_them`, `two_concurrent_attempts_cannot_both_reserve_the_last_remainder`, `a_tool_loop_is_stopped_when_its_next_bound_does_not_fit`, `a_result_bound_comes_from_the_part_of_the_copy_the_call_names` |
| AC-A8-12 | `model_mismatch`, `unreported`, `unverified`, the Claude CLI bound by endpoint; through the daemon, a stand-in Copilot of the caller's family is `unanswered` with no failover to another family's endpoint, one reporting no model is `unverified` (an unmapped reported model is already refused by the carrier's own check); the check runs on an API attempt's receipt; an API endpoint of another family never serves an ask seat's turn | `ask_family_served_family_is_checked_on_a_multi_family_carrier`, `spec_135_a8_s1b_a_copilot_seat_of_the_wrong_family_is_unanswered`, `ask_family_api_failover_reserves_from_the_ledger_and_writes_its_receipt`, `ac_a2_6_a_named_family_served_by_another_is_marked_substituted_and_not_cross_family` (now `model_mismatch`), the daemon test of AC-A8-2 (Claude bound by endpoint) |
| AC-A8-13 | an ungated call stops a reading ask seat | `ask_family_readonly_watchdog_stops_an_ungated_call` |
| AC-A8-16 (failover, `uncommitted`) | the failover runs toolless on the same pinned bytes; pointer excerpts are cut from the bytes at the pinned commit, taken once at staging, never from the live tree (a later batch sees them after a live edit); an uncommitted pointer is refused when the first endpoint reads, not otherwise | `ask_family_silent_seat_fails_over_within_its_family_and_budget` (same pinned IDs, retry tool-less), `ask_family_pointer_excerpts_come_from_the_pinned_bytes`, `spec_135_a8_s1b_a_later_batch_sees_the_pointer_at_the_pinned_commit`, `staging_checks_pointers_against_the_pinned_commit_first`, `uncommitted_pointers_are_refused_by_name`, the daemon test of AC-A8-2; `toolless_ask_keeps_todays_pointer_rule` (A8-S1a) for "not otherwise" |
| AC-A8-17 (Claude) | the probe record holds the evidence per version and per key; the key is the reading launch's own built argument vector (per-launch values masked) plus its settings; a launch whose key has no evidence is not started as a reader and runs tool-less, and asks the probe for its key; F2 keeps its grace. Inferred, not shown: the probe's own launch is not the seat's (it adds Write and Bash to see them refused), so its evidence is bound to the key of the seat launch that asked for it, on the reasoning that the gate's mediation does not depend on the masked values | `forge_probe_records_read_mediation_evidence_per_carrier`, `ask_family_reads_turn_off_when_the_launch_flags_change`, the daemon test of AC-A8-2 |
| AC-A8-14 | tool description and docs regenerated | docs drift test |

Not in this slice: agy (A8-S2) and Copilot (A8-S3) parts of AC-A8-6, -7, -10, -17; AC-A8-1 probe clause; AC-A8-3; gate wiring (A8-W1).

## Needs an erratum (for the architect)

- **Decision 1** ("ask_family only"): §21 item 2a reads as if it applied to every forge seat; the operator limited the no-grace evidence rule to `ask_family` seats.
- **Decision 2** ("Keep 089's order"): §21 item 4 says one retry on the family's next endpoint; the operator kept 089 §17 (same endpoint, next endpoint, API route).
- **Decision 3a**: the output ceiling is a fixed constant per carrier (`ask_seat::output_ceiling`), not the family table's maximum output.
- **Decision 3b**: the first endpoint is predicted before launch; `uncommitted` applies only when it reads; every failover attempt runs toolless.
- **Decision 4**: one PR over the line guide.
- **Tool-result bound.** §21 item 4 counts "the tool result" in a call's bound, which is not known before the call runs. This slice bounds it from the copy Delphi made, on the part of it the call's `path` names: a `Read` by the file's size plus line-number overhead; a glob, a listing or a file-listing grep (`files_with_matches`, the default) by the paths under `path`; a counting grep by those paths plus a number each; a grep showing lines by the bytes under `path` plus a path and number per line; a call with no path inside the copy by the whole copy; each plus a fixed per-result overhead. Unverified against the CLI's own result framing.
- **What the launch bound leaves out.** The launch bound counts Delphi's system prompt and user prompt, not the Claude CLI's own system prompt or its tool schemas, so it is low by their size. Not fixed in code (review of #1351, P2 5).
- **`CLAUDE_CODE_MAX_OUTPUT_TOKENS`.** The reservation counts the 8,192-token ceiling this variable sets; that the Claude CLI honours it in a `-p` stream launch is unverified (review of #1351, P2 5).
- **API failover across families.** Before this change 089 §17's API step could route an `ask_family` seat to an API endpoint of another family (the route only prefers the span's family). Failover now stays in the seat's family: the API step is skipped when its route is another family's endpoint, and a turn on such an endpoint is refused.
- **The probe's launch and the seat's.** The evidence key is the seat launch's own flags; the probe that produces the evidence runs a different launch (write and shell tools added). Binding the evidence to the seat's key is an inference the spec does not state.
- **No registered project.** A `readonly` request from a directory in no registered project has no copy to stage: it runs `none (carrier)`, with a note.
- **The ledger and today's defaults.** §21 item 4 counts every input byte as a token for every attempt, tool-less ones included. At the default `[seats] max_foreign_tokens = 100000` a diff batch near the default batch size (about 112 KB at the 150 KB prompt budget) cannot reserve its launch bound and is now refused up front with `budget` and "Nothing was spent", where before this slice it ran; and a reading seat with a 10 KB brief affords few reads. The default is left unchanged: the operator is deciding on an erratum to raise it.
- **Spec 153 AC-A2-6.** A named family served by another family used to be answered and marked `family_substituted`; §21 item 6 makes it `model_mismatch` and unanswered. The AC-A2-6 test now asserts the new rule.
- **The seat's note.** A reading `ask_family` seat gets the forge reader's harness note, which calls the copy "the branch under review"; on a plain ask it is the project's committed files.

## Not verified

- That the Claude CLI honours `CLAUDE_CODE_MAX_OUTPUT_TOKENS` in a `-p` stream launch (the reservation counts 8,192).
- The live probe's new steps (outside read, glob and grep, rooted glob, shell) on a real Claude CLI: not run; no seat reads until a probe records the evidence.
- The next-endpoint step of 089 §17 with an `ask_family` seat (the same-endpoint retry and the API route are tested).
- The tool-result bound against the CLI's real result framing.
