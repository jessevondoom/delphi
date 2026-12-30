#!/usr/bin/env python3
"""Mermaid syntax and constraint linter for Markdown and .mmd files.

Usage:
  mermaid_lint.py <file.md|file.mmd|-> [...] [--max-nodes N] [--allow-empty] [--raw] [--json]

Checks per fenced ```mermaid block:
  - Allowed header: flowchart [TD|TB|BT|RL|LR], sequenceDiagram, or stateDiagram-v2
  - Quoted labels whenever a node label contains spaces or punctuation
  - No reserved node IDs ('end', 'graph')
  - Node count <= max_nodes (default: 12)
  - Edge label presence

Exit codes:
  0  Check passed
  1  Check failed (diagram constraint violations)
  2  Bad input (missing file or invalid arguments)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

FENCE_OPEN_RE = re.compile(r"^\s*```mermaid\s*$", re.IGNORECASE)
FENCE_CLOSE_RE = re.compile(r"^\s*```\s*$")
HEADER_FLOWCHART_RE = re.compile(r"^flowchart(?:\s+(?:TD|TB|BT|RL|LR))?\s*$")
RESERVED_IDS = {"end", "graph"}

# Node definitions with bracketed labels in flowchart
NODE_SHAPES_RE = re.compile(
    r"(?<![A-Za-z0-9_])([A-Za-z_][A-Za-z0-9_-]*)"
    r"(\(\[.*?\]\)|\[\[.*?\]\]|\(\(.*?\)\)|\[.*?\]|\(.*?\)|\{.*?\})"
)
NEEDS_QUOTE_RE = re.compile(r"[\s:/(),;?!&.\-+*=<>@#^%$`~'\"\\]")
FLOW_EDGE_RE = re.compile(r"(?:-->|-\.->|==>|---)")
FLOW_LABELED_RE = re.compile(
    r"(?:-->\s*\|[^|]+\||-\.->\s*\|[^|]+\||==>\s*\|[^|]+\||---\s*\|[^|]+\|"
    r"|--\s+[^-\s][^|]*?\s+-->|-\.\s+[^.\s].*?\s+\.->|==\s+[^=\s].*?\s+==>)"
)
SEQ_KEYWORDS = {
    "participant",
    "actor",
    "note",
    "loop",
    "alt",
    "else",
    "opt",
    "par",
    "and",
    "critical",
    "option",
    "break",
    "rect",
    "end",
    "activate",
    "deactivate",
    "autonumber",
    "title",
    "accTitle",
    "accDescr",
}
SEQ_EDGE_RE = re.compile(r"^\s*([A-Za-z_][A-Za-z0-9_-]*)\s*(?:->>|-->>|->|-->|-x|--x|-\)|--\))\s*[+-]?([A-Za-z_][A-Za-z0-9_-]*)\s*:(.*)$")
SEQ_EDGE_NOLABEL_RE = re.compile(r"^\s*([A-Za-z_][A-Za-z0-9_-]*)\s*(?:->>|-->>|->|-->|-x|--x|-\)|--\))\s*[+-]?([A-Za-z_][A-Za-z0-9_-]*)\s*$")
STATE_EDGE_RE = re.compile(r"^\s*(\[\*\]|[A-Za-z_][A-Za-z0-9_-]*)\s*-->\s*(\[\*\]|[A-Za-z_][A-Za-z0-9_-]*)(?:\s*:(.*))?\s*$")


def extract_blocks(text: str, filename: str, raw: bool) -> list[tuple[int, str]]:
    if raw or filename.lower().endswith(".mmd"):
        return [(1, text)]
    blocks: list[tuple[int, str]] = []
    lines = text.splitlines()
    in_block = False
    start_line = 0
    buf: list[str] = []
    for idx, line in enumerate(lines, start=1):
        if not in_block and FENCE_OPEN_RE.match(line):
            in_block = True
            start_line = idx
            buf = []
        elif in_block and FENCE_CLOSE_RE.match(line):
            blocks.append((start_line, "\n".join(buf)))
            in_block = False
        elif in_block:
            buf.append(line)
    return blocks


def unwrap_shape(raw: str) -> str:
    for left, right in (("([", "])"), ("[[", "]]"), ("((", "))"), ("[", "]"), ("(", ")"), ("{", "}")):
        if raw.startswith(left) and raw.endswith(right):
            return raw[len(left) : len(raw) - len(right)]
    return raw


def lint_block(source: str, filename: str, start_line: int, max_nodes: int) -> dict[str, Any]:
    errors: list[str] = []
    nodes: set[str] = set()
    lines = source.splitlines()

    header = ""
    header_idx = -1
    for i, line in enumerate(lines):
        s = line.strip()
        if not s or s.startswith("%%"):
            continue
        header = s
        header_idx = i
        break

    if not header:
        return {
            "file": filename,
            "start_line": start_line,
            "header": None,
            "node_count": 0,
            "ok": False,
            "errors": [f"{filename}:{start_line}: empty mermaid block"],
        }

    if HEADER_FLOWCHART_RE.match(header):
        kind = "flowchart"
    elif header == "sequenceDiagram":
        kind = "sequenceDiagram"
    elif header == "stateDiagram-v2":
        kind = "stateDiagram-v2"
    else:
        return {
            "file": filename,
            "start_line": start_line,
            "header": header,
            "node_count": 0,
            "ok": False,
            "errors": [
                f"{filename}:{start_line}: disallowed header '{header}' "
                "(expected flowchart, sequenceDiagram, or stateDiagram-v2)"
            ],
        }

    for offset, raw_line in enumerate(lines[header_idx + 1 :], start=header_idx + 2):
        line = raw_line.strip()
        if not line or line.startswith("%%"):
            continue
        abs_line = start_line + offset - 1

        if kind == "flowchart":
            if re.match(r"^(subgraph|direction|classDef|class|style|linkStyle)\b", line):
                continue
            if line == "end":
                # Closing a subgraph is allowed; standalone node id check below skips this.
                continue

            # Check node shapes & label quoting
            for m in NODE_SHAPES_RE.finditer(line):
                nid = m.group(1)
                inner = unwrap_shape(m.group(2)).strip()
                if nid.lower() in RESERVED_IDS:
                    errors.append(f"{filename}:{abs_line}: reserved node id '{nid}'")
                nodes.add(nid)
                is_quoted = len(inner) >= 2 and inner[0] == '"' and inner[-1] == '"'
                if inner and not is_quoted and NEEDS_QUOTE_RE.search(inner):
                    errors.append(
                        f"{filename}:{abs_line}: unquoted label with spaces/punctuation on node '{nid}': {inner!r}"
                    )

            # Check edge labels and bare node IDs on edges
            if FLOW_EDGE_RE.search(line):
                # Strip quoted labels and pipe labels before scanning edge endpoints
                scrubbed = re.sub(r"\|[^|]*\|", "", line)
                scrubbed = re.sub(r'"[^"]*"', "", scrubbed)
                if not FLOW_LABELED_RE.search(line):
                    errors.append(f"{filename}:{abs_line}: missing edge label in '{line}'")
                # Collect bare IDs around arrows
                parts = re.split(r"(?:-->|-\.->|==>|---|--\s+[^-]+?\s+-->|-\.\s+[^.]+?\s+\.->|==\s+[^=]+?\s+==>)", scrubbed)
                for p in parts:
                    pm = re.match(r"^\s*([A-Za-z_][A-Za-z0-9_-]*)", p)
                    if pm:
                        nid = pm.group(1)
                        if nid.lower() in RESERVED_IDS:
                            errors.append(f"{filename}:{abs_line}: reserved node id '{nid}'")
                        nodes.add(nid)

        elif kind == "sequenceDiagram":
            pm = re.match(r"^(?:participant|actor)\s+([A-Za-z_][A-Za-z0-9_-]*)", line, re.IGNORECASE)
            if pm:
                pid = pm.group(1)
                if pid.lower() in RESERVED_IDS:
                    errors.append(f"{filename}:{abs_line}: reserved participant id '{pid}'")
                nodes.add(pid)
                continue
            em = SEQ_EDGE_RE.match(line)
            if em:
                src, dst, label = em.group(1), em.group(2), em.group(3).strip()
                for pid in (src, dst):
                    if pid.lower() in RESERVED_IDS:
                        errors.append(f"{filename}:{abs_line}: reserved participant id '{pid}'")
                    nodes.add(pid)
                if not label:
                    errors.append(f"{filename}:{abs_line}: missing edge label in '{line}'")
                continue
            enm = SEQ_EDGE_NOLABEL_RE.match(line)
            if enm:
                src, dst = enm.group(1), enm.group(2)
                for pid in (src, dst):
                    if pid.lower() in RESERVED_IDS:
                        errors.append(f"{filename}:{abs_line}: reserved participant id '{pid}'")
                    nodes.add(pid)
                errors.append(f"{filename}:{abs_line}: missing edge label in '{line}'")
                continue
            first = line.split()[0].lower()
            if first in SEQ_KEYWORDS:
                continue

        elif kind == "stateDiagram-v2":
            sm = STATE_EDGE_RE.match(line)
            if sm:
                src, dst, label = sm.group(1), sm.group(2), (sm.group(3) or "").strip()
                for sid in (src, dst):
                    if sid == "[*]":
                        continue
                    if sid.lower() in RESERVED_IDS:
                        errors.append(f"{filename}:{abs_line}: reserved state id '{sid}'")
                    nodes.add(sid)
                if not label:
                    errors.append(f"{filename}:{abs_line}: missing transition label in '{line}'")
                continue
            st_decl = re.match(r"^state\s+(?:\"[^\"]*\"\s+as\s+)?([A-Za-z_][A-Za-z0-9_-]*)", line)
            if st_decl:
                sid = st_decl.group(1)
                if sid.lower() in RESERVED_IDS:
                    errors.append(f"{filename}:{abs_line}: reserved state id '{sid}'")
                nodes.add(sid)

    if len(nodes) > max_nodes:
        errors.append(
            f"{filename}:{start_line}: node count {len(nodes)} exceeds maximum {max_nodes}"
        )

    return {
        "file": filename,
        "start_line": start_line,
        "header": kind,
        "node_count": len(nodes),
        "nodes": sorted(nodes),
        "ok": len(errors) == 0,
        "errors": errors,
    }


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else "FAILED"
    lines = [
        f"mermaid_lint: {status}",
        f"Diagrams checked: {res['diagram_count']}",
    ]
    for d in res["diagrams"]:
        mark = "OK" if d["ok"] else "FAIL"
        lines.append(f"  [{mark}] {d['file']}:{d['start_line']} ({d['header']}, nodes={d['node_count']})")
    if res["errors"]:
        lines.append("Errors:")
        for e in res["errors"]:
            lines.append(f"  - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description="Lint Mermaid diagrams in Markdown or .mmd files.")
    parser.add_argument("inputs", nargs="+", help="Path(s) to Markdown or .mmd files (or '-' for stdin)")
    parser.add_argument("--max-nodes", type=int, default=12, help="Maximum allowed nodes per diagram (default: 12)")
    parser.add_argument("--raw", action="store_true", help="Treat input as raw Mermaid (no ```mermaid fences)")
    parser.add_argument("--allow-empty", action="store_true", help="Do not fail if no mermaid blocks are found")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    if args.max_nodes <= 0:
        print("Bad input: --max-nodes must be a positive integer", file=sys.stderr)
        return 2

    diagrams: list[dict[str, Any]] = []
    errors: list[str] = []

    for inp in args.inputs:
        try:
            text = sys.stdin.read() if inp == "-" else Path(inp).read_text(encoding="utf-8")
        except OSError as exc:
            print(f"Bad input: {exc}", file=sys.stderr)
            return 2

        blocks = extract_blocks(text, inp, args.raw)
        for start_line, src in blocks:
            res = lint_block(src, inp, start_line, args.max_nodes)
            diagrams.append(res)
            errors.extend(res["errors"])

    if not diagrams and not args.allow_empty:
        errors.append("No mermaid blocks found")

    output = {
        "ok": len(errors) == 0,
        "diagram_count": len(diagrams),
        "diagrams": diagrams,
        "errors": errors,
    }
    if args.json:
        print(json.dumps(output, indent=2))
    else:
        print(format_human(output))
    return 0 if output["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
