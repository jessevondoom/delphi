# delphi for Antigravity

This is an Antigravity-native plugin beside the Claude Code plugin. It has a root manifest,
root hooks file, MCP launcher, twelve workers with explicit built-in tool lists, a skill,
and `INSTRUCTIONS.md` as the Markdown fallback.

## One session without installing

```sh
probes/antigravity/launch.sh <path to delphi>
```

It makes a scratch project that carries this plugin at `.agents/plugins/delphi/`, and starts the CLI
there with `--no-server` and settings for that session only. The plugin loads from that folder with no
change to your settings; your own sign-in is used. Its hooks and its MCP launcher call the program you gave by its full path (HOST-7). Put the files in that folder and no higher: straight in
`.agents/`, everything loads except the MCP server, and nothing says so.
`--no-server` avoids a shared server that may have read other hooks. The IDE and app are untested; this is
for the CLI only.

## Shown on agy 1.6.4 (HOST-10)

Records: `probes/antigravity/records/`, headless runs on 2026-12-25.

- The MCP server, both skills and all twelve workers load. A worker's built-in tool list is enforced.
- `SessionStart` context reaches the model, and so does an unread-message notice, through `PreInvocation`.
- After a file read outside the project the model is told the source marker, and after a web search how to
  capture a page.
- The inbox guard lets the host session read its inbox and denies a subagent.
- Check a change to this folder with `agy plugin validate plugins/antigravity --strict`: agy drops a worker
  or a hook it cannot read without a word.

## Gaps on this host

- Antigravity runs the tool when a hook exits non-zero, fails, times out or prints a field the event does not
  have. Only the log file says so. If `delphi` is not on `PATH`, the hooks and tools are silently absent.
- A `PostToolUse` answer replaces the tool's result: it is the only text the host takes there. `capture` and
  `skill` print the result as they received it, with their own text after it, and nothing when there is no result.
- No hook can add text before a command without blocking it.

Reads of secret files are left to each host's permission settings. Delphi does not keep text from model providers or inspect web searches, fetches or `ask` for private text. The share check covers only Delphi's own sharing and publishing, not `git push` or anything else an agent does in its shell.

`SessionStart` gives a root conversation three fixed lines (Delphi on call, `skill find`, the library
before the web). Antigravity does not fire it on `-r`, so
resumed conversations receive no refreshed start context. It does fire it for each subagent, which receives
nothing from `status --hook session-start`.

Multi-conversation message binding is not proven on Antigravity. A shared server may run
hooks for several conversations under one process id; Delphi therefore does not supersede
sibling presence rows and refuses a plain send when that process binding is ambiguous.

Antigravity has no `SubagentStart` event, so an `any` skill is inlined in the affected
worker, and the session puts the output of `delphi role <role> --added` into a worker's prompt. `PreToolUse` skill delivery is omitted. Every worker has `inheritMcp: true`; read-only workers therefore inherit
plugin and user MCP tools, including `capture` and `ask`, even when their built-in tool list
is narrow. `ask` now runs a real read, so a read-only worker here can start one; the read cap still holds. An
`ask` call held open for minutes has not been tried on this host.
