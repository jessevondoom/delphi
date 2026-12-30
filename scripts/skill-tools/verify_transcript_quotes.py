#!/usr/bin/env python3
"""Verify Action Registry verbatim quotes, columns, owners, and due dates against a transcript.

Usage:
  verify_transcript_quotes.py --registry <actions.md|-> --transcript <transcript.txt|-> [--json]

Checks:
  - Every data row in the Action Registry Markdown table has 5 non-empty columns
    (owner, deliverable, due_date, verbatim_line, speaker)
  - verbatim_line is a whitespace-normalized exact substring of the transcript
  - Flags group owners (e.g. "team", "the team", "everyone", "engineering", "A and B")
  - due_date is either literal "not stated" (case-insensitive) or quoted from verbatim_line

Exit codes:
  0  Check passed
  1  Check failed (missing quote, wrong column count, group owner, ungrounded due date)
  2  Bad input (missing file, no Action Registry table found)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

GROUP_OWNERS = {
    "team",
    "the team",
    "everyone",
    "everybody",
    "all",
    "all of us",
    "we",
    "us",
    "group",
    "the group",
    "engineering",
    "product",
    "design",
    "ops",
    "operations",
    "staff",
    "committee",
    "board",
    "department",
    "tbd",
    "tba",
    "unassigned",
    "someone",
    "somebody",
    "anyone",
    "anybody",
    "none",
}

SEP_ROW_RE = re.compile(r"^\s*\|?(?:\s*:?-{2,}:?\s*\|)+\s*:?-{2,}:?\s*\|?\s*$")


def norm_ws(s: str) -> str:
    return re.sub(r"\s+", " ", s).strip()


def strip_wrapping_quotes(s: str) -> str:
    s = s.strip()
    if len(s) >= 2:
        if (s[0] == '"' and s[-1] == '"') or (s[0] == "\u201c" and s[-1] == "\u201d"):
            return s[1:-1].strip()
        if s[0] == "'" and s[-1] == "'":
            return s[1:-1].strip()
        if s[0] == "`" and s[-1] == "`":
            return s[1:-1].strip()
    return s


def split_md_row(line: str) -> list[str]:
    s = line.strip()
    if s.startswith("|"):
        s = s[1:]
    if s.endswith("|") and not s.endswith(r"\|"):
        s = s[:-1]
    # Split on unescaped pipes
    cells = re.split(r"(?<!\\)\|", s)
    return [c.replace(r"\|", "|").strip() for c in cells]


def extract_action_table(md_text: str) -> tuple[list[str], list[tuple[int, list[str]]]] | None:
    lines = md_text.splitlines()
    # Prefer section containing "action registry"
    start_idx = 0
    for idx, line in enumerate(lines):
        if re.match(r"^\s*#{1,6}\s+.*action\s+registry", line, re.IGNORECASE):
            start_idx = idx + 1
            break

    def scan_from(offset: int) -> tuple[list[str], list[tuple[int, list[str]]]] | None:
        i = offset
        while i < len(lines):
            if "|" in lines[i] and i + 1 < len(lines) and SEP_ROW_RE.match(lines[i + 1]):
                header = split_md_row(lines[i])
                rows: list[tuple[int, list[str]]] = []
                j = i + 2
                while j < len(lines) and lines[j].strip() and "|" in lines[j]:
                    rows.append((j + 1, split_md_row(lines[j])))
                    j += 1
                return header, rows
            i += 1
        return None

    table = scan_from(start_idx)
    if table is None and start_idx > 0:
        table = scan_from(0)
    return table


def is_group_owner(owner: str) -> bool:
    o = norm_ws(strip_wrapping_quotes(owner)).lower()
    if o in GROUP_OWNERS:
        return True
    if o.startswith("the ") and o.endswith(" team"):
        return True
    if o.endswith(" team") or o.endswith(" group"):
        return True
    if re.search(r"\b(and|&)\b", o) or "/" in o:
        return True
    return False


def verify(registry_md: str, transcript_text: str) -> tuple[dict[str, Any] | None, str | None]:
    table = extract_action_table(registry_md)
    if table is None:
        return None, "No Markdown table found in Action Registry document"

    header, rows = table
    norm_transcript = norm_ws(transcript_text)
    errors: list[str] = []
    row_results: list[dict[str, Any]] = []

    if len(header) != 5:
        errors.append(f"Header has {len(header)} columns; expected 5 (owner, deliverable, due_date, verbatim_line, speaker)")

    if not rows:
        errors.append("No data rows found in Action Registry table")

    for lineno, cells in rows:
        row_errors: list[str] = []
        if len(cells) != 5:
            row_errors.append(f"Expected 5 columns, got {len(cells)}")
            for e in row_errors:
                errors.append(f"Row line {lineno}: {e}")
            row_results.append({"line": lineno, "ok": False, "errors": row_errors})
            continue

        owner, deliverable, due_date, verbatim_line, speaker = cells
        labels = ["owner", "deliverable", "due_date", "verbatim_line", "speaker"]
        for label, val in zip(labels, cells):
            if not norm_ws(val):
                row_errors.append(f"Empty column '{label}'")

        # Group owner check
        if norm_ws(owner) and is_group_owner(owner):
            row_errors.append(f"Group/non-individual owner flagged: '{owner}'")

        # Verbatim substring check
        clean_quote = norm_ws(strip_wrapping_quotes(verbatim_line))
        if clean_quote and clean_quote not in norm_transcript:
            row_errors.append("verbatim_line is not a whitespace-normalized exact substring of transcript")

        # Due date check
        clean_due = norm_ws(strip_wrapping_quotes(due_date))
        if clean_due and clean_due.lower() != "not stated":
            if clean_quote and clean_due.lower() not in clean_quote.lower():
                row_errors.append(
                    f"due_date '{clean_due}' is neither 'not stated' nor quoted from verbatim_line"
                )

        for e in row_errors:
            errors.append(f"Row line {lineno}: {e}")
        row_results.append(
            {
                "line": lineno,
                "ok": len(row_errors) == 0,
                "owner": owner,
                "due_date": due_date,
                "speaker": speaker,
                "errors": row_errors,
            }
        )

    return (
        {
            "ok": len(errors) == 0,
            "header": header,
            "row_count": len(rows),
            "rows": row_results,
            "errors": errors,
        },
        None,
    )


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else "FAILED"
    lines = [
        f"verify_transcript_quotes: {status}",
        f"Rows checked: {res['row_count']}",
    ]
    if res["errors"]:
        lines.append("Errors:")
        for e in res["errors"]:
            lines.append(f"  - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Verify Action Registry verbatim quotes and TRIAD fields against a transcript."
    )
    parser.add_argument("--registry", required=True, help="Path to Action Registry Markdown (or '-' for stdin)")
    parser.add_argument("--transcript", required=True, help="Path to transcript text file (or '-' for stdin)")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    if args.registry == "-" and args.transcript == "-":
        print("Bad input: cannot read both --registry and --transcript from stdin", file=sys.stderr)
        return 2

    try:
        reg_text = sys.stdin.read() if args.registry == "-" else Path(args.registry).read_text(encoding="utf-8")
        tr_text = sys.stdin.read() if args.transcript == "-" else Path(args.transcript).read_text(encoding="utf-8")
    except OSError as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    result, bad_err = verify(reg_text, tr_text)
    if bad_err is not None or result is None:
        print(f"Bad input: {bad_err}", file=sys.stderr)
        return 2

    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(format_human(result))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
