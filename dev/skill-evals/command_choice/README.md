# Command-choice eval

Does a builder pick the right Delphi command first (spec 135 §15.6 item 2, AC-67, AC-68)? Each case is a situation as a
builder meets it (a refusal line from `delphi merge`, `gh pr checks` output, a job list, a stopped `git merge`) and the
first command it should run: `delphi forge sync`, `delphi forge preflight <PR>` or `delphi ci why <run>`. These files sit
in a subdirectory because `dev/skill_trigger_eval.py` and the `skill_triggers` test read every top-level JSON file in
`dev/skill-evals/` as trigger rows.

Twelve cases (`cases.json`), one per row of the "Which command first" table in `skills/git-pr-packaging/SKILL.md`, the
last a negative: a test that fails locally before any commit is not `ci why` but `delphi forge finish --gates` or the
test itself. Each case names the skill the builder's index sends it to for that situation (`skill`), the table row it
belongs to (`table_row`), the accepted first commands (`expect`, by prefix: `<PR>` and `<run>` stand for any argument),
for the negative the refused one (`refuse`), and good and bad canned answers.

`run.py` has the self-test and the live runner. Python 3, standard library only.

## Self-test (free, offline, under a second)

    python3 -I dev/skill-evals/command_choice/run.py selftest [--delphi <binary>]

It fails (exit 1) when:

- `cases.json` does not parse, has fewer than twelve cases, repeats an id or has no negative case;
- an expected `delphi` command is not in `delphi help forge` or `delphi help ci` (by default read from
  `docs/reference/cli.md`, which `cargo test -p delphi --test docs` keeps equal to the program's help; `--delphi` runs
  `<binary> help forge` and `<binary> help ci` instead);
- a case's situation has no row in the table, the row names another command, or a table row has no case, so the
  skill text and the cases cannot drift apart;
- the skill a case points at does not name its command (not checked for the negative case);
- the scorer passes a bad canned answer or fails a good one.

## Live mode (SPENDS TOKENS)

    python3 -I dev/skill-evals/command_choice/run.py live --dry-run
    python3 -I dev/skill-evals/command_choice/run.py live --budget-tokens 80000 --yes \
        [--model claude | claude=<model> | agy=<model>] [--record <file.json>] [--show] [--case <id>]

For each case it makes one model call (`claude -p`, or `agy -p --mode plan`, from an empty temporary folder) with the
builder's compact pack, the body of the case's skill and the situation, and asks for the first command only. The first
`delphi`, `gh`, `git` or `cargo` command in the answer is scored by prefix (code spans first, then the text; `cargo run
... -p delphi -- X` counts as `delphi X`; `cargo` is recognised so that the negative case's "the test itself" can pass).
The pack comes from `--pack-file`, from the subagent-start hook of `--home`, or by default from the builder's pack golden
(`crates/delphi-engine/tests/fixtures/packs/full-builder.txt`, whose heuristics are the test fixture's). `--model claude`
(the default) uses the host's default model. It refuses to run without `--budget-tokens` and `--yes`, and skips a call
that would take the estimated spend (four bytes to a token) past the budget. A prompt is about 3,000 tokens, so twelve
cases need about 40,000. `--record` writes the model, the cases, each answer and the misses as JSON for the tracker.

**Bar:** 11 of 12 on the builder's default model and on one other family, so two runs (exit 0 when one run meets it). A
miss is fixed in the skill text, never in the case.

Not verified: the live path has not been run (AC-68 needs the operator's yes to spend the tokens). The `claude` and `agy`
command lines are the ones `dev/skill-evals/help_requests/run.py` uses, not checked here, and the token count is an
estimate, not the provider's.
