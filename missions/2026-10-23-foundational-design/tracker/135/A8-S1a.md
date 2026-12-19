---
state: built
date: 2026-12-19
title: "135-A8 A8-S1a: ask_family inputs and receipts (filtered pinned copy, tools as run, rubric copies on reviews); every seat none (carrier)"
---

Slice A8-S1a of amendment 135-A8 (`specs/135` §21), as changed by Erratum E1 (E1.3 part a) and Erratum E2 (items 1 to 4). E2 wins over E1, E1 over §21.

## Contract

Built in `crates/delphi-engine/src/ask_inputs.rs` (new), wired in `service.rs` (`host_ask_family`, `diff_read`), with git reads in `worktree.rs` and the key `[forge] ask_family_tools` (ratified: `lock::PINNED_KEYS`).

- `tools: "none" | "readonly"` on `ask_family`; default `readonly` for every seat, or the ratified `[forge] ask_family_tools`. Recorded **as run**: `none`, or `none (carrier)` for a `readonly` request, since no carrier has reads yet (agy until A8-S2, Claude until A8-S1b, Copilot until A8-S3, Codex deferred). The endpoint check against the ratified `[access.order]` is a tested function; while every carrier is closed it cannot change the result.
- The secret list (one constant) filters every provider-bound input: diff files on it, renames and copies by either side, are left out and every path of the block is named in `cut`; the paths come from `git diff --name-status -z` on the pinned IDs, and a block that cannot be matched to its entry (a quoted header) is cut, failing closed; a pointer in any zone is judged; a `context_pointers` entry on it is refused before anything is spent; the redactor runs over the diff text and over pointer excerpts of tool-less seats; the rubric files are filtered too and a change refuses with `rubric_redacted (<file>)`.
- The filtered copy at a pinned commit (tracked files only, the list removed, the redactor run over each text file) is built and tested; nothing stages it yet, because no seat runs with reads in A8-S1a.
- `[forge] ask_family_tools` is `readonly` or `none`; any other value is refused when the config loads.
- Pinning: a `diff` ask resolves base and head to commit IDs once and diffs those IDs; the receipt records both and the diff's hash.
- Rubric copies only on reviews (`diff` set; no other review marker exists today). The ratified `REVIEW.md` and `GOVERNANCE.md` come from `<workspace>/local/ratified/` for the workspace's home project only. No workspace records the project it was created for, so the home project is known only when exactly one project is registered; with more than one, no project gets the ratified rubric (`rubric: none`) and the receipt's `rubric_note` says why (fail closed). Every other project is `rubric: none`. The ratified copies are read only when they match `local/ratified.lock`. The base's own copies are read at the pinned base ID as `base/REVIEW.md` and `base/GOVERNANCE.md`; a base without the file is no drift; any other failed read refuses with `base_rubric_unreadable (<file>)`. Drift is recorded as `rubric_drift: [{file, lines}]`, never refused. A plain ask records `rubric: not sent`.
- The ask receipt (`ask.receipt` event, and `ask_receipt` in the answer): `tools`, `tools_requested`, `pinned`, `rubric`, `rubric_snapshot` (SHA-256 per file, `none` where none), `rubric_drift`, `rubric_conflict_noted`, `required_eligible` with its reason and the label `informational until A8-W1`. Each seat receipt in the answer carries `tools` as run.
- The receipt-to-target match (`ask_inputs::receipt_counts`): project, mode, head, base, daemon issuance, then the snapshot recomputed from the ratified store and the gate's own base, failing closed on any unreadable source. Called by nothing (A8-W1 wires F2; spec 153 V0 the approval check).
- The `uncommitted` refusal is not built (E2 item 3): tool-less asks keep today's pointer rule.

## Acceptance criteria and tests

| AC | In this slice | Test |
| :-- | :-- | :-- |
| AC-A8-1 (tool-less clause) | agy with no passed probe runs `none (carrier)` | `ask_family_on_agy_reads_only_after_its_probe` (tool-less clause only) |
| AC-A8-3 (tool-less clause, E1.2) | Copilot runs `none (carrier)` | `copilot_readonly_follows_its_probe` (tool-less clause only) |
| AC-A8-4 | Codex stays tool-less and says so | `ask_family_on_codex_stays_toolless_and_says_so` |
| AC-A8-5 | `tools: none` or the ratified key runs `none`; no argument defaults to `readonly` for `red-team` and `strategist`; an endpoint outside the family's ratified order runs `none (carrier)` | `ask_family_tools_none_runs_toolless`, `ask_family_readonly_is_the_default_for_every_role` |
| AC-A8-8 | the copy holds tracked files at the pinned commit without the listed files | `ask_family_copy_holds_tracked_files_without_secrets` |
| AC-A8-9 (tool-less cases, E1 rewrite, E2 additions) | ratified and base copies, drift recorded, `rubric_redacted`, `base_rubric_unreadable`, conflict line, other project `none`, plain ask `not sent`, gate-time match | `ask_family_copy_carries_the_ratified_rubric`, `ask_family_rubric_drift_is_recorded_not_refused`, `ask_family_other_project_gets_its_own_rubric_or_none`, `plain_ask_sends_no_rubric`, `only_the_home_project_has_the_ratified_rubric`, `receipt_counts_only_for_its_own_target_and_rubric` |
| AC-A8-15 (tool-less inputs) | marker in `.env.local`, an `id_ed25519` hunk, a rename or copy of it, a pointer to `.aws/credentials` never reaches the carrier; a known-shape token is redacted in the copy | `every_provider_bound_input_is_filtered_by_the_secret_list` |
| AC-A8-16 (pinning clause) | the receipt names the pinned IDs and the diff hash; the diff is made from those IDs | `ask_family_pins_base_and_head_across_attempts` (pinning clause only) |
| E2 item 3 | a tool-less ask with a pointer into a dirty tree is not refused | `toolless_ask_keeps_todays_pointer_rule` |
| AC-A8-14 | tool description, config reference and schema regenerated | docs drift test (`cargo test -p delphi --test docs`) |

Not in this slice: the read-enabled cases of AC-A8-9, AC-A8-2, -6, -7, -10, -11, -12, -13, -17, the failover clause of -16, and the `uncommitted` refusal (A8-S1b, A8-S2, A8-S3); the bridge-result clause of AC-A8-15 (a tool-less seat has no bridge); gate wiring (A8-W1).

## Needs an erratum (for the architect)

- **`rubric_unreadable (<file>)`**: a refusal this slice adds that §21, E1 and E2 do not name. The ask is refused, before anything is spent, when a ratified `REVIEW.md` or `GOVERNANCE.md` cannot be read or does not match its `local/ratified.lock` entry (an edit made outside `/ratify`). E1.1 names only `base_rubric_unreadable` and `rubric_redacted`.
- **Home project with more than one registered project**: E2 item 2 assumes the workspace knows the repository it was created for; no record exists, so this slice fails closed (above). An erratum may define the record.
