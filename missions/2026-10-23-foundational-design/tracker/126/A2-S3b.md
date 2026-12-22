---
state: built
date: 2026-12-22
title: "126-A2-S3b: SafeShell classes exclude governed writes (AC-A3-E1-10) and the sandbox boundary of erratum E3"
---

Spec 126 §16 erratum 126-A3-E1 (revision 3d), slice A2-S3b, follow-up to A2-S3 (#1325).

partial: rule 1 (a) trust-root denials and AC-A3-E1-5 move to A2-S4, where those paths are defined

| Slice | Content | State |
| :-- | :-- | :-- |
| A2-S3b (E1) | AC-A3-E1-10 (`safeshell_classes_exclude_governed_writes`, the release gate for A2-S3): `shellsafe.rs` tests over the Safe classes of `specs/061` §4 show that no redirect, tee or output flag naming a governed path (or `local/ratified*`, `operator/ratified*`) leaves a line Safe. The classifier is tightened where the test found a hole: `cargo`, `go` and `pytest` take flags from closed lists (`closed_flags`), so `-coverprofile`, `--junitxml`, `--basetemp`, `--artifact-dir`, `-o` and the like are Caution; `tr` and `cut` take only their own short flags. | built (2026-12-21): tests in `shellsafe::tests`. Partial against the erratum's slice text: the trust-root half is not built |
| A2-S3b (E3) | Erratum 126-A3-E3 (§19, rule 6a/6b), AC-A3-E3-1 to 5, and the P2 of the #1408 read (`go test -vet=off`). See the contract below. | built (2026-12-22) |

Slice contract (criteria to tests):

| Criterion | Test | Where it runs |
| :-- | :-- | :-- |
| AC-A3-E3-1 `sandbox_is_the_safeshell_boundary` | `engine::tests::safeshell_boundary::ac_a3_e3_1_sandbox_is_the_safeshell_boundary` | macOS seatbelt (6a, both auto modes, every inventory entry, symlink, case variant, `..`, a hard link placed beforehand, one outbound connection, a profile missing one entry goes to 6b); Linux bubblewrap asserts the line is decided under 6b |
| AC-A3-E3-2 `classified_argv_is_what_runs` | `ac_a3_e3_2_classified_argv_is_what_runs` (sandbox off), `ac_a3_e3_2_classified_argv_is_what_runs_on_the_sandbox_route` (bubblewrap, and a seatbelt profile that does not qualify), `ac_a3_e3_2_a_failed_6a_setup_or_an_open_network_starts_nothing_sandbox` (seatbelt) | all; the bwrap route in the Linux sandbox job |
| AC-A3-E3-3 `program_identity_pinned` | `ac_a3_e3_3_program_identity_pinned`, `ac_a3_e3_3_a_program_swapped_after_resolution_is_not_what_runs` (Linux: the opened file runs; elsewhere the line asks), `shell6b::tests::shellsafe_6b_resolves_outside_the_worktree_and_refuses_what_the_span_can_write`, `shellsafe_6b_clears_what_selects_code` | all |
| AC-A3-E3-4 `unevaluable_lines_ask` | `ac_a3_e3_4_unevaluable_lines_ask`, `shell6b::tests::shellsafe_6b_expands_variables_quotes_and_globs_as_a_shell_does` | all |
| AC-A3-E3-5 `fewer_asks_under_6a` | `ac_a3_e3_5_fewer_asks_under_6a_sandbox` (both lines exit 0 with output; `FLAGS` is `--offline --doc` and the fixture's one doctest must pass; the test grants the toolchain, `/private/etc/ssl`, the Xcode bundle and its licence file read-only, as an operator's `[exec] toolchain` would) | macOS seatbelt |
| t_0130 P1 1: Hard after expansion is Red | `ac_a3_e3_2_a_hard_match_found_only_after_expansion_is_red` | all |
| t_0130 P1 3: 6b output taint by what is read | `shell6b::tests::shellsafe_6b_read_provenance_follows_the_files_and_taints_what_it_cannot_establish`, `ac_a3_e3_2_direct_output_taints_by_what_it_actually_reads` (Linux; a real `cat`, asserting the bytes read and a taint recorded before the result) | all; dispatcher on Linux |
| AC-A3-E4-1 `direct_needs_descriptor_launch` | `ac_a3_e4_1_direct_needs_descriptor_launch` (pathname swap), `ac_a3_e4_1_direct_needs_descriptor_launch_routes` (skipped setup, failed setup, macOS), `ac_a3_e3_2_classified_argv_is_what_runs_on_the_sandbox_route` (bubblewrap) | all; the descriptor launch on Linux only |
| AC-A3-E4-2 `direct_checks_the_loader` | `elfchain::tests::ac_a3_e4_2_*` (synthetic ELF objects and an injected loader root), `ac_a3_e4_2_a_system_read_and_print_tool_passes` (Linux) | all; the system tool on Linux |
| AC-A3-E4-3 `sandbox_refuses_governed_links` | `ac_a3_e4_3_sandbox_refuses_governed_links` | macOS seatbelt |
| AC-A3-E4-4 `direct_taint_by_rule` | `ac_a3_e4_4_direct_taint_by_rule` (Linux, real `cat`, `grep`, `find`), `shell6b::tests::shellsafe_6b_taint_by_rule` | rule on all; dispatcher on Linux |
| AC-A3-E1-10 | `shellsafe::tests::safeshell_classes_exclude_governed_writes` and the four tests beside it (unchanged), plus `shell6b::tests::shellsafe_6b_quoted_words_reach_the_classifier_unchanged` | all |
| P2 (#1408 read) `-vet=off` | `shellsafe::tests::build_and_test_tools_take_no_flag_that_names_an_output_place` (positive witness) | all |

Notes:

- **Protected-path inventory used for 6a.** A3-E1-S1's inventory does not exist yet. `ExecEnv::protected_inventory` is the governed globs of §16 in both zones (`team/specs`, `team/missions/**/specs`, `local/specs`, `local/missions/**/specs`) and the trust-root state that exists on `main`: the workspace's `local/ratified.lock` and `local/ratified/`, and the home's `operator/ratified.lock` and `operator/ratified/`. The approval store, `approvals/**`, the legacy pin and the ratified ref have no paths before A2-S4 and are not in it.
- **6b is stricter than `main` on purpose.** One command, no pipes or redirects; only read-and-print tools; the operator's own allow rules still run a line as written; the built-in read-only list no longer approves a line by itself. Investigation copies keep their old verdict (always sandboxed, `specs/116` §8.1).
- **6b runs a line with no card only where Delphi can launch the opened file:** Linux with no sandbox tool (`execveat` on the open descriptor). macOS has no `fexecve`, and a sandbox tool (bubblewrap, a seatbelt profile that falls short of 6a) starts its program by path in its own view. On those routes the line is resolved and checked, then asks (`ExecEnv::launches_opened_file`); on macOS a SafeShell line with no card comes from 6a. Scripts are not SafeShell under 6b (the kernel finds the interpreter by the path written in the script).

- **Not built, waits on A2-S4.** Rule 1 (a) names four trust-root destinations: the approval store, `approvals/**`, the legacy pin and the ratified ref. Only `approvals/ledger.jsonl` has a path in the spec (rule 8), and `approvals/` is not on `main`. The store, the pin and the ref have no defined path or name. No name was guessed. AC-A3-E1-5 (a denial witness for each) and the dispatcher classification move to A2-S4 or a slice after it. `local/ratified*` and `operator/ratified*` in the new test are existing `pathguard` coverage (`never_readable`, `never_writable`), not new coverage.
- **The 0.7.6 gate is half met.** The erratum puts both halves before the release. AC-A3-E1-10 is done at the line level; the trust-root half is not.
- **Residual (iii) stays.** `cargo`, `go`, `npm`, `make` and `pytest` are Safe classes that run repository code. What that code writes is not in the line, so no test over the line's pattern can show it never writes a governed or trust-root path. `safe_classes_that_run_repo_code_are_named` records this in the code. The sandbox deny of rule 6 and the observation of rule 7 cover these classes, not the classifier. The operator may want to decide whether AC-A3-E1-10 as written ("every SafeShell class") needs those classes out of SafeShell, or a wording change.
- **6b output taint (t_0130 P1 3).** The sources of a Direct line are established from the files before the run and again after: an operand through links, the tree under a directory operand (and the worktree for `ls`, `find`, `grep -r` with none), a file with more than one name, a read outside the worktree, a walk past 20,000 entries, and a lookup that fails other than "not found" all taint; a signature that differs after the run taints. A missing operand is no read (`head -n 1`). The input is not bound by descriptor: passing `/dev/fd/N` would change what the tools print. A swap that is undone before the post-run check is not seen.
- **Loader and libraries (t_0130 P1 2) and the alias snapshot (P1 4)** wait for erratum 126-A3-E4.
- **Erratum 126-A3-E4 (§20) built.** 6b Direct only on a route chosen to run unsandboxed on Linux (a skipped or failed setup asks); the loader chain is read from the ELF headers (`elfchain.rs`, glibc cache and musl path file modelled, every candidate and every searched directory checked); 6a needs a backend and profile version in `PROVEN_6A` and §20.3's ownership check, and a governed file with a second link sends the launch to 6b (the hard-link alias scan of E3 is gone); taint is decided by the trust rules before launch (`shell6b::taint_by_rule`), the before-and-after snapshot is gone, and walks that follow links ask.
