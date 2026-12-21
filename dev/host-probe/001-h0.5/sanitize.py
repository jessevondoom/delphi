#!/usr/bin/python3
"""H0.5 capture sanitizer (105 §4 item 4: a prompt is never stored).

Reads one hook input on stdin and writes the same JSON with every prompt-bearing
value redacted. Fails closed: if stdin is not JSON, or its root is not an object,
it prints nothing and exits 1, and the caller must drop the capture.

A prompt-bearing key (any depth, any case) keeps only `""` or null. Anything else
under it, including an object or an array, is replaced whole by "<redacted>".
A string that looks like JSON (starts with { or [) is parsed and sanitized the same way, or replaced by "<redacted>" if it does not parse.
"""
import json
import sys

KEYS = {
    "prompt", "initialprompt", "lastuserinput", "user_prompt", "userprompt",
    "response", "last_assistant_message", "custominstructions", "custom_instructions",
    "message", "user_message", "user_markdown", "usermarkdown",
}


def scrub(o):
    if isinstance(o, dict):
        out = {}
        for k, v in o.items():
            if k.lower() in KEYS:
                out[k] = v if v is None or v == "" else "<redacted>"
            else:
                out[k] = scrub(v)
        return out
    if isinstance(o, list):
        return [scrub(v) for v in o]
    if isinstance(o, str) and o.lstrip()[:1] in ("{", "["):
        # A string field that holds JSON (agy's toolCall.args.Arguments) can carry a nested prompt:
        # parse it and sanitize it recursively, or drop it whole if it does not parse.
        try:
            return json.dumps(scrub(json.loads(o)))
        except Exception:
            return "<redacted>"
    return o


def main():
    try:
        root = json.loads(sys.stdin.read())
    except Exception:
        return 1
    if not isinstance(root, dict):
        return 1
    sys.stdout.write(json.dumps(scrub(root), indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
