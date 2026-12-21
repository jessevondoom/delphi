#!/usr/bin/python3
"""H0.5 capture sanitizer (105 §4 item 4: a prompt is never stored).

Reads one hook input on stdin and writes the same JSON with every prompt-bearing
value redacted. Fails closed: if stdin is not JSON, or its root is not an object,
it prints nothing and exits 1, and the caller must drop the capture.

A prompt-bearing key (any depth, any case) keeps only `""` or null. Anything else
under it, including an object or an array, is replaced whole by "<redacted>".
A string under Arguments, args, toolArgs or arguments is sanitized whatever its prefix (JSON, else "<redacted>"). NaN and Infinity are refused. A string that looks like JSON (starts with { or [) is parsed and sanitized the same way, or replaced by "<redacted>" if it does not parse.
"""
import json
import sys

ARG_KEYS = {"arguments", "args", "toolargs"}
KEYS = {
    "prompt", "initialprompt", "lastuserinput", "user_prompt", "userprompt",
    "response", "last_assistant_message", "custominstructions", "custom_instructions",
    "message", "user_message", "user_markdown", "usermarkdown",
}


def _reject(c):
    raise ValueError("non-finite constant " + c)


def loads(t):
    # NaN, Infinity and -Infinity are not JSON: refuse them.
    return json.loads(t, parse_constant=_reject)


def scrub_arg_string(v):
    # An argument-carrying key holds a string whatever its prefix: sanitize it if it is JSON, else drop it whole.
    if v == "":
        return v
    try:
        d = loads(v)
    except Exception:
        return "<redacted>"
    # A decoded argument value must be an object, which is then sanitized recursively. A string, a number, an
    # array (its plain string elements could be a prompt) or anything else is replaced whole.
    if not isinstance(d, dict):
        return "<redacted>"
    return json.dumps(scrub(d))


def scrub(o):
    if isinstance(o, dict):
        out = {}
        for k, v in o.items():
            if k.lower() in KEYS:
                out[k] = v if v is None or v == "" else "<redacted>"
            elif k.lower() in ARG_KEYS and isinstance(v, str):
                out[k] = scrub_arg_string(v)
            else:
                out[k] = scrub(v)
        return out
    if isinstance(o, list):
        return [scrub(v) for v in o]
    if isinstance(o, str) and o.lstrip()[:1] in ("{", "["):
        # A string field that holds JSON (agy's toolCall.args.Arguments) can carry a nested prompt:
        # parse it and sanitize it recursively, or drop it whole if it does not parse.
        try:
            return json.dumps(scrub(loads(o)))
        except Exception:
            return "<redacted>"
    return o


def main():
    try:
        root = loads(sys.stdin.read())
    except Exception:
        return 1
    if not isinstance(root, dict):
        return 1
    sys.stdout.write(json.dumps(scrub(root), indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
