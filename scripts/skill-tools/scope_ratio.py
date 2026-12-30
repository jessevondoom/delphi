#!/usr/bin/env python3
"""Git-diff scope-ratio calculator against a file-to-criterion mapping table.

Usage:
  scope_ratio.py --map <map.json|map.md> [--numstat <file|->] [--git-range <rev>] [--min-ratio <0..1>] [--json]

If neither --numstat nor --git-range is given, runs `git diff --numstat`.

Exit codes:
  0  Check passed (ratio >= min-ratio; default requires all lines/files mapped)
  1  Check failed (unmapped changes / ratio below threshold)
  2  Bad input (missing file, malformed map or numstat, git failure)
"""

from __future__ import annotations

import argparse
import fnmatch
import json
import re
import subprocess
import sys
from pathlib import Path
from typing import Any

UNMAPPED_VALUES = {"", "none", "unmapped", "out-of-scope", "out_of_scope", "n/a", "-", "null"}
SEP_ROW_RE = re.compile(r"^\s*\|?(?:\s*:?-{2,}:?\s*\|)+\s*:?-{2,}:?\s*\|?\s*$")


def load_mapping(path: Path) -> list[tuple[str, str]]:
    text = path.read_text(encoding="utf-8")
    if path.suffix.lower() == ".json":
        data = json.loads(text)
        if isinstance(data, dict):
            return [(str(k).strip(), str(v).strip()) for k, v in data.items()]
        if isinstance(data, list):
            out: list[tuple[str, str]] = []
            for item in data:
                if not isinstance(item, dict) or "path" not in item:
                    raise ValueError("JSON list entries must be objects with 'path' and 'criterion'")
                out.append((str(item["path"]).strip(), str(item.get("criterion", "")).strip()))
            return out
        raise ValueError("JSON map must be an object or array")

    # Markdown table
    lines = text.splitlines()
    for i in range(len(lines) - 1):
        if "|" in lines[i] and SEP_ROW_RE.match(lines[i + 1]):
            rows: list[tuple[str, str]] = []
            j = i + 2
            while j < len(lines) and lines[j].strip().startswith("|"):
                raw = lines[j].strip().strip("|")
                cols = [c.strip().strip("`") for c in raw.split("|")]
                if len(cols) >= 2:
                    rows.append((cols[0], cols[1]))
                j += 1
            return rows
    raise ValueError("No Markdown mapping table found")


def match_criterion(filepath: str, mapping: list[tuple[str, str]]) -> str | None:
    for pattern, criterion in mapping:
        matched = False
        if pattern == filepath:
            matched = True
        elif pattern.endswith("/") and filepath.startswith(pattern):
            matched = True
        elif fnmatch.fnmatch(filepath, pattern):
            matched = True
        if matched:
            if criterion.strip().lower() in UNMAPPED_VALUES:
                return None
            return criterion.strip()
    return None


def parse_numstat(text: str) -> list[dict[str, Any]]:
    entries: list[dict[str, Any]] = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        if not line.strip():
            continue
        parts = line.split("\t")
        if len(parts) < 3:
            raise ValueError(f"Malformed numstat line {lineno}: {line!r}")
        add_s, del_s = parts[0], parts[1]
        filepath = parts[-1].strip()
        if " => " in filepath:
            raise ValueError(
                f"Rename entry on line {lineno} is not supported ({filepath!r}); re-run with `git diff --numstat --no-renames`"
            )
        is_binary = add_s == "-" or del_s == "-"
        if is_binary:
            added, deleted = 0, 0
        else:
            try:
                added, deleted = int(add_s), int(del_s)
            except ValueError as exc:
                raise ValueError(f"Invalid numeric count on line {lineno}: {line!r}") from exc
        entries.append(
            {
                "path": filepath,
                "added": added,
                "deleted": deleted,
                "total": added + deleted,
                "binary": is_binary,
            }
        )
    return entries


def compute_scope(entries: list[dict[str, Any]], mapping: list[tuple[str, str]], min_ratio: float) -> dict[str, Any]:
    mapped: list[dict[str, Any]] = []
    unmapped: list[dict[str, Any]] = []
    mapped_lines = 0
    unmapped_lines = 0

    for e in entries:
        crit = match_criterion(e["path"], mapping)
        rec = dict(e)
        if crit is not None:
            rec["criterion"] = crit
            mapped.append(rec)
            mapped_lines += e["total"]
        else:
            unmapped.append(rec)
            unmapped_lines += e["total"]

    total_files = len(entries)
    total_lines = mapped_lines + unmapped_lines
    line_ratio = (mapped_lines / total_lines) if total_lines > 0 else 1.0
    file_ratio = (len(mapped) / total_files) if total_files > 0 else 1.0

    # If min_ratio == 1.0 (default), require no unmapped files too (catches binary/0-line files).
    if min_ratio >= 1.0:
        ok = len(unmapped) == 0
    else:
        ok = line_ratio >= min_ratio

    return {
        "ok": ok,
        "min_ratio": min_ratio,
        "total_files": total_files,
        "mapped_files": len(mapped),
        "unmapped_files_count": len(unmapped),
        "total_lines": total_lines,
        "mapped_lines": mapped_lines,
        "unmapped_lines": unmapped_lines,
        "line_ratio": round(line_ratio, 6),
        "file_ratio": round(file_ratio, 6),
        "mapped": mapped,
        "unmapped_files": unmapped,
    }


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else "FAILED"
    lines = [
        f"scope_ratio: {status}",
        f"Lines: {res['mapped_lines']}/{res['total_lines']} ({res['line_ratio'] * 100:.2f}% in scope)",
        f"Files: {res['mapped_files']}/{res['total_files']} ({res['file_ratio'] * 100:.2f}% in scope)",
    ]
    if res["unmapped_files"]:
        lines.append("Unmapped files:")
        for u in res["unmapped_files"]:
            b = " [binary]" if u["binary"] else ""
            lines.append(f"  - {u['path']} (+{u['added']}/-{u['deleted']}){b}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Compute exact in-scope vs unmapped diff ratio from git diff --numstat."
    )
    parser.add_argument("--map", required=True, help="File-to-criterion mapping table (JSON or Markdown)")
    parser.add_argument("--numstat", help="Path to saved `git diff --numstat` output (or '-' for stdin)")
    parser.add_argument("--git-range", help="Git revision range passed to `git diff --numstat`")
    parser.add_argument(
        "--min-ratio",
        type=float,
        default=1.0,
        help="Minimum required in-scope line ratio in [0.0, 1.0] (default: 1.0)",
    )
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    if not (0.0 <= args.min_ratio <= 1.0):
        print("Bad input: --min-ratio must be between 0.0 and 1.0", file=sys.stderr)
        return 2

    if args.git_range is not None:
        if not args.git_range.strip():
            print("Bad input: --git-range must not be empty", file=sys.stderr)
            return 2
        if args.git_range.startswith("-"):
            print("Bad input: --git-range must not start with '-'", file=sys.stderr)
            return 2

    try:
        mapping = load_mapping(Path(args.map))
    except (OSError, json.JSONDecodeError, ValueError) as exc:
        print(f"Bad input (map): {exc}", file=sys.stderr)
        return 2

    try:
        if args.numstat == "-":
            numstat_text = sys.stdin.read()
        elif args.numstat:
            numstat_text = Path(args.numstat).read_text(encoding="utf-8")
        else:
            cmd = ["git", "diff", "--numstat", "--no-renames", "--no-ext-diff", "--no-textconv"]
            if args.git_range:
                cmd.extend(["--end-of-options", args.git_range])
            cmd.append("--")
            proc = subprocess.run(cmd, capture_output=True, text=True, check=False)
            if proc.returncode != 0:
                print(f"Bad input (git diff failed): {proc.stderr.strip()}", file=sys.stderr)
                return 2
            numstat_text = proc.stdout
        entries = parse_numstat(numstat_text)
    except (OSError, ValueError) as exc:
        print(f"Bad input (numstat): {exc}", file=sys.stderr)
        return 2

    result = compute_scope(entries, mapping, args.min_ratio)
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(format_human(result))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
