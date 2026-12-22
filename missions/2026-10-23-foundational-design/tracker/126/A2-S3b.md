---
state: built
date: 2026-12-22
title: "126-A2-S3b: SafeShell classes exclude governed writes (AC-A3-E1-10), the sandbox boundary (E3, E4 §20.3) and no SafeShell off 6a (E5)"
---

Spec 126 §16 erratum 126-A3-E1 (revision 3d), slice A2-S3b, follow-up to A2-S3 (#1325); rebuilt to erratum 126-A3-E5 (§21, revision 1a).

partial: rule 1 (a) trust-root denials and AC-A3-E1-5 move to A2-S4, where those paths are defined

| Slice | Content | State |
| :-- | :-- | :-- |
| A2-S3b (E1) | AC-A3-E1-10 (`safeshell_classes_exclude_governed_writes`): `shellsafe.rs` tests over the Safe classes of `specs/061` §4 show that no redirect, tee or output flag naming a governed path (or `local/ratified*`, `operator/ratified*`) leaves a line Safe. `cargo`, `go` and `pytest` take flags from closed lists; `tr`, `cut` and `uniq` take only their own short flags. After §21 item 5 this holds for lines admitted as SafeShell, which run under 6a. | built (2026-12-21). Partial: the trust-root half is not built |
| A2-S3b (E3, E4) | §19 6a and §20.3: 6a only on a backend and profile in `PROVEN_6A`, network off, every inventory entry denied, and the ownership check from `/`. | built (2026-12-22) |
| A2-S3b (E5) | §21: off 6a no line is SafeShell; it asks as `UnsandboxedExec` (Red when Hard) and runs as on `main` once approved. 6a is decided from the launch's recorded setup result (`Setup6a`, event `shell.setup`); no fallback. The withdrawn code (6b direct path, `execveat` launch, `elfchain.rs`, `shell6b.rs`, taint by rule, `glob_could_match_under`) is removed. | built (2026-12-22) |

Slice contract (criteria to tests), all in `engine::tests::safeshell_boundary` unless named otherwise:

| Criterion | Test | Where it runs |
| :-- | :-- | :-- |
| AC-A3-E3-1 `sandbox_is_the_safeshell_boundary` | `ac_a3_e3_1_sandbox_is_the_safeshell_boundary` | macOS seatbelt (6a, both auto modes); bubblewrap: the line asks (not 6a) |
| AC-A3-E3-5 `fewer_asks_under_6a` | `ac_a3_e3_5_fewer_asks_under_6a_sandbox` | macOS seatbelt |
| AC-A3-E4-3 `sandbox_refuses_governed_links` | `ac_a3_e4_3_sandbox_refuses_governed_links` | macOS seatbelt |
| AC-A3-E5-1 `no_safeshell_off_6a` | `ac_a3_e5_1_no_safeshell_off_6a` (no sandbox, skipped setup; positive control: approved, the fixture runs), `ac_a3_e5_1_no_safeshell_off_6a_sandbox` (bubblewrap as it is; on seatbelt a forced setup failure), `ac_a3_e5_1_a_granted_line_is_still_taint_checked` | all; bubblewrap in the Linux sandbox job |
| AC-A3-E5-2 `setup_result_decides_6a` | `ac_a3_e5_2_setup_result_decides_6a` (skipped and failed setup with the tool on disk; the executor makes no 6a plan without a result), `ac_a3_e5_2_a_failed_denied_or_timed_out_6a_launch_does_not_fall_back_sandbox` (a profile that fails to apply, a launch the sandbox denies, a timeout) | all; the launch cases on seatbelt |
| t_0173 P1 fixes (§20.3, §19 inventory) | `exec::tests::six_a_fails_closed_when_the_home_cannot_be_found`, `exec::tests::the_ownership_walk_fails_on_an_error_other_than_not_found` | all |
| AC-A3-E1-10 | `shellsafe::tests::safeshell_classes_exclude_governed_writes` and the four tests beside it | all |
| Withdrawn by §21 | AC-A3-E3-2, AC-A3-E3-3, AC-A3-E3-4, AC-A3-E4-1, AC-A3-E4-2, AC-A3-E4-4: their tests are removed with the code | n/a |

Notes:

- **Protected-path inventory used for 6a.** A3-E1-S1's inventory does not exist yet. `ExecEnv::protected_inventory` is the governed globs of §16 in both zones and the trust-root state on `main`: `local/ratified.lock`, `local/ratified/`, the home's `operator/ratified.lock` and `operator/ratified/`. The approval store, `approvals/**`, the legacy pin and the ratified ref have no paths before A2-S4.
- **§20.3's sticky exception is as the spec writes it.** A root-owned directory with the sticky bit passes the group-or-other-write check (t_0160 finding 1 is answered by §21 item 3).
- **The operator's own allow rules** still run a line as written with no card, as on `main` (`6b-allow-rule`); the built-in read-only list does not approve a line by itself.
- **Investigation copies** keep their verdict (`specs/116` §8.1: always under the OS sandbox, nothing writable but the copy and its scratch).
- **Not built, waits on A2-S4.** Rule 1 (a)'s four trust-root destinations and AC-A3-E1-5.
- **Residual (iii)** for lines admitted as SafeShell: `cargo`, `go`, `npm`, `make`, `pytest` run repository code; under 6a the sandbox refuses the write.
