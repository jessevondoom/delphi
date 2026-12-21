#!/usr/bin/python3
"""H0.5 capture sanitizer (105 §4 item 4: a prompt is never stored).

Reads one hook input on stdin and writes the same JSON with every prompt-bearing
value redacted. Fails closed: if stdin is not JSON, or its root is not an object,
it prints nothing and exits 1, and the caller must drop the capture.

A prompt-bearing key (any depth, any case) keeps only `""` or null. Anything else
under it, including an object or an array, is replaced whole by "<redacted>".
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
