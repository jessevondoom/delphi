#!/usr/bin/env python3
"""Unit tests for standalone deterministic tools in scripts/skill-tools/."""

from __future__ import annotations

import json
import subprocess
import sys
import tempfile
import unittest
from pathlib import Path

TOOLS_DIR = Path(__file__).resolve().parent
REPO_ROOT = TOOLS_DIR.parent.parent


def run_tool(name: str, args: list[str], stdin_data: str | None = None) -> subprocess.CompletedProcess[str]:
    return subprocess.run(
        [sys.executable, "-B", str(TOOLS_DIR / name), *args],
        input=stdin_data,
        capture_output=True,
        text=True,
        check=False,
    )


class TestCriticalPath(unittest.TestCase):
    def test_valid_dag_with_wip(self) -> None:
        payload = {
            "tasks": [
                {"id": "A", "depends_on": [], "estimate": "2h"},
                {"id": "B", "depends_on": ["A"], "estimate": "4h"},
                {"id": "C", "depends_on": ["A"], "estimate": "1h"},
                {"id": "D", "depends_on": ["B", "C"], "estimate": "3h"},
            ]
        }
        proc = run_tool("critical_path.py", ["-", "--wip", "1", "--json"], json.dumps(payload))
        self.assertEqual(proc.returncode, 0, proc.stderr + proc.stdout)
        data = json.loads(proc.stdout)
        self.assertTrue(data["ok"])
        self.assertEqual(data["project_duration"], 9.0)
        self.assertEqual(data["critical_path"], ["A", "B", "D"])
        c_row = next(r for r in data["float_ledger"] if r["id"] == "C")
        self.assertEqual(c_row["float"], 3.0)
        self.assertFalse(c_row["critical"])
        self.assertTrue(all(len(w) <= 1 for w in data["execution_waves"]))

    def test_cycle_and_missing_estimate_fail(self) -> None:
        cyc = {"tasks": [{"id": "A", "depends_on": ["B"], "estimate": 1}, {"id": "B", "depends_on": ["A"], "estimate": 1}]}
        proc = run_tool("critical_path.py", ["-", "--json"], json.dumps(cyc))
        self.assertEqual(proc.returncode, 1)
        data = json.loads(proc.stdout)
        self.assertTrue(any("Cycle detected" in e for e in data["errors"]))

        miss = {"tasks": [{"id": "A", "depends_on": []}]}
        proc2 = run_tool("critical_path.py", ["-", "--json"], json.dumps(miss))
        self.assertEqual(proc2.returncode, 1)
        self.assertEqual(json.loads(proc2.stdout)["missing_estimates"], ["A"])

        proc3 = run_tool("critical_path.py", ["-", "--allow-missing-estimates", "--json"], json.dumps(miss))
        self.assertEqual(proc3.returncode, 0)
        self.assertEqual(json.loads(proc3.stdout)["missing_estimates"], ["A"])

    def test_bad_input(self) -> None:
        proc = run_tool("critical_path.py", ["-"], "{not json")
        self.assertEqual(proc.returncode, 2)

    def test_day_estimate_labeled_as_hours(self) -> None:
        payload = {"tasks": [{"id": "A", "depends_on": [], "estimate": "2d"}]}
        proc_json = run_tool("critical_path.py", ["-", "--json"], json.dumps(payload))
        self.assertEqual(proc_json.returncode, 0, proc_json.stderr + proc_json.stdout)
        data = json.loads(proc_json.stdout)
        self.assertEqual(data["project_duration"], 16.0)
        self.assertEqual(data["duration_unit"], "h")
        self.assertEqual(data["units"], ["h"])
        self.assertEqual(data["input_units"], ["d"])

        proc_human = run_tool("critical_path.py", ["-"], json.dumps(payload))
        self.assertEqual(proc_human.returncode, 0, proc_human.stderr + proc_human.stdout)
        self.assertIn("Project Duration: 16.0 (h)", proc_human.stdout)
        self.assertNotIn("(d)", proc_human.stdout)
        self.assertIn("Dur (h)", proc_human.stdout)

    def test_mixed_unitless_and_explicit_units_rejected(self) -> None:
        payload = {
            "tasks": [
                {"id": "A", "depends_on": [], "estimate": "2d"},
                {"id": "B", "depends_on": ["A"], "estimate": 1},
            ]
        }
        proc = run_tool("critical_path.py", ["-", "--json"], json.dumps(payload))
        self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
        data = json.loads(proc.stdout)
        self.assertFalse(data["ok"])
        self.assertTrue(any("Mixed bare unitless" in e for e in data["errors"]))


class TestStrategyTrace(unittest.TestCase):
    VALID_DOC = """# Strategy: faster checkout

## Diagnosis
- D1: Checkout is slow because every page load calls the tax service.
  Falsifier: p99 stays above 2 s with the tax call cached.

## Guiding policies
- P1 (D1): Take the tax call off the page-load path.

## Actions
- A1 (P1): Cache tax rates per region.
  Owner: payments
  Measure: p99 under 1 s by 2027-01-31
  Stop doing: per-request tax lookups

- Forecast (2027-03-31): checkout is the fastest step in both regions.
  Tripwire: p99 above 1.5 s at the 2027-02-15 review.
"""

    def test_valid_strategy(self) -> None:
        proc = run_tool("strategy_trace.py", ["-", "--json"], self.VALID_DOC)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        data = json.loads(proc.stdout)
        self.assertTrue(data["ok"])
        self.assertEqual(data["counts"]["policies"], 1)
        self.assertEqual(data["counts"]["forecasts"], 1)

    def test_invalid_strategy_catches_all_gaps(self) -> None:
        bad = """
## Diagnosis
- D1: Slow.
- D2: Unused.
  Falsifier: observed.

## Guiding policies
- P1 (D1): One.
- P2 (D9): Dangling.
- P3 (D1): Three.
- P4 (D1): Four exceeds limit.

## Actions
- A1 (P1): Do thing.
- A2 (P99): Dangling policy.
  Owner: alice
  Measure: metric
  Stop doing: old

- Forecast (2027-03-31): Unpaired forecast.
  Tripwire:
"""
        proc = run_tool("strategy_trace.py", ["-", "--json"], bad)
        self.assertEqual(proc.returncode, 1)
        errs = "\n".join(json.loads(proc.stdout)["errors"])
        self.assertIn("1 to 3 guiding policies", errs)
        self.assertIn("dangling reference to 'D9'", errs)
        self.assertIn("Orphan diagnosis 'D2'", errs)
        self.assertIn("missing non-empty 'Falsifier:'", errs)
        self.assertIn("missing non-empty 'Owner:'", errs)
        self.assertIn("missing non-empty 'Measure:'", errs)
        self.assertIn("missing non-empty 'Stop doing:'", errs)
        self.assertIn("Empty 'Tripwire:'", errs)


class TestVerifyTranscriptQuotes(unittest.TestCase):
    TRANSCRIPT = """[00:01] Alice: I will send the updated budget spreadsheet by Friday.
[00:05] Bob: I can review the API contract after lunch.
"""

    def test_valid_registry(self) -> None:
        reg = """## Action Registry
| owner | deliverable | due_date | verbatim_line | speaker |
| --- | --- | --- | --- | --- |
| Alice | Updated budget spreadsheet | Friday | I will send the updated budget spreadsheet by Friday. | Alice |
| Bob | Review API contract | not stated | I can review the API contract after lunch. | Bob |
"""
        with tempfile.TemporaryDirectory() as tmp:
            rp = Path(tmp) / "reg.md"
            tp = Path(tmp) / "tr.txt"
            rp.write_text(reg, encoding="utf-8")
            tp.write_text(self.TRANSCRIPT, encoding="utf-8")
            proc = run_tool("verify_transcript_quotes.py", ["--registry", str(rp), "--transcript", str(tp), "--json"])
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            self.assertTrue(json.loads(proc.stdout)["ok"])

    def test_invalid_registry_flags_errors(self) -> None:
        reg = """## Action Registry
| owner | deliverable | due_date | verbatim_line | speaker |
| --- | --- | --- | --- | --- |
| the team | Updated budget | Monday | I will send the budget soon. | Alice |
| Bob | Review contract | not stated | | Bob |
"""
        with tempfile.TemporaryDirectory() as tmp:
            rp = Path(tmp) / "reg.md"
            tp = Path(tmp) / "tr.txt"
            rp.write_text(reg, encoding="utf-8")
            tp.write_text(self.TRANSCRIPT, encoding="utf-8")
            proc = run_tool("verify_transcript_quotes.py", ["--registry", str(rp), "--transcript", str(tp), "--json"])
            self.assertEqual(proc.returncode, 1)
            errs = "\n".join(json.loads(proc.stdout)["errors"])
            self.assertIn("Group/non-individual owner", errs)
            self.assertIn("not a whitespace-normalized exact substring", errs)
            self.assertIn("due_date 'Monday'", errs)
            self.assertIn("Empty column 'verbatim_line'", errs)

    def test_table_without_outer_pipes_parsed(self) -> None:
        reg_ok = """## Action Registry
owner | deliverable | due_date | verbatim_line | speaker
--- | --- | --- | --- | ---
Alice | Updated budget spreadsheet | Friday | I will send the updated budget spreadsheet by Friday. | Alice
Bob | Review API contract | not stated | I can review the API contract after lunch. | Bob
"""
        with tempfile.TemporaryDirectory() as tmp:
            rp = Path(tmp) / "reg.md"
            tp = Path(tmp) / "tr.txt"
            rp.write_text(reg_ok, encoding="utf-8")
            tp.write_text(self.TRANSCRIPT, encoding="utf-8")
            proc = run_tool("verify_transcript_quotes.py", ["--registry", str(rp), "--transcript", str(tp), "--json"])
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            data = json.loads(proc.stdout)
            self.assertTrue(data["ok"])
            self.assertEqual(data["row_count"], 2)

        reg_bad = """## Action Registry
owner | deliverable | due_date | verbatim_line | speaker
--- | --- | --- | --- | ---
Alice | Updated budget spreadsheet | Friday | This quote is not in the transcript. | Alice
"""
        with tempfile.TemporaryDirectory() as tmp:
            rp = Path(tmp) / "reg.md"
            tp = Path(tmp) / "tr.txt"
            rp.write_text(reg_bad, encoding="utf-8")
            tp.write_text(self.TRANSCRIPT, encoding="utf-8")
            proc = run_tool("verify_transcript_quotes.py", ["--registry", str(rp), "--transcript", str(tp), "--json"])
            self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
            data = json.loads(proc.stdout)
            self.assertFalse(data["ok"])
            self.assertEqual(data["row_count"], 1)

    def test_empty_table_fails(self) -> None:
        reg = """## Action Registry
owner | deliverable | due_date | verbatim_line | speaker
--- | --- | --- | --- | ---
"""
        with tempfile.TemporaryDirectory() as tmp:
            rp = Path(tmp) / "reg.md"
            tp = Path(tmp) / "tr.txt"
            rp.write_text(reg, encoding="utf-8")
            tp.write_text(self.TRANSCRIPT, encoding="utf-8")
            proc = run_tool("verify_transcript_quotes.py", ["--registry", str(rp), "--transcript", str(tp), "--json"])
            self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
            data = json.loads(proc.stdout)
            self.assertFalse(data["ok"])
            self.assertEqual(data["row_count"], 0)
            self.assertTrue(any("No data rows" in e for e in data["errors"]))


class TestMermaidLint(unittest.TestCase):
    def test_valid_diagrams(self) -> None:
        md = """# Arch
```mermaid
flowchart LR
  A["API Gateway"] -->|request| B["Auth Service"]
  B -->|token| C["Worker"]
```
```mermaid
sequenceDiagram
  participant Client
  participant Server
  Client->>Server: GET /health
  Server-->>Client: 200 OK
```
```mermaid
stateDiagram-v2
  [*] --> Draft: create
  Draft --> Ready: approve
```
"""
        proc = run_tool("mermaid_lint.py", ["-", "--json"], md)
        self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
        data = json.loads(proc.stdout)
        self.assertEqual(data["diagram_count"], 3)
        self.assertTrue(data["ok"])

    def test_invalid_diagram_catches_constraints(self) -> None:
        bad_md = """```mermaid
flowchart TD
  end[Start node] --> graph[Second node]
  n1 --> n2
  n3 --> n4
  n5 --> n6
  n7 --> n8
  n9 --> n10
  n11 --> n12
  n13 --> n14
```
"""
        proc = run_tool("mermaid_lint.py", ["-", "--json"], bad_md)
        self.assertEqual(proc.returncode, 1)
        errs = "\n".join(json.loads(proc.stdout)["errors"])
        self.assertIn("reserved node id 'end'", errs)
        self.assertIn("reserved node id 'graph'", errs)
        self.assertIn("unquoted label", errs)
        self.assertIn("missing edge label", errs)
        self.assertIn("exceeds maximum 12", errs)

    def test_disallowed_header(self) -> None:
        md = "```mermaid\npie title Pets\n  \"Dogs\" : 10\n```\n"
        proc = run_tool("mermaid_lint.py", ["-", "--json"], md)
        self.assertEqual(proc.returncode, 1)
        self.assertIn("disallowed header", proc.stdout)


class TestSchemaCheck(unittest.TestCase):
    def test_valid_markdown_contract(self) -> None:
        md = """# Contract
## Schema
```json
{
  "$schema": "https://json-schema.org/draft/2020-12/schema",
  "type": "object",
  "required": ["id", "status", "count"],
  "additionalProperties": false,
  "properties": {
    "id": {"type": "string", "minLength": 2, "maxLength": 10},
    "status": {"type": "string", "enum": ["open", "closed"]},
    "count": {"type": "integer", "minimum": 1, "maximum": 5},
    "tags": {"type": "array", "minItems": 1, "maxItems": 3, "items": {"type": "string"}}
  }
}
```
## Valid example
```json
{"id": "ab1", "status": "open", "count": 3, "tags": ["fast"]}
```
## Invalid example (missing required + bad enum)
```json
{"id": "x", "status": "pending", "count": 9}
```
"""
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "contract.md"
            p.write_text(md, encoding="utf-8")
            proc = run_tool("schema_check.py", [str(p), "--json"])
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            self.assertTrue(json.loads(proc.stdout)["ok"])

    def test_invalid_passes_and_banned_model_id(self) -> None:
        bundle = {
            "schema": {
                "type": "object",
                "required": ["name"],
                "properties": {"name": {"type": "string"}, "note": {"type": "string"}},
            },
            "valid_examples": [{"name": "ok", "note": "uses claude-3-5-sonnet"}],
            "invalid_examples": [{"name": "actually valid"}],
        }
        with tempfile.TemporaryDirectory() as tmp:
            p = Path(tmp) / "bundle.json"
            p.write_text(json.dumps(bundle), encoding="utf-8")
            proc = run_tool("schema_check.py", [str(p), "--json"])
            self.assertEqual(proc.returncode, 1)
            data = json.loads(proc.stdout)
            self.assertTrue(any("unexpectedly passed" in e for e in data["errors"]))
            self.assertTrue(data["banned_hits"])


class TestScopeRatio(unittest.TestCase):
    def test_scope_ratio_pass_and_fail(self) -> None:
        numstat = "10\t2\tsrc/app.py\n4\t1\tdocs/extra.md\n"
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / "map.json"
            mp.write_text(json.dumps({"src/*.py": "AC-1"}), encoding="utf-8")
            proc = run_tool("scope_ratio.py", ["--map", str(mp), "--numstat", "-", "--json"], numstat)
            self.assertEqual(proc.returncode, 1)
            data = json.loads(proc.stdout)
            self.assertEqual(data["mapped_lines"], 12)
            self.assertEqual(data["unmapped_lines"], 5)
            self.assertEqual(data["total_lines"], 17)
            self.assertEqual(len(data["unmapped_files"]), 1)
            self.assertEqual(data["unmapped_files"][0]["path"], "docs/extra.md")

            proc_ok = run_tool(
                "scope_ratio.py",
                ["--map", str(mp), "--numstat", "-", "--min-ratio", "0.7", "--json"],
                numstat,
            )
            self.assertEqual(proc_ok.returncode, 0, proc_ok.stdout)

    def test_markdown_map(self) -> None:
        md_map = "| file | criterion |\n| --- | --- |\n| src/app.py | AC-1 |\n"
        numstat = "5\t0\tsrc/app.py\n"
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / "map.md"
            mp.write_text(md_map, encoding="utf-8")
            proc = run_tool("scope_ratio.py", ["--map", str(mp), "--numstat", "-", "--json"], numstat)
            self.assertEqual(proc.returncode, 0)
            self.assertEqual(json.loads(proc.stdout)["line_ratio"], 1.0)

    def test_rejects_git_range_option_injection(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / "map.json"
            mp.write_text(json.dumps({"src/*.py": "AC-1"}), encoding="utf-8")
            sentinel = Path(tmp) / "injected.txt"
            proc = run_tool(
                "scope_ratio.py",
                ["--map", str(mp), f"--git-range=--output={sentinel}"],
            )
            self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
            self.assertIn("--git-range", proc.stderr)
            self.assertFalse(sentinel.exists(), "git option injection created output file")

    def test_rejects_empty_git_range(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / "map.json"
            mp.write_text(json.dumps({"src/*.py": "AC-1"}), encoding="utf-8")
            proc = run_tool("scope_ratio.py", ["--map", str(mp), "--git-range", ""])
            self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
            self.assertIn("--git-range", proc.stderr)

    def test_rejects_rename_entry_in_numstat(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            mp = Path(tmp) / "map.json"
            mp.write_text(json.dumps({"src/*.py": "AC-1"}), encoding="utf-8")
            for numstat in (
                "10\t2\tsrc/a.py => other/b.py\n",
                "1\t1\t{src => other}/a.py\n",
            ):
                proc = run_tool("scope_ratio.py", ["--map", str(mp), "--numstat", "-"], numstat)
                self.assertEqual(proc.returncode, 2, proc.stdout + proc.stderr)
                self.assertIn("Rename entry", proc.stderr)

    def test_git_diff_uses_no_renames(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            repo = Path(tmp) / "repo"
            repo.mkdir()
            (repo / "src").mkdir()
            (repo / "other").mkdir()
            (repo / "src" / "a.py").write_text("line1\nline2\nline3\n", encoding="utf-8")
            subprocess.run(["git", "init", "-q"], cwd=repo, check=True)
            subprocess.run(["git", "config", "user.email", "test@example.com"], cwd=repo, check=True)
            subprocess.run(["git", "config", "user.name", "Test"], cwd=repo, check=True)
            subprocess.run(["git", "add", "."], cwd=repo, check=True)
            subprocess.run(["git", "commit", "-q", "-m", "init"], cwd=repo, check=True)
            subprocess.run(["git", "mv", "src/a.py", "other/b.py"], cwd=repo, check=True)
            subprocess.run(["git", "commit", "-q", "-m", "rename"], cwd=repo, check=True)

            mp = repo / "map.json"
            mp.write_text(json.dumps({"src/*.py": "AC-1"}), encoding="utf-8")
            proc = subprocess.run(
                [sys.executable, "-B", str(TOOLS_DIR / "scope_ratio.py"), "--map", str(mp), "--git-range", "HEAD~1..HEAD", "--json"],
                cwd=repo,
                capture_output=True,
                text=True,
                check=False,
            )
            self.assertEqual(proc.returncode, 1, proc.stdout + proc.stderr)
            data = json.loads(proc.stdout)
            self.assertFalse(data["ok"])
            unmapped_paths = [u["path"] for u in data["unmapped_files"]]
            self.assertIn("other/b.py", unmapped_paths)


class TestSkillLint(unittest.TestCase):
    def test_clean_skill_passes(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            skill_dir = Path(tmp) / "demo-skill"
            skill_dir.mkdir()
            (skill_dir / "SKILL.md").write_text(
                """---
name: demo-skill
description: "A concise compliant demo skill."
output_schema:
  type: object
  required: ["summary"]
  properties:
    summary: {type: string}
required_permissions:
  - read:all
---
# Demo Skill

## When to use
- Doing demo work.
- Not for unrelated tasks.

## Steps
1. Read the notes.

## Output format
- **summary:** short plain text.

## When facts are missing
- Mark unknown items clearly.

## Done when
- Summary is complete.
""",
                encoding="utf-8",
            )
            proc = run_tool("skill_lint.py", [str(skill_dir), "--json"])
            self.assertEqual(proc.returncode, 0, proc.stdout + proc.stderr)
            self.assertTrue(json.loads(proc.stdout)["ok"])

    def test_bad_skill_flags_all_issues(self) -> None:
        with tempfile.TemporaryDirectory() as tmp:
            skill_dir = Path(tmp) / "bad-folder"
            skill_dir.mkdir()
            (skill_dir / "SKILL.md").write_text(
                """---
name: WrongName
description: """ + ("x" * 250) + """
output_schema:
  type: object
  properties:
    missing_field: {type: string}
required_permissions:
  - read:all
---
# Bad Skill

## Steps
1. Run `git status` to inspect changes.

## When to use
- Always.

## Done when
- Done.
""",
                encoding="utf-8",
            )
            proc = run_tool("skill_lint.py", [str(skill_dir), "--json"])
            self.assertEqual(proc.returncode, 1)
            errs = "\n".join(json.loads(proc.stdout)["skills"][0]["errors"])
            self.assertIn("not kebab-case", errs)
            self.assertIn("does not match folder", errs)
            self.assertIn("exceeds 240 characters", errs)
            self.assertIn("Missing required section '## Output format'", errs)
            self.assertIn("Missing required section '## When facts are missing'", errs)
            self.assertIn("Section order violation", errs)
            self.assertIn("missing a 'Not for'", errs)
            self.assertIn("lacks execute/shell permission", errs)
            self.assertIn("missing_field", errs)

    def test_live_skills_dir_report_mode(self) -> None:
        skills_dir = REPO_ROOT / "skills"
        proc = run_tool("skill_lint.py", ["--skills-dir", str(skills_dir), "--report", "--json"])
        self.assertEqual(proc.returncode, 0, proc.stderr)
        data = json.loads(proc.stdout)
        self.assertTrue(data["report_mode"])
        self.assertGreater(data["skill_count"], 0)


if __name__ == "__main__":
    unittest.main()
