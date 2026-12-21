#!/bin/bash
# H0.5 deny probe (spec 001 §6H.15 item 12): for a SUBAGENT's call of delphi's list_roles
# only, returns a deny decision, and records ONLY the fields that prove it: the tool name,
# whether an agent id was present (replaced by a placeholder), and the decision. The input
# is never stored (105 §4 item 4). Only in Delphi project sessions. Remove after the probe.
case "$PWD" in */projects/work/delphi*) ;; *) cat >/dev/null; exit 0;; esac
out="$HOME/projects/work/delphi-review/2026-12-17/H0.5/claude-code/raw-2026-12-21"
raw=$(cat)
ts=$(/usr/bin/python3 -c 'import time;print(int(time.time()*1000))')
dec=$(printf '%s' "$raw" | OUT="$out/$ts-PreToolUse-$$.proof.json" /usr/bin/python3 -c '
import json, os, sys
try:
    d = json.load(sys.stdin)
except Exception:
    sys.exit(0)
if not isinstance(d, dict):
    sys.exit(0)
tool = d.get("tool_name", "")
tool = tool if isinstance(tool, str) else ""
sub = bool(d.get("agent_id")) and tool.endswith("__list_roles")
proof = {"hook_event_name": "PreToolUse", "tool_name": tool, "agent_id": "<agent>" if d.get("agent_id") else None,
         "decision": "deny" if sub else "allow"}
if sub:
    print(json.dumps({"hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny",
          "permissionDecisionReason": "H0.5 probe: a subagent may not call list_roles"}}), flush=True)
# Best effort, and after the deny is out: a failed write never loses the deny.
try:
    os.makedirs(os.path.dirname(os.environ["OUT"]), exist_ok=True)
    open(os.environ["OUT"], "w").write(json.dumps(proof, indent=1) + "\n")
except Exception:
    pass
')
unset raw
[ -n "$dec" ] && printf '%s\n' "$dec"
exit 0
