#!/bin/bash
# H0.5 deny probe (spec 001 §6H.15 item 12): records the PreToolUse input and,
# for a SUBAGENT's call of delphi's list_roles only, returns a deny decision.
# Only in Delphi project sessions. Remove after the probe.
case "$PWD" in */projects/work/delphi*) ;; *) cat >/dev/null; exit 0;; esac
out="$HOME/projects/work/delphi-review/2026-12-17/H0.5/claude-code/raw-2026-12-21"; mkdir -p "$out"
in=$(cat); ts=$(/usr/bin/python3 -c 'import time;print(int(time.time()*1000))')
dec=$(printf '%s' "$in" | /usr/bin/python3 -c '
import json,sys
d=json.load(sys.stdin)
if d.get("tool_name","").endswith("__list_roles") and d.get("agent_id"):
    print(json.dumps({"hookSpecificOutput":{"hookEventName":"PreToolUse","permissionDecision":"deny","permissionDecisionReason":"H0.5 probe: a subagent may not call list_roles"}}))
')
printf '%s\n' "$in" > "$out/$ts-PreToolUse-$$.in.json"
[ -n "$dec" ] && printf '%s\n' "$dec" > "$out/$ts-PreToolUse-$$.out.json" && printf '%s\n' "$dec"
exit 0
