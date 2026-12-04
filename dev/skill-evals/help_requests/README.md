# Help-request evals

Behavior evals for how a builder asks for help (spec 062 §6.5, amendment 062-A1, AC-14). They test the `request_help`
call a builder writes, not whether a skill is found (that is `dev/skill-evals/*.json`; these files sit in a
subdirectory because `dev/skill_trigger_eval.py` and the `skill_triggers` test read every top-level JSON file there as
trigger rows).

Six cases (`cases.json`), two of each situation the amendment names: a review of a change across files
(`review-three-files`, `review-migration`), a failing test the builder cannot explain (`failing-test`,
`failing-test-snapshot`) and a design question on one function or placement (`design-one-function`,
`design-cross-module`). Each case says which files matter (`must_point_at`) and which lines the situation names
(`named_lines`), and carries one good and at least one bad canned call.

- `checks.py` judges one call against one case: it has `context_pointers` (each `{uri, reason}`), at most 10, a pointer
  to every file that matters, a well-formed line range overlapping the named lines wherever the situation names lines,
  and no `reading_budget` above the default of 60,000 without a stated reason (the word `budget` in `need` or `tried`),
  nor one outside 10,000 to 200,000.
- `run.py` has the self-test and the live runner. Python 3, standard library only.

## Self-test (free, offline, under a second)

    python3 -I dev/skill-evals/help_requests/run.py selftest

Every case's good call must pass and each bad call (no pointers, whole files where lines were named, a file left out,
eleven pointers, a malformed range, a large budget with no reason) must fail; every check must catch at least one bad
call. It exits non-zero on a miss. Run it before trusting a live result.

## Live mode (SPENDS TOKENS)

    python3 -I dev/skill-evals/help_requests/run.py live --dry-run --home <home>
    python3 -I dev/skill-evals/help_requests/run.py live --family claude=<model> --family agy=<model> \
        --home <home> --budget-tokens 200000 --yes [--show] [--case <id>]

For each family and case it makes one model call (`claude -p` or `agy -p --mode plan`, from an empty temporary folder)
with the builder's compact pack, the body of `skills/spec-driven-build/SKILL.md` and the case's situation, and checks
the `request_help` arguments the model replies with. No help task runs and nothing is sent to Delphi. The pack comes
from `--pack-file`, or from the subagent-start hook of the home given (`delphi mcp --hook subagent-start` for the
builder's worker). It refuses to run without `--budget-tokens` and `--yes`, and without one family of each kind; it
skips a call that would take the estimated spend (four bytes to a token) past the budget. **Bar:** 5 of 6 cases on
each family (exit 0 when met).

Not verified: the live path has never been run (that is slice H5, which needs the operator's yes to spend the tokens).
The `claude` and `agy` command lines are the ones `dev/skill_trigger_eval.py` and the bench use, not checked here, and
the token count is an estimate, not the provider's.
