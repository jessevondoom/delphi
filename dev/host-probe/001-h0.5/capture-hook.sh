#!/bin/bash
# H0.5 capture-only hook (spec 001 §6H.14). Records the hook's stdin (with prompt and reply text redacted) and the
# process ancestry of the hook and of every `delphi mcp` server, then exits 0.
# Prints NOTHING, so the host model sees no change. Remove it after the probe.
# Usage in a hooks file: /bin/bash <this file> <host> <event>
host="${1:-unknown}"; event="${2:-unknown}"
# Only Delphi project sessions; everything else is left alone.
case "$PWD" in */projects/work/delphi*) ;; *) cat >/dev/null; exit 0;; esac
out="$HOME/projects/work/delphi-review/2026-12-17/H0.5/$host/raw"
mkdir -p "$out" 2>/dev/null
ts=$(/usr/bin/python3 -c 'import time;print(int(time.time()*1000))' 2>/dev/null || date +%s000)
f="$out/$ts-$event-$$.txt"
chain(){ p=$1; while [ -n "$p" ] && [ "$p" -gt 1 ] 2>/dev/null; do ps -o pid=,ppid=,lstart=,comm= -p "$p"; p=$(ps -o ppid= -p "$p" | tr -d ' '); done; }
{
  echo "## event=$event host=$host hook_pid=$$ time_ms=$ts"
  echo "## stdin (prompt and reply text redacted before it is written; 105 §4 item 4)"
  /usr/bin/python3 -c '
import json, sys
KEYS = {"prompt", "initialprompt", "lastuserinput", "user_prompt", "userprompt", "response", "last_assistant_message", "custominstructions", "custominstructions", "custom_instructions", "message", "user_message", "usermarkdown", "user_markdown"}
def scrub(o, parent=""):
    if isinstance(o, dict):
        return {k: ("<redacted>" if k.lower() in KEYS and isinstance(v, str) and v else scrub(v, k)) for k, v in o.items()}
    if isinstance(o, list):
        return [scrub(v, parent) for v in o]
    return o
raw = sys.stdin.read()
try:
    print(json.dumps(scrub(json.loads(raw)), indent=1))
except Exception:
    print("<stdin was not JSON; dropped so that no prompt text is stored>")
'
  echo; echo "## env (names only, plus values of *SESSION*/*AGENT*/*CONVERSATION* ids)"
  env | cut -d= -f1 | grep -E '^(DELPHI_|CLAUDE|COPILOT|AGY|GEMINI|ANTIGRAVITY)' | sort
  env | grep -i -E '^[A-Z_]*(SESSION|AGENT|CONVERSATION)[A-Z_]*_?ID=' | grep -v -i -E 'key|token|secret'
  echo "## hook ancestry (pid ppid start comm)"; chain $$
  echo "## delphi mcp servers and their ancestry"
  for m in $(pgrep -f 'delphi mcp' 2>/dev/null); do echo "# mcp $m"; chain "$m"; done
} > "$f" 2>&1
exit 0
