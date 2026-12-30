#!/usr/bin/env python3
"""Deterministic DAG critical-path, float ledger, and WIP-bounded wave calculator.

Usage:
  critical_path.py <tasks.json|-> [--wip N] [--allow-missing-estimates] [--json]

Exit codes:
  0  Check passed (valid DAG, critical path and waves computed)
  1  Check failed (cycle, dangling dep, duplicate ID, or missing estimate)
  2  Bad input (missing file, malformed JSON, invalid schema)
"""

from __future__ import annotations

import argparse
import json
import math
import re
import sys
from collections import deque
from pathlib import Path
from typing import Any

DURATION_RE = re.compile(r"^\s*(\d+(?:\.\d+)?)\s*(m|min|mins|minute|minutes|h|hr|hrs|hour|hours|d|day|days|w|wk|wks|week|weeks)?\s*$", re.IGNORECASE)

UNIT_TO_HOURS = {
    "": 1.0,
    "m": 1.0 / 60.0,
    "min": 1.0 / 60.0,
    "mins": 1.0 / 60.0,
    "minute": 1.0 / 60.0,
    "minutes": 1.0 / 60.0,
    "h": 1.0,
    "hr": 1.0,
    "hrs": 1.0,
    "hour": 1.0,
    "hours": 1.0,
    "d": 8.0,
    "day": 8.0,
    "days": 8.0,
    "w": 40.0,
    "wk": 40.0,
    "wks": 40.0,
    "week": 40.0,
    "weeks": 40.0,
}


def parse_estimate(value: Any) -> tuple[float | None, str | None, str | None]:
    """Return (hours, unit_used, error_reason). Returns (None, None, None) if missing."""
    if value is None:
        return None, None, None
    if isinstance(value, bool):
        return None, None, f"invalid boolean estimate: {value!r}"
    if isinstance(value, (int, float)):
        if math.isnan(value) or math.isinf(value) or value < 0:
            return None, None, f"invalid numeric estimate: {value!r}"
        return float(value), "units", None
    if isinstance(value, str):
        s = value.strip()
        if not s:
            return None, None, None
        m = DURATION_RE.match(s)
        if not m:
            return None, None, f"unparseable duration string: {value!r}"
        num = float(m.group(1))
        unit = (m.group(2) or "").lower()
        return num * UNIT_TO_HOURS[unit], (unit or "units"), None
    return None, None, f"unsupported estimate type: {type(value).__name__}"


def find_cycle(nodes: list[str], deps: dict[str, list[str]]) -> list[str]:
    """Find one directed cycle (in dependency direction) for reporting."""
    WHITE, GRAY, BLACK = 0, 1, 2
    color = {n: WHITE for n in nodes}
    stack: list[str] = []
    pos: dict[str, int] = {}

    def dfs(u: str) -> list[str] | None:
        color[u] = GRAY
        pos[u] = len(stack)
        stack.append(u)
        for v in deps.get(u, []):
            if v not in color:
                continue
            if color[v] == GRAY:
                return stack[pos[v]:] + [v]
            if color[v] == WHITE:
                res = dfs(v)
                if res:
                    return res
        stack.pop()
        pos.pop(u, None)
        color[u] = BLACK
        return None

    for n in nodes:
        if color[n] == WHITE:
            cyc = dfs(n)
            if cyc:
                return cyc
    return []


def analyze(raw_tasks: list[dict[str, Any]], wip: int | None, allow_missing: bool) -> dict[str, Any]:
    errors: list[str] = []
    warnings: list[str] = []
    missing_estimates: list[str] = []
    units_seen: set[str] = set()

    task_ids: list[str] = []
    seen_ids: set[str] = set()
    deps: dict[str, list[str]] = {}
    durations: dict[str, float] = {}
    missing_set: set[str] = set()

    for idx, item in enumerate(raw_tasks):
        if not isinstance(item, dict):
            raise ValueError(f"Task at index {idx} must be an object")
        tid = item.get("id")
        if not isinstance(tid, str) or not tid.strip():
            raise ValueError(f"Task at index {idx} must have a non-empty string 'id'")
        tid = tid.strip()
        if tid in seen_ids:
            errors.append(f"Duplicate task id: {tid}")
            continue
        seen_ids.add(tid)
        task_ids.append(tid)

        raw_deps = item.get("depends_on", [])
        if raw_deps is None:
            raw_deps = []
        if not isinstance(raw_deps, list) or not all(isinstance(d, str) for d in raw_deps):
            raise ValueError(f"Task '{tid}' has invalid 'depends_on'; expected list of strings")
        # Deduplicate while preserving order
        dedup_deps: list[str] = []
        for d in raw_deps:
            ds = d.strip()
            if ds and ds not in dedup_deps:
                dedup_deps.append(ds)
        deps[tid] = dedup_deps

        est, unit, err = parse_estimate(item.get("estimate"))
        if err is not None:
            errors.append(f"Task '{tid}': {err}")
            durations[tid] = 0.0
            missing_estimates.append(tid)
            missing_set.add(tid)
        elif est is None:
            missing_estimates.append(tid)
            missing_set.add(tid)
            durations[tid] = 0.0
        else:
            durations[tid] = est
            if unit:
                units_seen.add(unit)

    if "units" in units_seen and len(units_seen) > 1:
        errors.append(
            "Mixed bare unitless estimates and explicit duration units; specify explicit units on all estimates"
        )

    if "units" in units_seen and len(units_seen) == 1:
        duration_unit: str | None = "units"
        normalized_units: list[str] = ["units"]
    elif units_seen:
        duration_unit = "h"
        normalized_units = ["h"]
    else:
        duration_unit = None
        normalized_units = []

    if missing_estimates:
        msg = f"Missing estimate(s) for task(s): {', '.join(missing_estimates)}"
        if allow_missing:
            warnings.append(msg + " (treated as 0.0)")
        else:
            errors.append(msg)

    # Check dangling dependencies
    for tid in task_ids:
        for d in deps[tid]:
            if d not in seen_ids:
                errors.append(f"Task '{tid}' depends on unknown task '{d}'")
            elif d == tid:
                errors.append(f"Self-dependency cycle on task '{tid}'")

    # Build adjacency (dep -> dependent) for valid edges
    valid_deps: dict[str, list[str]] = {
        tid: [d for d in deps[tid] if d in seen_ids] for tid in task_ids
    }
    succ: dict[str, list[str]] = {tid: [] for tid in task_ids}
    in_degree: dict[str, int] = {tid: 0 for tid in task_ids}
    for tid in task_ids:
        for d in valid_deps[tid]:
            succ[d].append(tid)
            in_degree[tid] += 1

    # Kahn's topological sort
    q = deque(sorted(tid for tid in task_ids if in_degree[tid] == 0))
    topo: list[str] = []
    while q:
        u = q.popleft()
        topo.append(u)
        for v in sorted(succ[u]):
            in_degree[v] -= 1
            if in_degree[v] == 0:
                q.append(v)

    if len(topo) != len(task_ids):
        cycle = find_cycle(task_ids, valid_deps)
        if cycle:
            errors.append(f"Cycle detected: {' -> '.join(cycle)}")
        else:
            errors.append("Cycle detected in task dependency graph")
        return {
            "ok": False,
            "errors": errors,
            "warnings": warnings,
            "duration_unit": duration_unit,
            "units": normalized_units,
            "input_units": sorted(units_seen),
            "missing_estimates": missing_estimates,
            "project_duration": None,
            "critical_path": [],
            "critical_tasks": [],
            "float_ledger": [],
            "execution_waves": [],
        }

    # Forward pass: ES, EF
    es: dict[str, float] = {}
    ef: dict[str, float] = {}
    for tid in topo:
        if not valid_deps[tid]:
            es[tid] = 0.0
        else:
            es[tid] = max(ef[d] for d in valid_deps[tid])
        ef[tid] = es[tid] + durations[tid]

    project_duration = max(ef.values(), default=0.0)

    # Backward pass: LF, LS
    ls: dict[str, float] = {}
    lf: dict[str, float] = {}
    for tid in reversed(topo):
        if not succ[tid]:
            lf[tid] = project_duration
        else:
            lf[tid] = min(ls[s] for s in succ[tid])
        ls[tid] = lf[tid] - durations[tid]

    # Float ledger & critical tasks
    eps = 1e-9
    floats: dict[str, float] = {}
    critical_set: set[str] = set()
    ledger: list[dict[str, Any]] = []
    for tid in topo:
        flt = round(lf[tid] - ef[tid], 6)
        if abs(flt) < eps:
            flt = 0.0
        floats[tid] = flt
        is_crit = flt == 0.0
        if is_crit:
            critical_set.add(tid)
        ledger.append(
            {
                "id": tid,
                "duration": round(durations[tid], 6),
                "es": round(es[tid], 6),
                "ef": round(ef[tid], 6),
                "ls": round(ls[tid], 6),
                "lf": round(lf[tid], 6),
                "float": flt,
                "critical": is_crit,
                "depends_on": valid_deps[tid],
                "missing_estimate": tid in missing_set,
            }
        )

    critical_tasks = [t for t in topo if t in critical_set]

    # Extract one ordered critical path chain from start (ES=0) to finish (EF=project_duration)
    critical_path: list[str] = []
    starts = [t for t in critical_tasks if not valid_deps[t] and abs(es[t]) < eps]
    if starts:
        cur = starts[0]
        critical_path.append(cur)
        while True:
            nxt = [
                s
                for s in succ[cur]
                if s in critical_set and abs(ef[cur] - es[s]) < eps
            ]
            if not nxt:
                break
            cur = nxt[0]
            critical_path.append(cur)

    # WIP-bounded concurrent waves (level-by-level topological scheduling)
    remaining = set(task_ids)
    done: set[str] = set()
    waves: list[list[str]] = []
    while remaining:
        ready = [t for t in task_ids if t in remaining and all(d in done for d in valid_deps[t])]
        ready.sort(key=lambda t: (floats[t], -durations[t], t))
        batch = ready[:wip] if wip and wip > 0 else ready
        waves.append(batch)
        for t in batch:
            remaining.remove(t)
            done.add(t)

    ok = len(errors) == 0
    return {
        "ok": ok,
        "errors": errors,
        "warnings": warnings,
        "duration_unit": duration_unit,
        "units": normalized_units,
        "input_units": sorted(units_seen),
        "missing_estimates": missing_estimates,
        "wip_limit": wip,
        "project_duration": round(project_duration, 6),
        "critical_path": critical_path,
        "critical_tasks": critical_tasks,
        "float_ledger": ledger,
        "execution_waves": waves,
    }


def format_human(res: dict[str, Any]) -> str:
    lines: list[str] = []
    status = "OK" if res["ok"] else "FAILED"
    lines.append(f"critical_path: {status}")
    unit_label = res.get("duration_unit") or (", ".join(res["units"]) if res.get("units") else "")
    if res.get("project_duration") is not None:
        unit_note = f" ({unit_label})" if unit_label else ""
        lines.append(f"Project Duration: {res['project_duration']}{unit_note}")
    if res["critical_path"]:
        lines.append(f"Critical Path: {' -> '.join(res['critical_path'])}")
    if res["execution_waves"]:
        lines.append("Concurrent Waves:")
        for idx, wave in enumerate(res["execution_waves"], start=1):
            lines.append(f"  Wave {idx}: {', '.join(wave)}")
    if res["float_ledger"]:
        hdr_unit = f" ({unit_label})" if unit_label else ""
        lines.append("Float Ledger:")
        lines.append(f"  ID | Dur{hdr_unit} | ES | EF | LS | LF | Float | Critical")
        for row in res["float_ledger"]:
            crit = "yes" if row["critical"] else "no"
            miss = " [MISSING ESTIMATE]" if row["missing_estimate"] else ""
            lines.append(
                f"  {row['id']} | {row['duration']} | {row['es']} | {row['ef']} | "
                f"{row['ls']} | {row['lf']} | {row['float']} | {crit}{miss}"
            )
    if res["warnings"]:
        lines.append("Warnings:")
        for w in res["warnings"]:
            lines.append(f"  - {w}")
    if res["errors"]:
        lines.append("Errors:")
        for e in res["errors"]:
            lines.append(f"  - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Compute DAG critical path, float ledger, and WIP-bounded concurrent waves."
    )
    parser.add_argument("input", help="Path to JSON file containing task list (or '-' for stdin)")
    parser.add_argument("--wip", type=int, default=None, help="Maximum concurrent tasks per wave")
    parser.add_argument(
        "--allow-missing-estimates",
        action="store_true",
        help="Treat missing estimates as 0.0 and warn instead of failing",
    )
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    if args.wip is not None and args.wip <= 0:
        print("Error: --wip must be a positive integer", file=sys.stderr)
        return 2

    try:
        if args.input == "-":
            text = sys.stdin.read()
        else:
            text = Path(args.input).read_text(encoding="utf-8")
        data = json.loads(text)
    except (OSError, json.JSONDecodeError) as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    if isinstance(data, dict) and "tasks" in data:
        tasks = data["tasks"]
    elif isinstance(data, list):
        tasks = data
    else:
        print("Bad input: expected JSON list of tasks or object with 'tasks' array", file=sys.stderr)
        return 2

    if not isinstance(tasks, list):
        print("Bad input: 'tasks' must be a JSON array", file=sys.stderr)
        return 2

    try:
        result = analyze(tasks, args.wip, args.allow_missing_estimates)
    except ValueError as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(format_human(result))

    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
