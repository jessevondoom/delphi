# Skill Tools (`scripts/skill-tools/`)

Standalone, zero-dependency Python 3 stdlib CLI tools implementing Artemis's Group 2 deterministic checks (items 6–12 from `handoff-files/artemis-skill-code-sweep.md`).

All tools:
- Require only Python 3 standard library (no external packages, no network calls, no `ARCH-5` CLI changes).
- Support `--help`, `--json` (structured output), and human-readable output (default).
- Exit codes: `0` check passed, `1` check failed, `2` bad input.

## Tools

| # | Tool | Skill(s) | Summary & usage |
|---|------|----------|-----------------|
| 6 | `critical_path.py` | `critical-path-sequencing` | DAG cycle detector, ES/EF/LS/LF forward/backward pass, zero-float critical path, float ledger, WIP-bounded concurrent waves, explicit missing-estimate reporting. <br>`./critical_path.py tasks.json [--wip 2] [--allow-missing-estimates] [--json]` |
| 7 | `strategy_trace.py` | `strategy-kernel`, `strategy-cascade` | Parses `D<n>`, `P<n> (D<m>)`, `A<n> (P<m>)`; flags dangling/orphan IDs, checks `1..=3` policies, missing `Falsifier:`/`Owner:`/`Measure:`/`Stop doing:`, and unpaired `Forecast (YYYY-MM-DD):`/`Tripwire:`. <br>`./strategy_trace.py strategy.md [--json]` |
| 8 | `verify_transcript_quotes.py` | `transcript-action-extraction` | Checks every `verbatim_line` is a whitespace-normalized exact substring of the transcript, verifies 5 non-empty columns per row, flags group owners, and requires `due_date` to be quoted from the line or literal `not stated`. <br>`./verify_transcript_quotes.py --registry actions.md --transcript call.txt [--json]` |
| 9 | `mermaid_lint.py` | `diagram-generation` | Extracts fenced `mermaid` blocks; checks allowed header (`flowchart`, `sequenceDiagram`, `stateDiagram-v2`), quoted labels with spaces/punctuation, no reserved node IDs (`end`, `graph`), node count `<= 12`, and edge label presence. <br>`./mermaid_lint.py doc.md [--max-nodes 12] [--raw] [--allow-empty] [--json]` |
| 10 | `schema_check.py` | `api-contract-design`, `protocol-schema-translation` | Draft 2020-12 JSON Schema subset validator (`type`, `required`, `properties`, `additionalProperties`, `enum`, `minimum`/`maximum`, `minLength`/`maxLength`, `items`, `minItems`/`maxItems`). Checks valid examples pass, invalid examples fail, and greps for banned provider/model IDs. <br>`./schema_check.py contract.md [--json]` or `--schema s.json --valid v.json --invalid i.json` |
| 11 | `scope_ratio.py` | `scope-creep-detection` | Reads `git diff --numstat` (file, stdin, or live git) + JSON/Markdown file-to-criterion mapping table; computes exact in-scope vs unmapped line/file ratios and lists unmapped touched files. <br>`./scope_ratio.py --map map.json [--numstat diff.numstat] [--min-ratio 1.0] [--json]` |
| 12 | `skill_lint.py` | `skill-authoring` | `SKILL-16` linter across `skills/*/SKILL.md`: checks `name == folder` (kebab-case), `description <= 240`, required 5 sections in order (`When to use` with `Not for`, `Steps`, `Output format`, `When facts are missing`, `Done when`), `required_permissions` shell mismatches, and `output_schema` drift. <br>`./skill_lint.py [--skills-dir skills] [--report] [--json]` |

## Tests

```bash
python3 -B -m unittest scripts/skill-tools/test_skill_tools.py
python3 -B -m py_compile scripts/skill-tools/*.py
```
