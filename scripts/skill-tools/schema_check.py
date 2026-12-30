#!/usr/bin/env python3
"""Zero-dependency JSON Schema (draft 2020-12 subset) contract & example validator.

Usage:
  schema_check.py <contract.md|bundle.json> [--json]
  schema_check.py --schema <schema.json> [--valid <file>...] [--invalid <file>...] [--scan <file>...] [--json]

Supported JSON Schema keywords:
  type, required, properties, additionalProperties, enum,
  minimum, maximum, minLength, maxLength, items, minItems, maxItems

Also scans input text for banned provider names and model IDs.

Exit codes:
  0  Check passed (all valid pass, all invalid fail, no banned provider/model IDs)
  1  Check failed
  2  Bad input (missing file, malformed JSON, no schema found)
"""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path
from typing import Any

BANNED_PATTERNS = re.compile(
    r"\b("
    r"openai|anthropic|gpt-3(?:\.\d+)?|gpt-4[a-z0-9.\-]*|gpt-5[a-z0-9.\-]*|"
    r"claude-[a-z0-9.\-]+|gemini-[a-z0-9.\-]+|llama-[a-z0-9.\-]+|mistral-[a-z0-9.\-]+|"
    r"o1-(?:preview|mini|pro)|o3-(?:mini|pro)|o4-mini|"
    r"bedrock|vertex\s?ai|cohere|deepseek"
    r")\b",
    re.IGNORECASE,
)

JSON_FENCE_RE = re.compile(r"```json\s*\n(.*?)```", re.DOTALL | re.IGNORECASE)


def matches_type(value: Any, expected: str) -> bool:
    if expected == "object":
        return isinstance(value, dict)
    if expected == "array":
        return isinstance(value, list)
    if expected == "string":
        return isinstance(value, str)
    if expected == "boolean":
        return isinstance(value, bool)
    if expected == "integer":
        return isinstance(value, int) and not isinstance(value, bool)
    if expected == "number":
        return isinstance(value, (int, float)) and not isinstance(value, bool)
    if expected == "null":
        return value is None
    return False


def validate(value: Any, schema: dict[str, Any], path: str = "$") -> list[str]:
    errors: list[str] = []
    if not isinstance(schema, dict):
        return [f"{path}: invalid schema node (expected object)"]

    if "type" in schema:
        expected = schema["type"]
        allowed = expected if isinstance(expected, list) else [expected]
        if not any(matches_type(value, t) for t in allowed):
            errors.append(f"{path}: expected type {expected!r}, got {type(value).__name__}")
            return errors

    if "enum" in schema:
        if not any(type(value) is type(opt) and value == opt for opt in schema["enum"]):
            errors.append(f"{path}: value {value!r} not in enum {schema['enum']!r}")

    if isinstance(value, str):
        if "minLength" in schema and len(value) < schema["minLength"]:
            errors.append(f"{path}: length {len(value)} < minLength {schema['minLength']}")
        if "maxLength" in schema and len(value) > schema["maxLength"]:
            errors.append(f"{path}: length {len(value)} > maxLength {schema['maxLength']}")

    if isinstance(value, (int, float)) and not isinstance(value, bool):
        if "minimum" in schema and value < schema["minimum"]:
            errors.append(f"{path}: value {value} < minimum {schema['minimum']}")
        if "maximum" in schema and value > schema["maximum"]:
            errors.append(f"{path}: value {value} > maximum {schema['maximum']}")

    if isinstance(value, list):
        if "minItems" in schema and len(value) < schema["minItems"]:
            errors.append(f"{path}: array length {len(value)} < minItems {schema['minItems']}")
        if "maxItems" in schema and len(value) > schema["maxItems"]:
            errors.append(f"{path}: array length {len(value)} > maxItems {schema['maxItems']}")
        if "items" in schema and isinstance(schema["items"], dict):
            for idx, item in enumerate(value):
                errors.extend(validate(item, schema["items"], f"{path}[{idx}]"))

    if isinstance(value, dict):
        for req in schema.get("required", []):
            if req not in value:
                errors.append(f"{path}: missing required property '{req}'")
        props = schema.get("properties", {})
        if isinstance(props, dict):
            for k, subschema in props.items():
                if k in value:
                    errors.extend(validate(value[k], subschema, f"{path}.{k}"))
        addl = schema.get("additionalProperties", True)
        if addl is False:
            for k in value:
                if k not in props:
                    errors.append(f"{path}: unexpected additional property '{k}'")
        elif isinstance(addl, dict):
            for k, v in value.items():
                if k not in props:
                    errors.extend(validate(v, addl, f"{path}.{k}"))

    return errors


def grep_banned(text: str, label: str) -> list[str]:
    hits: list[str] = []
    for lineno, line in enumerate(text.splitlines(), start=1):
        for m in BANNED_PATTERNS.finditer(line):
            hits.append(f"{label}:{lineno}: banned provider/model-ID '{m.group(0)}'")
    return hits


def parse_markdown_contract(md_text: str) -> tuple[dict[str, Any] | None, list[tuple[str, Any]], list[tuple[str, Any]], list[str]]:
    """Extract schema, valid examples, and invalid examples from fenced JSON blocks in Markdown."""
    schema: dict[str, Any] | None = None
    valids: list[tuple[str, Any]] = []
    invalids: list[tuple[str, Any]] = []
    parse_errors: list[str] = []

    for idx, m in enumerate(JSON_FENCE_RE.finditer(md_text), start=1):
        raw_json = m.group(1)
        before = md_text[: m.start()].splitlines()
        context = " ".join(before[-5:]).lower()
        try:
            obj = json.loads(raw_json)
        except json.JSONDecodeError as exc:
            parse_errors.append(f"JSON block #{idx}: malformed JSON ({exc})")
            continue

        is_schema = (
            isinstance(obj, dict)
            and ("$schema" in obj or ("type" in obj and ("properties" in obj or "required" in obj)))
            and "invalid" not in context
            and "valid example" not in context
        )
        if is_schema and schema is None:
            schema = obj
        elif "invalid" in context:
            invalids.append((f"block#{idx}", obj))
        elif "valid" in context:
            valids.append((f"block#{idx}", obj))
    return schema, valids, invalids, parse_errors


def format_human(res: dict[str, Any]) -> str:
    status = "OK" if res["ok"] else "FAILED"
    lines = [
        f"schema_check: {status}",
        f"Valid examples: {len(res['valid_results'])}, Invalid examples: {len(res['invalid_results'])}",
    ]
    if res["banned_hits"]:
        lines.append("Banned provider/model-ID hits:")
        for h in res["banned_hits"]:
            lines.append(f"  - {h}")
    if res["errors"]:
        lines.append("Errors:")
        for e in res["errors"]:
            lines.append(f"  - {e}")
    return "\n".join(lines)


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(
        description="Validate JSON Schema (draft 2020-12 subset) against valid/invalid examples and grep banned model IDs."
    )
    parser.add_argument("contract", nargs="?", help="Markdown contract or JSON bundle file")
    parser.add_argument("--schema", help="Path to standalone JSON schema file")
    parser.add_argument("--valid", nargs="*", default=[], help="Paths to valid example JSON files")
    parser.add_argument("--invalid", nargs="*", default=[], help="Paths to invalid example JSON files")
    parser.add_argument("--scan", nargs="*", default=[], help="Extra text files to grep for banned provider/model IDs")
    parser.add_argument("--json", action="store_true", help="Emit JSON output")
    args = parser.parse_args(argv)

    schema: dict[str, Any] | None = None
    valids: list[tuple[str, Any]] = []
    invalids: list[tuple[str, Any]] = []
    banned_hits: list[str] = []
    errors: list[str] = []

    try:
        if args.schema:
            schema_text = Path(args.schema).read_text(encoding="utf-8")
            schema = json.loads(schema_text)
            banned_hits.extend(grep_banned(schema_text, args.schema))
            for vp in args.valid:
                vt = Path(vp).read_text(encoding="utf-8")
                valids.append((vp, json.loads(vt)))
                banned_hits.extend(grep_banned(vt, vp))
            for ip in args.invalid:
                it = Path(ip).read_text(encoding="utf-8")
                invalids.append((ip, json.loads(it)))
                banned_hits.extend(grep_banned(it, ip))
        elif args.contract:
            ctext = Path(args.contract).read_text(encoding="utf-8")
            banned_hits.extend(grep_banned(ctext, args.contract))
            if args.contract.lower().endswith(".json"):
                bundle = json.loads(ctext)
                if not isinstance(bundle, dict) or "schema" not in bundle:
                    print("Bad input: JSON bundle must be an object with 'schema' key", file=sys.stderr)
                    return 2
                schema = bundle["schema"]
                for i, v in enumerate(bundle.get("valid_examples", []), start=1):
                    valids.append((f"valid[{i}]", v))
                for i, iv in enumerate(bundle.get("invalid_examples", []), start=1):
                    invalids.append((f"invalid[{i}]", iv))
            else:
                schema, valids, invalids, parse_errs = parse_markdown_contract(ctext)
                errors.extend(parse_errs)
        else:
            print("Bad input: provide either <contract> or --schema <file>", file=sys.stderr)
            return 2

        for sp in args.scan:
            banned_hits.extend(grep_banned(Path(sp).read_text(encoding="utf-8"), sp))
    except (OSError, json.JSONDecodeError) as exc:
        print(f"Bad input: {exc}", file=sys.stderr)
        return 2

    if schema is None or not isinstance(schema, dict):
        print("Bad input: no valid JSON schema object found", file=sys.stderr)
        return 2

    valid_results: list[dict[str, Any]] = []
    for name, ex in valids:
        verrs = validate(ex, schema)
        passed = len(verrs) == 0
        valid_results.append({"name": name, "ok": passed, "errors": verrs})
        if not passed:
            errors.append(f"Valid example '{name}' failed schema: {'; '.join(verrs)}")

    invalid_results: list[dict[str, Any]] = []
    for name, ex in invalids:
        verrs = validate(ex, schema)
        rejected = len(verrs) > 0
        invalid_results.append({"name": name, "rejected": rejected, "errors": verrs})
        if not rejected:
            errors.append(f"Invalid example '{name}' unexpectedly passed schema")

    errors.extend(banned_hits)

    result = {
        "ok": len(errors) == 0,
        "valid_results": valid_results,
        "invalid_results": invalid_results,
        "banned_hits": banned_hits,
        "errors": errors,
    }
    if args.json:
        print(json.dumps(result, indent=2))
    else:
        print(format_human(result))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    raise SystemExit(main())
