#!/usr/bin/env python3
"""SKILL-16 linter for Delphi skills (skills/*/SKILL.md).

Usage:
  skill_lint.py [paths...] [--skills-dir skills] [--report] [--json]

Checks per SKILL.md:
  - YAML frontmatter present
  - name is kebab-case and matches folder name
  - description present and <= 240 characters
  - Required 5 sections in order:
      When to use, Steps, Output format, When facts are missing, Done when
  - 'When to use' contains a 'Not for' line
  - Flags required_permissions shell mismatches when a skill instructs running CLI commands
  - Flags schema-vs-body drift when output_schema.properties keys are absent from Output format/body

Exit codes:
  0  Check passed (or --report mode)
  1  Check failed (violations found)
  2  Bad input (missing path / unreadable directory)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

KEBAB_RE = re.compile(r"^[a-z0-9]+(?:-[a-z0-9]+)*$")
HEADING_RE = re.compile(r"^(#{2})\s+(.*?)\s*$", re.MULTILINE)
REQUIRED_SECTIONS = [
    "When to use",
    "Steps",
    "Output format",
    "When facts are missing",
    "Done when",
]

SHELL_CMD_RE = re.compile(
    r"(?:`(?:delphi|git|python3?|pytest|cargo|npm|npx|sh|bash|jq|rg|curl)\s+[^`]+`"
    r"|```(?:bash|sh|shell)\b)",
    re.IGNORECASE,
)
EXEC_PERM_RE = re.compile(r"^(?:exec|shell|execute|run)(?::|$)", re.IGNORECASE)


def split_frontmatter(text: str) -> tuple[str | None, str]:
    if not text.startswith("---"):
        return None, text
    lines = text.splitlines()
    if lines[0].strip() != "---":
        return None, text
    for i in range(1, len(lines)):
        if lines[i].strip() == "---":
            return "\n".join(lines[1:i]), "\n".join(lines[i + 1 :])
    return None, text


def parse_frontmatter(fm: str) -> dict[str, Any]:
    """Minimal stdlib parser for SKILL.md YAML frontmatter."""
    data: dict[str, Any] = {}
    lines = fm.splitlines()
    i = 0
    while i < len(lines):
        raw = lines[i]
        if not raw.strip() or raw.strip().startswith("#"):
            i += 1
            continue
        if raw[0].isspace() or ":" not in raw:
            i += 1
            continue
        key, rest = raw.split(":", 1)
        key = key.strip()
        val = rest.strip()
        if val:
            if (val.startswith('"') and val.endswith('"')) or (val.startswith("'") and val.endswith("'")):
                data[key] = val[1:-1]
            elif val.startswith("[") and val.endswith("]"):
                inner = val[1:-1].strip()
                data[key] = [x.strip().strip("\"'") for x in inner.split(",") if x.strip()] if inner else []
            else:
                data[key] = val
            i += 1
            continue

        # Collect indented block under key
        block: list[str] = []
        i += 1
        while i < len(lines) and (not lines[i].strip() or lines[i][0].isspace()):
            block.append(lines[i])
            i += 1

        # Determine if list or nested mapping
        non_empty = [b for b in block if b.strip()]
        if non_empty and non_empty[0].lstrip().startswith("- "):
            items: list[str] = []
            for b in non_empty:
                s = b.lstrip()
                if s.startswith("- "):
                    items.append(s[2:].strip().strip("\"'"))
            data[key] = items
        else:
            data[key] = block
    return data


def extract_output_schema_props(raw_block: Any) -> list[str]:
    """Extract top-level property names from output_schema YAML block lines."""
    if not isinstance(raw_block, list):
        return []
    props: list[str] = []
    in_props = False
    props_indent: int | None = None
    child_indent: int | None = None

    for line in raw_block:
        if not line.strip() or line.strip().startswith("#"):
            continue
        indent = len(line) - len(line.lstrip())
        stripped = line.strip()
        if not in_props:
            if stripped == "properties:":
                in_props = True
                props_indent = indent
            continue
        if props_indent is not None and indent <= props_indent:
            break
        if child_indent is None:
            child_indent = indent
        if indent == child_indent and ":" in stripped:
            prop_name = stripped.split(":", 1)[0].strip().strip("\"'")
            if prop_name:
                props.append(prop_name)
    return props


def lint_skill(skill_path: Path) -> dict[str, Any]:
    text = skill_path.read_text(encoding="utf-8")
    folder = skill_path.parent.name
    fm_text, body = split_frontmatter(text)
    errors: list[str] = []

    if fm_text is None:
        return {
            "skill": folder,
            "path": str(skill_path),
            "ok": False,
            "errors": ["Missing YAML frontmatter delimited by '---'"],
        }

    fm = parse_frontmatter(fm_text)

    # 1. name == folder & kebab-case
    name = fm.get("name")
    if not isinstance(name, str) or not name.strip():
        errors.append("Missing frontmatter field 'name'")
    else:
        if not KEBAB_RE.match(name):
            errors.append(f"name '{name}' is not kebab-case")
        if name != folder:
            errors.append(f"name '{name}' does not match folder '{folder}'")

    # 2. description <= 240 chars
    desc = fm.get("description")
    if not isinstance(desc, str) or not desc.strip():
        errors.append("Missing frontmatter field 'description'")
    elif len(desc) > 240:
        errors.append(f"description length {len(desc)} exceeds 240 characters")

    # 3. Required 5 sections in order
    headings = [(m.group(2).strip(), m.start(), m.end()) for m in HEADING_RE.finditer(body)]
    heading_map = {h.lower(): (idx, start, end) for idx, (h, start, end) in enumerate(headings)}
    found_indices: list[tuple[str, int]] = []
    for req in REQUIRED_SECTIONS:
        hit = heading_map.get(req.lower())
        if hit is None:
            errors.append(f"Missing required section '## {req}'")
        else:
            found_indices.append((req, hit[0]))

    # Order check among present required sections
    for (prev_name, prev_i), (cur_name, cur_i) in zip(found_indices, found_indices[1:]):
        if cur_i < prev_i:
            errors.append(f"Section order violation: '## {cur_name}' appears before '## {prev_name}'")

    # Helper to slice section content
    def section_text(name_lower: str) -> str:
        hit = heading_map.get(name_lower)
        if hit is None:
            return ""
        idx, _, end = hit
        next_start = headings[idx + 1][1] if idx + 1 < len(headings) else len(body)
        return body[end:next_start]

    # 4. 'When to use' contains 'Not for'
    when_text = section_text("when to use")
    if when_text and "not for" not in when_text.lower():
        errors.append("Section '## When to use' is missing a 'Not for' exclusion line")

    # 5. required_permissions shell mismatch
    perms = fm.get("required_permissions", [])
    if isinstance(perms, str):
        perms = [perms]
    has_exec_perm = any(EXEC_PERM_RE.match(str(p).strip()) for p in perms)
    if SHELL_CMD_RE.search(body) and not has_exec_perm:
        errors.append(
            f"Body instructs running shell/CLI commands, but required_permissions ({perms}) lacks execute/shell permission"
        )

    # 6. Schema-vs-body drift (output_schema.properties vs body/Output format)
    out_props = extract_output_schema_props(fm.get("output_schema"))
    out_section = section_text("output format").lower()
    body_lower = body.lower()
    for prop in out_props:
        variants = {prop.lower(), prop.lower().replace("_", " "), prop.lower().replace("_", "-")}
        if not any(v in out_section for v in variants) and not any(v in body_lower for v in variants):
            errors.append(f"output_schema property '{prop}' is never mentioned in body/Output format (schema-vs-body drift)")

    return {
        "skill": folder,
        "path": str(skill_path),
        "ok": len(errors) == 0,
        "errors": errors,
    }


def collect_skill_files(paths: list[str], skills_dir: str) -> list[Path]:
    if not paths:
        root = Path(skills_dir)
        if not root.is_dir():
            raise FileNotFoundError(f"Skills directory not found: {root}")
        return sorted(p for p in root.glob("*/SKILL.md") if p.is_file())

    files: list[Path] = []
    for raw in paths:
        p = Path(raw)
        if p.is_dir():
            if (p / "SKILL.md").is_file():
                files.append(p / "SKILL.md")
            else:
                files.extend(sorted(x for x in p.glob("*/SKILL.md") if x.is_file()))
        elif p.is_file():
            files.append(p)
        else:
            raise FileNotFoundError(f"Path not found: {p}")
    return files


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else ("REPORT" if res["report_mode"] else "FAILED")
    lines = [
        f"skill_lint: {status}",
        f"Skills checked: {res['skill_count']}, clean: {res['clean_count']}, with findings: {res['flagged_count']}",
    ]
    for s in res["skills"]:
        if not s["ok"]:
            lines.append(f"  [FAIL] {s['skill']} ({len(s['errors'])})")
            for e in s["errors"]:
                lines.append(f"    - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Lint Delphi SKILL.md files against SKILL-16 rules.")
    parser.add_argument("paths", nargs="*", help="Specific SKILL.md file(s) or skill director(ies)")
    parser.add_argument("--skills-dir", default="skills", help="Root skills directory (default: skills)")
    parser.add_argument("--report", action="store_true", help="Report findings without failing (exit 0)")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    try:
        files = collect_skill_files(args.paths, args.skills_dir)
    except FileNotFoundError as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    results: list[dict[str, Any]] = []
    for f in files:
        try:
            results.append(lint_skill(f))
        except OSError as exc:
            print(f"Bad input: {exc}", file=sys.stderr)
            return 2

    clean = sum(1 for r in results if r["ok"])
    flagged = len(results) - clean
    output = {
        "ok": flagged == 0,
        "report_mode": args.report,
        "skill_count": len(results),
        "clean_count": clean,
        "flagged_count": flagged,
        "skills": results,
    }
    if args.json:
        print(json.dumps(output, indent=2))
    else:
        print(format_human(output))
    if args.report:
        return 0
    return 0 if output["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
