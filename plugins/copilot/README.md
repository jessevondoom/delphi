# delphi for Copilot CLI

This is a Copilot-native plugin beside the Claude Code plugin. It has its own manifest,
camelCase Copilot hook names, one MCP server with the same four tools, twelve workers with
explicit tool lists, a skill, and `INSTRUCTIONS.md` as the Markdown fallback. It does not
load or duplicate the Claude hooks.

## Safest one-session trial without installation

Copy the `delphi` binary into a temporary folder, make the plugin's copy with
`python3 scripts/scratch_plugin.py copilot <temporary-plugin-copy> <the copied binary>`, so that every hook and
the MCP server call that binary by its full path and never an installed one (HOST-7), give Delphi a
temporary `DELPHI_NEXT_HOME`, put the copied binary first on `PATH`, and start Copilot with
`--plugin-dir <temporary-plugin-copy>`. `plan/HOST-SURFACE.md` records `--plugin-dir` loading
MCP, hooks, a worker and skills for one Copilot CLI session; it installs nothing. Do not
also expose the Claude Code plugin or repository/user hook folders, because Copilot runs
all three hook locations.

For the strongest isolation, also give the process a temporary `HOME` and
`XDG_CONFIG_HOME`. That avoids intentionally reading or changing the normal Copilot
configuration, but whether this Copilot build keeps authentication somewhere else is
**unverified**. With a genuinely fresh temporary home, expect a fresh sign-in; reuse of an
existing sign-in under that isolation is **unverified**. This plugin has had one such session in this
tree, offline and with a scripted stand-in for the model (`probes/copilot/probe.py`); it has had none with a real model.

## Fixture-proven host facts

- `preToolUse` receives `toolName` and `toolArgs`; a deny object blocks a parent MCP call.
- `postToolUse` accepts `additionalContext`.
- Plugin MCP, workers, and skills loaded in earlier probes recorded in `plan/HOST-SURFACE.md`.
- Copilot's own `view`, `grep`, and `glob` can read a file in the system temporary folder
  without asking. A plugin cannot change the operator's launch flags.

## Not proven for this plugin (HOST-10)

The assistant's worker file names two small models, tried in order until one is available: Copilot's own help describes the
field and names both (1.0.129), and its changes for 1.0.22 say that a plugin's worker keeps its model. No run has shown it.

Copilot CLI 1.0.129 ran with this tree and a scripted stand-in for the model. For one file read the plugin loaded, and the capture hook
ran after `view`, kept the source and reached the model. `scout` and `builder` started, and `scout` had its pack and no tool outside its list.
The other hooks and matchers, the other ten workers and MCP calls are only statically shaped from old fixtures. An `ask` call held open
for minutes has not been tried on this host. Hook failure,
and the plugin's matchers other than `view` are unproven.

Reads of secret files are left to each host's permission settings. Delphi does not keep text from model providers or inspect web searches, fetches or `ask` for private text. The share check covers only Delphi's own sharing and publishing, not `git push` or anything else an agent does in its shell.

Subagent isolation for `message inbox` is unproven on Copilot. The inbox grant trusts the
host's `parentAgentId` marker, and a subagent's own `preToolUse` and `postToolUse` payloads
carry it (`probes/copilot/records/worker.md`), but the guard has not been tried there; messaging must not be described as isolating the parent inbox on
this host until that probe exists.


`sessionStart` gives a root session three fixed lines (Delphi on call, `skill find`, the library
before the web), and `sessionEnd` ends message presence. Copilot has no start event
on a resumed compaction, so that path receives no refreshed start context. Start-context
delivery remains unproven for this exact plugin, as recorded in
`plan/HOST-SURFACE.md`.

Copilot runs a `subagentStart` hook (1.0.129), and its text is in the worker's first request; the plugin does not use it. An `any` skill is inlined
in the affected worker instead, and the session puts the output of `delphi role <role> --added` into a worker's prompt. Built-in fetch capture is
also unproven because no fixture proves that its returned text reaches `postToolUse`.

In the one table of all three hosts, `probes/README.md` (HOST-9), the capture hook reads "shown", for a file read, and so do the worker files. Every other part
here reads "not proven".
