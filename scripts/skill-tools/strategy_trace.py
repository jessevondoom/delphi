#!/usr/bin/env python3
"""Link-trace checker for strategy-kernel and strategy-cascade Markdown documents.

Usage:
  strategy_trace.py <strategy.md|-> [--json]

Checks:
  - Parses D<n> diagnosis claims, P<n> (D<m>[, ...]) guiding policies, A<n> (P<m>[, ...]) actions
  - Flags dangling references and orphan IDs
  - Checks 1..=3 guiding policies
  - Checks Falsifier: on every D<n>
  - Checks Owner:, Measure:, Stop doing: on every A<n>
  - Checks paired Forecast (YYYY-MM-DD): and Tripwire: lines

Exit codes:
  0  Check passed
  1  Check failed (trace/completeness violations)
  2  Bad input (missing/unreadable file)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

ITEM_RE = re.compile(
    r"^\s*(?:[-*]\s+|\d+\.\s+)?(?P<id>[DPA]\d+)(?:\s*\((?P<refs>[^)]*)\))?\s*:\s*(?P<text>.*)$"
)
REF_ID_RE = re.compile(r"\b([DPA]\d+)\b")
FORECAST_RE = re.compile(r"^\s*(?:[-*]\s+)?Forecast(?:\s*\((?P<date>[^)]*)\))?\s*:\s*(?P<text>.*)$", re.IGNORECASE)
DATE_RE = re.compile(r"^\d{4}-\d{2}-\d{2}$")
TRIPWIRE_RE = re.compile(r"^\s*(?:[-*]\s+)?Tripwire\s*:\s*(?P<text>.*)$", re.IGNORECASE)
FIELD_RE = re.compile(r"^\s*(?:[-*]\s+)?(?P<key>Falsifier|Owner|Measure|Stop doing)\s*:\s*(?P<val>.*)$", re.IGNORECASE)
HEADING_RE = re.compile(r"^\s*#{1,6}\s+")


def parse_and_check(text: str) -> dict[str, Any]:
    lines = text.splitlines()
    diagnoses: dict[str, dict[str, Any]] = {}
    policies: dict[str, dict[str, Any]] = {}
    actions: dict[str, dict[str, Any]] = {}
    forecasts: list[dict[str, Any]] = []
    errors: list[str] = []

    current_kind: str | None = None
    current_id: str | None = None
    current_forecast: dict[str, Any] | None = None
    in_fence = False

    def close_forecast() -> None:
        nonlocal current_forecast
        if current_forecast is not None:
            if not current_forecast["tripwire"]:
                errors.append(
                    f"Line {current_forecast['line']}: Forecast ({current_forecast['date'] or 'missing date'}) "
                    "is missing paired 'Tripwire:' line"
                )
            forecasts.append(current_forecast)
            current_forecast = None

    for lineno, raw_line in enumerate(lines, start=1):
        stripped = raw_line.strip()
        if stripped.startswith("```"):
            in_fence = not in_fence
            continue
        if in_fence:
            continue

        if HEADING_RE.match(raw_line):
            close_forecast()
            current_kind = None
            current_id = None
            continue

        # Check Forecast
        fm = FORECAST_RE.match(raw_line)
        if fm:
            close_forecast()
            current_kind = None
            current_id = None
            date_str = (fm.group("date") or "").strip()
            if not date_str:
                errors.append(f"Line {lineno}: Forecast is missing date in '(YYYY-MM-DD)' format")
            elif not DATE_RE.match(date_str):
                errors.append(f"Line {lineno}: Forecast date '{date_str}' is not valid YYYY-MM-DD")
            current_forecast = {
                "line": lineno,
                "date": date_str,
                "text": fm.group("text").strip(),
                "tripwire": None,
            }
            continue

        # Check Tripwire
        tm = TRIPWIRE_RE.match(raw_line)
        if tm:
            val = tm.group("text").strip()
            if current_forecast is None:
                errors.append(f"Line {lineno}: Unpaired 'Tripwire:' with no preceding 'Forecast (YYYY-MM-DD):'")
            elif not val:
                errors.append(f"Line {lineno}: Empty 'Tripwire:' for Forecast on line {current_forecast['line']}")
            else:
                current_forecast["tripwire"] = val
                forecasts.append(current_forecast)
                current_forecast = None
            continue

        # Check D/P/A item
        im = ITEM_RE.match(raw_line)
        if im:
            close_forecast()
            item_id = im.group("id")
            refs = REF_ID_RE.findall(im.group("refs") or "")
            kind = item_id[0]
            record: dict[str, Any] = {
                "id": item_id,
                "line": lineno,
                "refs": refs,
                "text": im.group("text").strip(),
                "fields": {},
            }
            if kind == "D":
                if item_id in diagnoses:
                    errors.append(f"Line {lineno}: Duplicate diagnosis id '{item_id}'")
                diagnoses[item_id] = record
            elif kind == "P":
                if item_id in policies:
                    errors.append(f"Line {lineno}: Duplicate policy id '{item_id}'")
                policies[item_id] = record
            else:
                if item_id in actions:
                    errors.append(f"Line {lineno}: Duplicate action id '{item_id}'")
                actions[item_id] = record
            current_kind = kind
            current_id = item_id
            continue

        # Check sub-fields (Falsifier, Owner, Measure, Stop doing)
        fld = FIELD_RE.match(raw_line)
        if fld and current_kind and current_id:
            key = fld.group("key").lower()
            val = fld.group("val").strip()
            target = (
                diagnoses[current_id]
                if current_kind == "D"
                else policies[current_id]
                if current_kind == "P"
                else actions[current_id]
            )
            target["fields"][key] = val
            continue

        # Blank line closes an open forecast only if followed by something else later;
        # we allow a blank line between D/P/A items only by keeping current_id active until heading/next item.
        if stripped and current_forecast is not None and not raw_line.startswith((" ", "\t")):
            close_forecast()

    close_forecast()

    # Check policy count (1..=3)
    if len(policies) == 0:
        errors.append("Expected 1 to 3 guiding policies (P<n>), found 0")
    elif len(policies) > 3:
        errors.append(f"Expected 1 to 3 guiding policies (P<n>), found {len(policies)} ({', '.join(policies)})")

    if len(diagnoses) == 0:
        errors.append("No diagnosis claims (D<n>) found")

    if len(actions) == 0:
        errors.append("No actions (A<n>) found")

    # Track referenced IDs
    referenced_d: set[str] = set()
    referenced_p: set[str] = set()

    for pid, p in policies.items():
        if not p["refs"]:
            errors.append(f"Policy '{pid}' (line {p['line']}) does not reference any diagnosis claim (D<m>)")
        for ref in p["refs"]:
            if not ref.startswith("D"):
                errors.append(f"Policy '{pid}' (line {p['line']}) references non-diagnosis id '{ref}'")
            elif ref not in diagnoses:
                errors.append(f"Policy '{pid}' (line {p['line']}) has dangling reference to '{ref}'")
            else:
                referenced_d.add(ref)

    for aid, a in actions.items():
        if not a["refs"]:
            errors.append(f"Action '{aid}' (line {a['line']}) does not reference any policy (P<m>)")
        for ref in a["refs"]:
            if not ref.startswith("P"):
                errors.append(f"Action '{aid}' (line {a['line']}) references non-policy id '{ref}'")
            elif ref not in policies:
                errors.append(f"Action '{aid}' (line {a['line']}) has dangling reference to '{ref}'")
            else:
                referenced_p.add(ref)

    # Orphan checks
    orphan_d = [did for did in diagnoses if did not in referenced_d]
    for did in orphan_d:
        errors.append(f"Orphan diagnosis '{did}' (line {diagnoses[did]['line']}): no policy references it")

    orphan_p = [pid for pid in policies if pid not in referenced_p]
    for pid in orphan_p:
        errors.append(f"Orphan policy '{pid}' (line {policies[pid]['line']}): no action references it")

    # Required fields
    for did, d in diagnoses.items():
        if not d["fields"].get("falsifier"):
            errors.append(f"Diagnosis '{did}' (line {d['line']}) is missing non-empty 'Falsifier:'")

    for aid, a in actions.items():
        for req in ("owner", "measure", "stop doing"):
            if not a["fields"].get(req):
                label = "Stop doing" if req == "stop doing" else req.capitalize()
                errors.append(f"Action '{aid}' (line {a['line']}) is missing non-empty '{label}:'")

    return {
        "ok": len(errors) == 0,
        "counts": {
            "diagnoses": len(diagnoses),
            "policies": len(policies),
            "actions": len(actions),
            "forecasts": len(forecasts),
        },
        "diagnoses": list(diagnoses.keys()),
        "policies": list(policies.keys()),
        "actions": list(actions.keys()),
        "orphan_diagnoses": orphan_d,
        "orphan_policies": orphan_p,
        "forecasts": forecasts,
        "errors": errors,
    }


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else "FAILED"
    c = res["counts"]
    lines = [
        f"strategy_trace: {status}",
        f"Counts: D={c['diagnoses']}, P={c['policies']}, A={c['actions']}, Forecasts={c['forecasts']}",
    ]
    if res["errors"]:
        lines.append("Errors:")
        for e in res["errors"]:
            lines.append(f"  - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Verify strategy-kernel / strategy-cascade link trace and required fields."
    )
    parser.add_argument("input", help="Path to strategy Markdown file (or '-' for stdin)")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    try:
        if args.input == "-":
            text = sys.stdin.read()
        else:
            text = Path(args.input).read_text(encoding="utf-8")
    except OSError as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    result = parse_and_check(text)
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(format_human(result))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
