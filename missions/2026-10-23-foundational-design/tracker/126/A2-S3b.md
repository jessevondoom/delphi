---
state: built
date: 2026-12-21
title: "126-A2-S3b: SafeShell classes exclude governed writes (AC-A3-E1-10)"
---

Spec 126 §16 erratum 126-A3-E1 (revision 3d), slice A2-S3b, follow-up to A2-S3 (#1325).

partial: rule 1 (a) trust-root denials and AC-A3-E1-5 move to A2-S4, where those paths are defined

| Slice | Content | State |
| :-- | :-- | :-- |
| A2-S3b | AC-A3-E1-10 (`safeshell_classes_exclude_governed_writes`, the release gate for A2-S3): `shellsafe.rs` tests over the Safe classes of `specs/061` §4 show that no redirect, tee or output flag naming a governed path (or `local/ratified*`, `operator/ratified*`) leaves a line Safe. The classifier is tightened where the test found a hole: `cargo`, `go` and `pytest` take flags from closed lists (`closed_flags`), so `-coverprofile`, `--junitxml`, `--basetemp`, `--artifact-dir`, `-o` and the like are Caution; `tr` and `cut` take only their own short flags. | built (2026-12-21): tests in `shellsafe::tests`. Partial against the erratum's slice text: the trust-root half is not built |

Notes:

- **Not built, waits on A2-S4.** Rule 1 (a) names four trust-root destinations: the approval store, `approvals/**`, the legacy pin and the ratified ref. Only `approvals/ledger.jsonl` has a path in the spec (rule 8), and `approvals/` is not on `main`. The store, the pin and the ref have no defined path or name. No name was guessed. AC-A3-E1-5 (a denial witness for each) and the dispatcher classification move to A2-S4 or a slice after it. `local/ratified*` and `operator/ratified*` in the new test are existing `pathguard` coverage (`never_readable`, `never_writable`), not new coverage.
- **The 0.7.6 gate is half met.** The erratum puts both halves before the release. AC-A3-E1-10 is done at the line level; the trust-root half is not.
- **Residual (iii) stays.** `cargo`, `go`, `npm`, `make` and `pytest` are Safe classes that run repository code. What that code writes is not in the line, so no test over the line's pattern can show it never writes a governed or trust-root path. `safe_classes_that_run_repo_code_are_named` records this in the code. The sandbox deny of rule 6 and the observation of rule 7 cover these classes, not the classifier. The operator may want to decide whether AC-A3-E1-10 as written ("every SafeShell class") needs those classes out of SafeShell, or a wording change.
