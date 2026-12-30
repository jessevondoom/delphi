# delphi: the Claude Code plugin

A thin wrapper around the `delphi` binary (HOST-1, ARCH-6). It holds no logic: each hook and the MCP server is one call to `delphi`, and the twelve worker files carry their role's whole pack. The plugin, its marketplace and the command it calls are all named `delphi` (HOST-7). Delphi 0.7 has the same name and is taken out first (HOST-12).

## What is in it

| Path | What it is |
| :-- | :-- |
| `.claude-plugin/plugin.json` | The manifest. The marketplace file that lists this plugin is `.claude-plugin/marketplace.json` at the top of the repository; `scripts/pack.sh` puts both in a release folder and stamps the release's version here. |
| `.mcp.json` | One stdio server, `delphi mcp`. Claude Code starts it and owns its lifetime (HOST-6). |
| `hooks/hooks.json` | The hooks (HOST-3), each one line passing the host's input on stdin to one command (HOST-4). |
| `skills/delphi/SKILL.md` | The entry skill, listed as `delphi:delphi`: the start hook's fixed text, `decision list` for a session that hook did not reach, and how to start a worker. Generated with the workers; the same text on all three hosts. |
| `agents/<role>.md` | Twelve worker files: `orchestrator`, `architect`, `red-team`, `strategist`, `scout`, `validator`, `builder`, `investigator`, `writer`, `administrator`, `advocate`, `assistant` (ROLE-7). Generated; do not edit by hand. The messenger is not a role: it is the display header that opens a message relayed from another session. It has no worker file. |

### The hook events

| Event | Matcher | Commands | May decide |
| :-- | :-- | :-- | :-- |
| `SessionStart` | all | `status --hook session-start`; `status --hook session-start-more`; `message hook session-start` | gives a root session its start text (HOST-15: the fixed text, the project, the open list, the decisions in force), a second text for what the first had no room for, and refreshes message presence |
| `UserPromptSubmit` | all | `message hook prompt` | refreshes message presence and says when a message is unread (MSG-6) |
| `SessionEnd` | all | `message hook session-end` | ends message presence only |
| `SubagentStart` | all | `delphi skill --hook subagent-start --host claude-code` | adds context only (SKILL-4) |
| `PostToolUse` | `WebFetch\|Read`; `Bash\|Agent`; `Bash\|Edit\|Write\|Agent\|WebFetch\|WebSearch` | `capture --hook post-tool`; `skill --hook post-tool`; `message hook messages` | adds context only (CAP-2, SKILL-4, MSG-6) |
| `PreToolUse` | `Bash` | `message hook inbox-guard`; `skill --hook pre-tool` | Checks inbox access and supplies skill context |

### The four tools

`.mcp.json` names the server, not its tools; the server lists them. `delphi mcp` lists exactly these four. Each calls its plain command. An `ask` call stays open until the read ends, which can take minutes; cancelling it, or ending the session, stops the read:

| MCP tool | Claude Code name | Plain command |
| :-- | :-- | :-- |
| `check` | `mcp__plugin_delphi_delphi__check` | `delphi check` |
| `capture` | `mcp__plugin_delphi_delphi__capture` | `delphi capture` |
| `ask` | `mcp__plugin_delphi_delphi__ask` | `delphi ask` |
| `library_search` | `mcp__plugin_delphi_delphi__library_search` | `delphi library search` |

An MCP tool name cannot hold a space, so `library search` is `library_search` as a tool.

### The worker files

`python3 scripts/gen-claude-workers.py` writes all three hosts' worker files. Claude workers take each pack from `delphi role show <role> --core`, the core pack without what other levels add (the binary on PATH, or `$DELPHI_NEXT_BIN`); `python3 scripts/gen-claude-workers.py --check` refuses drift in any host and also checks Claude's embedded pack hash (ROLE-3). Each Claude pack has four parts (ROLE-1): the role's instructions, the charter excerpt (the same bytes for every role), the names of the skills its trigger rows load (`divergent-options` for the architect, none for the other roles) and the tool scope.

Tool scope only narrows what the host allows (ROLE-4). Carried on the operator's decision, not measured:

| Role | Scope in the worker file |
| :-- | :-- |
| `orchestrator`, `administrator` | read-only allowlist: `Read`, `Grep`, `Glob`, `check`, `library_search` |
| `architect`, `red-team`, `strategist`, `validator`, `advocate` | read-only: `Edit`, `Write`, `Bash`, `NotebookEdit`, `Agent`, `capture` and `ask` denied |
| `scout` | `Edit`, `Bash`, `NotebookEdit`, `Agent` and `ask` denied; keeps `Write` and `capture` |
| `builder`, `investigator`, `writer` | no scope line: every tool the host allows |
| `assistant` | `model: haiku`; allowlist `Read`, `Grep`, `Glob`, `WebFetch`, `library_search`; its description and instructions say it runs only when a role calls it on purpose |

The first six come from the old plugin's workers for the same roles. The other six follow the operator's decision of 2026-12-25 (`APPROVALS.md`, commit f605927).

## Load it only from a scratch directory

Never install it, and never load it into a session that uses your real configuration (HOST-7). From the repository root, with the binary built:

```sh
S=$(mktemp -d)
BIN="$PWD/target/debug"                                # the directory that holds delphi
mkdir -p "$S/config" "$S/home/library"
python3 scripts/scratch_plugin.py claude-code "$S/plugin" "$BIN/delphi"   # every hook and server entry calls this program by its full path
DELPHI_NEXT_BIN="$BIN/delphi" python3 scripts/gen-claude-workers.py --check   # the workers are what the generator writes

# 1. Static check: reads the files, starts nothing.
CLAUDE_CONFIG_DIR="$S/config" claude plugin validate "$S/plugin"

# 2. A session with the plugin and a scratch library.
PATH="$BIN:$PATH" CLAUDE_CONFIG_DIR="$S/config" DELPHI_NEXT_HOME="$S/home" \
  claude --plugin-dir "$S/plugin"
```

`--plugin-dir` loads the plugin for that one session and installs nothing; `CLAUDE_CONFIG_DIR` keeps the session's settings out of your real Claude Code configuration. A session with a fresh `CLAUDE_CONFIG_DIR` has to sign in again. `DELPHI_NEXT_HOME` gives the binary a scratch home: its settings file is `$S/home/config.toml` if you write one, and its library is `$S/home/library`. Without it the binary reads your own settings file. The hooks and the MCP server take it from the session's environment. In the repository every command is the bare name `delphi`; the copy calls the program being tried by its full path, never the installed one. The directory that holds it goes first on `PATH` all the same, for the commands the model types itself. In the session the workers appear as `delphi:<role>`.

## What the binary does today

`delphi help` prints the full command table. A command ends with a `verdict:` line and a `next:` line; `--json` gives the same as one object.

| Command | What it does | Limits |
| :-- | :-- | :-- |
| `role list`, `role show <id> [--core]`, `role <id> [--added]` | Prints a role's pack and what your organisation, your team and you add for it; `--core` prints the pack alone, `--added` the rest | A worker gets the added part at its start |
| `settings show [<skill or role>]` | Says what applies here: the project, its organisation, every setting, what other levels add, and what is not used and why; with a name, each level's file for it | |
| `skill find [--role <id>] [--task-file <file>] <words>`, `skill list [--role <id>]`, `skill show <name> [--section <heading>]`, `skill table` | Suggests at most five skills for a task by plain word match; lists, prints or checks them. Run `skill find` before starting a worker, name what fits for a worker with a shell and paste the skill's text for one without: the plugin lists only its entry skill | One trigger row ships: the architect's, at subagent start |
| `check <page-or-file> [--answer] [--repo <dir>]` | Checks citations, quotes, numbers and page rules | Calls no model |
| `library search <words>` | Plain text search over the configured layers | Prints each hit's computed layer and origin |
| `cache rebuild` | Rebuilds the index and counts sources with citable text | |
| `capture <file\|url> [--address <url>]` | Stores text under its hash and writes a record in the project's section (`delphi status` prints its path) | Reads text, HTML, PDF and office documents; a URL uses the guarded fetcher |
| `status`, `quota`, `message` | Prints project state, reads host usage meters, and manages the project-local mailbox | Host behavior remains probe-dependent |
| `recall record\|check\|brief` | Records, checks and selects bounded local pointer lessons | Local only |
| `ask --family <other>`, `share ...`, `import ...` | Runs a bounded outside read, manages signed sharing, or imports old records once | See the command's verdict and limits |
| `mcp` | The stdio server for the four tools | One `ask` read at a time |
| `spec compile`, `spec show`, `lines`, `skill effect` | For work on Delphi itself and effect pilots | `skill effect` is dry unless `--run` is passed |

## Fixture-proven host facts

`plan/HOST-SURFACE.md` records that Claude plugin workers load as `<plugin>:<name>` and
that `SubagentStart` text reaches a subagent.

## Not proven for this plugin (HOST-10)

Reads of secret files are left to each host's permission settings. Delphi does not keep text from model providers or inspect web searches, fetches or `ask` for private text. The share check covers only Delphi's own sharing and publishing, not `git push` or anything else an agent does in its shell.

- The post-read hook captures files outside the project and library.
- **`ask` through MCP has run only against fake carriers.** Whether Claude Code keeps a call open for a read of several minutes, and what it sends when it gives up, is not shown.
- **A web page is not captured by the hook.** Claude Code gives the hook a summary, so the hook tells the model to save the page and hand it over. Whether the page is captured depends on the model doing it.
- **The charter excerpt in each pack is old text.** It names parts of the old Delphi, such as its console. Each worker is told that a tool that is not there does not exist.
