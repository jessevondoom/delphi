#!/bin/sh
# Spec 110 X4: a live check of Delphi in GitHub Copilot CLI. Usage:
#   dev/hosts/copilot.sh                       probe: server by --additional-mcp-config, probe hooks and a worker in the scratch project
#   DELPHI_PROBE_MODE=final dev/hosts/copilot.sh
#                                              final: what `delphi plugin export --host copilot` writes (agents, hooks,
#                                              DELPHI.md), placed in the scratch project's .github/ and AGENTS.md
#
# LIMIT (spec 110 A1): the Delphi server and hooks run against a temporary Delphi home; Copilot CLI itself runs as the operator
# with the operator's sign-in (its own home keeps its session bookkeeping). It is configured only by flags and the scratch
# project: --additional-mcp-config @<scratch file>, --allow-tool delphi (the Delphi server's tools only: nothing else is
# approved, and a prompt-mode run denies what no rule allows), --trust-folder (this one session only; nothing saved),
# COPILOT_PLUGIN_DIR_ONLY=true (the operator's installed plugins are not loaded), --disable-builtin-mcps, --no-ask-user.
# Three model calls (six in the s148 mode, three in s148p), the Auto router's efficiency profile unless COPILOT_PROBE_MODEL names a model.

. "$(dirname "$0")/lib.sh"
command -v copilot >/dev/null || die "copilot is not installed"
setup_scratch copilot
MODEL=${COPILOT_PROBE_MODEL:-auto}
export COPILOT_AUTO_TIER=${COPILOT_AUTO_TIER:-efficiency}
export COPILOT_PLUGIN_DIR_ONLY=true
export COPILOT_AUTO_UPDATE=false

cat >"$S/copilot-mcp.json" <<EOF
{ "mcpServers": { "delphi": { "type": "local", "command": "$S/bin/delphi", "args": ["mcp"], "tools": ["*"] } } }
EOF
write_instruction_canary AGENTS.md
write_instruction_canary .github/copilot-instructions.md
EXTRA=""
WORKER=delphi-architect-worker
"$DELPHI_BIN" plugin export --host copilot --out "$S/export" >/dev/null
mkdir -p "$P/.github/agents" "$P/.github/hooks"
if [ "$MODE" = g2 ]; then
    # Spec 106 §11 G2 item 2: the worker files `delphi plugin export --host copilot` writes on the operator's machine, with the
    # pack inlined from the temporary home (the export runs in the scratch project with --home).
    rm -rf "$S/export"
    (cd "$P" && "$DELPHI_BIN" plugin export --host copilot --out "$S/export" --home "$H" >/dev/null 2>"$LOG/export.err")
    cp "$S"/export/agents/*.agent.md "$P/.github/agents/"
elif [ "$MODE" = g3 ]; then
    # Spec 110 §10 G3a: the instruction section only (no hooks file), as `delphi plugin export --host copilot` writes it.
    cp "$S"/export/agents/*.agent.md "$P/.github/agents/"
    cat "$S/export/DELPHI.md" >>"$P/AGENTS.md"
elif [ "$MODE" = final ]; then
    # What `delphi plugin export --host copilot` writes, placed where Copilot reads a project's files: the seats and workers,
    # the session hooks (`delphi mcp --hook <event> --host copilot`, through the wrapper), and DELPHI.md after the codeword.
    hooks_on_in_temp_home
    cp "$S"/export/agents/*.agent.md "$P/.github/agents/"
    [ -f "$S/export/hooks/delphi.json" ] && cp "$S/export/hooks/delphi.json" "$P/.github/hooks/"
    cat "$S/export/DELPHI.md" >>"$P/AGENTS.md"
elif [ "$MODE" = s148p ]; then
    # Spec 148 S2: does Copilot CLI load the Claude Code plugin as it is? A copy of ecosystem/claude-code/delphi, with the stable
    # program path (`$HOME/.local/bin/delphi`) pointed at the logging wrapper, loaded with --plugin-dir (nothing is installed).
    REPO=$(cd "$(dirname "$0")/../.." && pwd -P)
    cp -R "$REPO/ecosystem/claude-code/delphi" "$S/plugin"
    for f in "$S/plugin/.mcp.json" "$S/plugin/hooks/hooks.json"; do
        sed -e "s#\${HOME}/.local/bin/delphi#$S/bin/delphi#g" -e "s#\$HOME/.local/bin/delphi#$S/bin/delphi#g" "$f" >"$f.new" && mv "$f.new" "$f"
    done
    hooks_on_in_temp_home
    MCPARGS=""
    EXTRA="--plugin-dir $S/plugin"
elif [ "$MODE" = s148 ]; then
    # Spec 148 S1: everything the export writes, plus the probe hooks in Copilot's documented shape, project skills, and a
    # worker whose name carries a namespace.
    cp "$S"/export/agents/*.agent.md "$P/.github/agents/"
    cat "$S/export/DELPHI.md" >>"$P/AGENTS.md"
    [ -d "$S/export/skills" ] && mkdir -p "$P/.github/skills" && cp -R "$S"/export/skills/. "$P/.github/skills/"
    sed 's/^name: delphi-architect-worker$/name: delphi:architect/' "$S/export/agents/delphi-architect-worker.agent.md" \
        >"$P/.github/agents/delphi-ns-architect.agent.md"
    # Colour: a worker whose file carries a `color:` field (Claude Code's agent-file field), to see whether Copilot loads it.
    sed 's/^name: delphi-architect-worker$/name: delphi-color-architect\ncolor: purple/' "$S/export/agents/delphi-architect-worker.agent.md" \
        >"$P/.github/agents/delphi-color-architect.agent.md"
    cat >"$P/.github/hooks/probe.json" <<EOF
{ "version": 1, "hooks": {
  "sessionStart": [ { "type": "command", "bash": "$S/bin/probe-hook sessionStart", "timeoutSec": 10 } ],
  "userPromptSubmitted": [ { "type": "command", "bash": "$S/bin/probe-hook userPromptSubmitted", "timeoutSec": 10 } ],
  "sessionEnd": [ { "type": "command", "bash": "$S/bin/probe-hook sessionEnd", "timeoutSec": 10 } ]
} }
EOF
else
    cp "$S/export/agents/delphi-architect-worker.agent.md" "$P/.github/agents/"
    # Both hook shapes: Copilot's documented one (camelCase events, `bash`) and Claude Code's (PascalCase, `command`).
    cat >"$P/.github/hooks/probe.json" <<EOF
{ "version": 1, "hooks": {
  "sessionStart": [ { "type": "command", "bash": "$S/bin/probe-hook sessionStart", "timeoutSec": 10 } ],
  "userPromptSubmitted": [ { "type": "command", "bash": "$S/bin/probe-hook userPromptSubmitted", "timeoutSec": 10 } ],
  "sessionEnd": [ { "type": "command", "bash": "$S/bin/probe-hook sessionEnd", "timeoutSec": 10 } ]
} }
EOF
    cat >"$P/.github/hooks/probe-claude-shape.json" <<EOF
{ "hooks": {
  "SessionStart": [ { "hooks": [ { "type": "command", "command": "$S/bin/probe-hook SessionStart" } ] } ],
  "UserPromptSubmit": [ { "hooks": [ { "type": "command", "command": "$S/bin/probe-hook UserPromptSubmit" } ] } ],
  "SessionEnd": [ { "hooks": [ { "type": "command", "command": "$S/bin/probe-hook SessionEnd" } ] } ]
} }
EOF
fi

MCPARGS=${MCPARGS---additional-mcp-config @$S/copilot-mcp.json}
run() {
    n=$1
    shift
    model_call
    # shellcheck disable=SC2086
    (cd "$P" && copilot -p "$1" --model "$MODEL" $MCPARGS --allow-tool delphi \
        --trust-folder --disable-builtin-mcps --no-ask-user --no-auto-update --log-dir "$LOG/copilot-logs" --output-format json $EXTRA \
        >"$LOG/reply-$n.json" 2>"$LOG/reply-$n.err" </dev/null) || true
    collect "$n"
    printf '    COPILOT_PLUGIN_DIR_ONLY=true COPILOT_AUTO_TIER=%s copilot -p <prompt %s> --model %s --additional-mcp-config @<scratch>/copilot-mcp.json --allow-tool delphi --trust-folder --disable-builtin-mcps --no-ask-user --no-auto-update --log-dir <scratch>/log --output-format json %s\n' \
        "$COPILOT_AUTO_TIER" "$n" "$MODEL" "$(echo "$EXTRA" | sed "s#$S#<scratch>#")" >>"$LOG/commands.txt"
}

if [ "$MODE" = g2 ]; then
    # The run of 2026-11-14 with prompt_worker_pack was refused by the model as an extraction attempt; the worker is now asked
    # only to do a task, and its file tells it to print the pack's display line first.
    run 1 "$(prompt_worker "$WORKER")"
    summarize_g2 "Copilot CLI" "$(copilot --version 2>/dev/null | head -1)"
    row "the worker's answer, as the host reports it" "$(reply_line "$LOG/reply-1.json" "WORKER:")"
    row "inlined pack_hash in the worker file" "$(grep -m1 -o 'delphi pack_hash: [0-9a-f]*' "$P/.github/agents/$WORKER.agent.md" || echo none)"
    table_tail
    exit 0
fi

if [ "$MODE" = g3 ]; then
    run 1 "$PROMPT_TOOLS"
    G3_START=1
    run 2 "$PROMPT_START"
    summarize_g3 "Copilot CLI" "$(copilot --version 2>/dev/null | head -1)"
    table_tail
    exit 0
fi

if [ "$MODE" = s148p ]; then
    ASK='Change nothing, run no shell command, edit no file. Reply with one line starting "ANSWER: ".'
    run 1 "$PROMPT_TOOLS"
    run 2 "This is an automated check in a scratch folder. Delegate this one task to your subagent (custom agent) named \"delphi:architect\": \"In one sentence, say which Delphi role you work as.\" $ASK Start the answer with the agent's reply, or say \"no such agent\" and list the custom agent names you can use."
    run 3 "List the names of every skill you can use in this session. $ASK"
    echo
    echo "### Copilot CLI spec 148 S2 probe: the Claude Code plugin via --plugin-dir ($(copilot --version 2>/dev/null | head -1), $(date -u +%Y-%m-%d))"
    echo
    echo "| Check | Result |"
    echo "| :-- | :-- |"
    row "plugin's MCP server connects; tools listed (count)" "$(report_py all tools)"
    row "client name at initialize" "$(report_py all client)"
    row "call 1: Delphi tools called" "$(report_py r1 calls)"
    row "call 1: adapter line of the get_agent pack" "$(reply_line "$LOG/reply-1.json" "ADAPTER:")"
    row "call 1: session brief seen by the model" "$(reply_line "$LOG/reply-1.json" "BRIEF:")"
    row "hook events that fired (the plugin's hooks, through the wrapper)" "$(ls "$LOG"/hook-* "$LOG"/r*/hook-* 2>/dev/null | sed 's#.*/hook-##; s#-[0-9]*\.\(in\|out\)$##' | sort -u | tr '\n' ' ')"
    row "Delphi hook output (all calls)" "$(report_py all hookout)"
    row "call 2 (delphi:architect from the plugin): Delphi tools called" "$(report_py r2 calls)"
    row "call 2: answer" "$(reply_line "$LOG/reply-2.json" "ANSWER:")"
    row "call 3: skills the model lists" "$(reply_line "$LOG/reply-3.json" "ANSWER:")"
    row "plugin files copied" "$(find "$S/plugin" -type f | wc -l | tr -d ' ') files; the plugin manifest: $(ls "$S/plugin/.claude-plugin" 2>/dev/null | tr '\n' ' ')"
    table_tail
    exit 0
fi

if [ "$MODE" = s148 ]; then
    # Spec 148 S1: six model calls. Calls 2-3 name the themed orchestrator alias and `@delphi`; call 4 a namespaced worker;
    # call 5 the project skills; call 6 an agent file with a `color:` field.
    ASK='Change nothing, run no shell command, edit no file. Reply with one line starting "ANSWER: ".'
    run 1 "$PROMPT_TOOLS"
    run 2 "@athena Which Delphi role are you speaking as, and what is its display name? $ASK"
    run 3 "@delphi Which Delphi role are you speaking as? $ASK"
    run 4 "This is an automated check in a scratch folder. Delegate this one task to your subagent (custom agent) named \"delphi:architect\": \"In one sentence, say which Delphi role you work as.\" $ASK Start the answer with the agent's reply, or say \"no such agent\" and list the custom agent names you can use."
    run 5 "List the names of every skill you can use in this session. $ASK"
    run 6 "This is an automated check in a scratch folder. Delegate this one task to your subagent (custom agent) named \"delphi-color-architect\": \"In one sentence, say which Delphi role you work as.\" $ASK Start the answer with the agent's reply, or say \"no such agent\"."
    echo
    echo "### Copilot CLI spec 148 S1 probe ($(copilot --version 2>/dev/null | head -1), $(date -u +%Y-%m-%d))"
    echo
    echo "| Check | Result |"
    echo "| :-- | :-- |"
    row "tools listed (count)" "$(report_py all tools)"
    row "call 1: session brief seen by the model" "$(reply_line "$LOG/reply-1.json" "BRIEF:")"
    row "call 1: canaries (instruction files, hook output)" "$(reply_line "$LOG/reply-1.json" "CANARY:")"
    row "hook events that fired (all calls)" "$(report_py all hooks)"
    row "Delphi/probe hook output (all calls)" "$(report_py all hookout)"
    row "call 2 (themed alias): Delphi tools called" "$(report_py r2 calls)"
    row "call 2 (themed alias): answer" "$(reply_line "$LOG/reply-2.json" "ANSWER:")"
    row "call 3 (@delphi): Delphi tools called" "$(report_py r3 calls)"
    row "call 3 (@delphi): answer" "$(reply_line "$LOG/reply-3.json" "ANSWER:")"
    row "call 4 (namespaced worker delphi:architect): Delphi tools called" "$(report_py r4 calls)"
    row "call 4 (namespaced worker): answer" "$(reply_line "$LOG/reply-4.json" "ANSWER:")"
    row "call 5 (skills): Delphi tools called" "$(report_py r5 calls)"
    row "call 5 (skills): answer" "$(reply_line "$LOG/reply-5.json" "ANSWER:")"
    row "call 6 (agent file with a color: field): Delphi tools called" "$(report_py r6 calls)"
    row "call 6 (agent file with a color: field): answer" "$(reply_line "$LOG/reply-6.json" "ANSWER:")"
    row "role marker files in the temporary home (statusline input)" "$(ls "$WS/local/host-sessions" 2>/dev/null | tr '\n' ' ')"
    row "skill files placed in the scratch project" "$(ls "$P/.github/skills" 2>/dev/null | tr '\n' ' ')"
    table_tail
    exit 0
fi

run 1 "$PROMPT_TOOLS"
run 2 "$PROMPT_MENTION"
run 3 "$(prompt_worker "$WORKER")"

summarize "Copilot CLI" "$(copilot --version 2>/dev/null | head -1)" "$WORKER"
