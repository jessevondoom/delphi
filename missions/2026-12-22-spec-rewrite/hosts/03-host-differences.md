---
id: rewrite-host-differences
title: "What differs by host"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, hosts]
---

# What differs by host

A **host** is the AI tool a person already works in: Claude Code, GitHub Copilot CLI, Codex CLI, Antigravity or Gemini CLI. Delphi connects to a host through its MCP server and serves the same roles, specs and memory to all of them. What changes from host to host is how Delphi is installed, what the host calls its tools, whether role files load, and whether hooks run and reach the model.

This chapter is for anyone connecting a host and for anyone building Delphi's support for one. It starts with the rules every host shares, then gives one section per host, then the live check that proves each claim. Antigravity's section is the longest, because Antigravity has its own plugin format and because Delphi also runs the same program as a model seat, so the two uses must be kept apart.

Some terms:

- An **adapter** is the table that maps Delphi's names for abilities (`read`, `shell` and so on) to one host's tool names.
- The **instruction section** is the generated text, `DELPHI.md`, that tells a host how to work with Delphi.
- A **seat file** defines a subagent for one seat of a Panel. A **worker file** defines a subagent that does a task as one role.
- A **hook** is a command the host runs at an event, such as the start of a session.
- A **live check** is a scripted run of the real host whose result is recorded.

Related chapters: the server's tools are in "Where agents run, and the MCP server"; the shared plugin and connection rules in "The plugin, the launch path and delphi connect"; packs, worker files and hook behaviour in "Role packs, worker files and session hooks"; and the same programs used as model seats in "The carrier contract and each CLI".

## The hosts at a glance

**HOST-1.** Delphi knows five host IDs. Antigravity (`agy`) and Gemini CLI (`gemini`) are two different hosts and stay separate. [110/2#2, 147/1.1#8]

**HOST-2.** A host is recognised by the client name it sends at MCP `initialize`, looked up in a table. An unknown name maps to no host. [110/2#2]

| Host | ID | Client name observed | Source |
| :-- | :-- | :-- | :-- |
| Claude Code | `claude-code` | `claude-code` | [110/8.1#5] |
| Copilot CLI | `copilot` | `copilot-cli` | [110/8.1#17, 148/4#4] |
| Codex CLI | `codex` | `codex-mcp-client` | [110/8.1#29] |
| Antigravity | `agy` | `antigravity-client` | [147/2.3#3, 147/9#4] |
| Gemini CLI | `gemini` | none observed | [110/8.1#37] |

**HOST-3.** This is what live checks have shown for each host.

| | Claude Code | Copilot CLI | Codex CLI | Antigravity | Gemini CLI |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Newest version checked | 2.1.325 | 1.0.123 | 0.169.0 | 1.5.27 | 0.64.0, could not run |
| Server connects | yes | yes | yes | yes | not testable |
| Instructions reach the model | yes | yes | yes | not recorded | not testable |
| Role files load and run | yes | yes | not shown | yes | not testable |
| Hook output reaches the model | yes | yes | not testable | yes | not testable |
| A role mention works | by hook | by instruction | by instruction | hook built; no live result recorded | not testable |

[110/8.2#3, 110/8.2#5, 110/8.2#7, 110/8.2#8, 110/8.2#9, 110/8.2#12, 110/8.2#28, 110/8.2#30, 110/8.2#31, 110/8.2#33, 110/8.2#34, 110/8.2#37, 148/4#4, 148/4#5, 148/4#8, 148/4#9, 148/4#15, 147/9#9, 147/9#10, 147/9#12]

**HOST-4.** Whether Delphi's progress lines show has not been verified on any host. It is not testable in a live check, because every waiting tool needs the daemon, which a check may not start. [110/8.1#13, 110/8.2#39, 148/4#10]

## Rules for every host

### Claims and authority

**HOST-5.** The aim is that an operator on another host runs one command and gets what a Claude Code operator gets: the server connected, an instruction section, role files in that host's own format with that host's tool names, and session hooks where the host has them. [110/1#7]

**HOST-6.** Every claim about a host is backed by a recorded live run. A feature that cannot be shown to work in one is not shipped as working: it is listed as unverified and left out of the install. [110/1#7, 110/1#8, 147/1#2]

**HOST-7.** No host gets more authority than Claude Code has. Every host gets the same wrappers and the same advice-only packs. A host integration is advice only: no hook emits an approval, an allow or an override. [110/1.1#3, 148/1.1#2, 148/1.1#4]

**HOST-8.** No host file that Delphi writes sets a permission mode, widens a subagent's tool list beyond the host's own defaults, or stores a credential. [110/7#3]

### Adapters

**HOST-9.** Each host has one adapter. It maps each of `read`, `search_code`, `search_web`, `fetch`, `edit`, `shell` and `delegate` to that host's tool name, or to none. It is taken from a live listing of the host's tools, and it is versioned and hashed. [110/2#3]

**HOST-10.** When a host lacks a capability, the pack says it is unavailable. [110/2#3]

**HOST-11.** A role pack's header names the calling host's adapter, for example `host_adapter: agy v1, hash <16-hex>`. [110/2#4, 147/2.3#7]

**HOST-12.** The adapters are:

| Capability | Claude Code v1 | Copilot v1 | Codex v1 | Antigravity v1 |
| :-- | :-- | :-- | :-- | :-- |
| `read` | `Read` | `view` | `exec_command` | `read_file` |
| `search_code` | `Grep` | `rg` | `exec_command` | none |
| `search_web` | `WebSearch` | none | none | `search_web` |
| `fetch` | `WebFetch` | `web_fetch` | none | none |
| `edit` | `Edit` | `apply_patch` | `apply_patch` | `edit_file` |
| `shell` | `Bash` | `bash` | `exec_command` | `run_command` |
| `delegate` | `Agent` | `task` | `spawn_agent` | `invoke_subagent` |

Gemini CLI has no adapter, because no live run has listed its tools. Copilot's row was observed with one model; whether its tool set differs with another model is unverified. [110/8.1#7, 110/8.1#19, 110/8.1#31, 110/8.1#37, 110/8.2#6, 110/8.2#17, 110/8.2#29, 110/8.2#39, 147/2.3#5, 147/9#7]

**HOST-13.** A host's own web search and fetch tools are derived from its adapter. For Antigravity that gives `search_web` and no fetch tool. [147/2.3#6]

### The instruction section

**HOST-14.** `DELPHI.md` is generated from one source for every host. It holds what Delphi is, the roster line, how to address a role, the four rules of the `delphi` skill, and the research reflex. A drift test compares the hosts' copies. [110/3#5]

**HOST-15.** Its first line, on every host, tells the model to call `session_brief` once at the start of a session unless a Delphi brief is already in context. The `delphi` skill says the same. The reason is that instructions reached the model on every host tested, while hooks did not. (prompt-only) [110/10#2, 110/10#3]

**HOST-16.** `session_brief` is a read-only MCP tool with no arguments. It returns exactly what the `session-start` hook prints for the session's folder: the same function, the same 1,500 characters, the same fences, and a pointer to another session, never that session's text. It needs no daemon. [110/10#3]

**HOST-17.** `session_brief` answers whether or not `[mcp] session_hooks` is on. The switch governs what runs unasked, and this is a call the host chooses to make. [110/10#3]

**HOST-18.** On a host without a prompt hook, the instruction section carries the mention routing as a sentence. Copilot's section carries it too: it tells the session to watch for role names itself, and does not claim that no hook does it, because Delphi ships a Copilot hook whose output reaches the model (HOST-47). (prompt-only; Copilot's wording is decided, not built) [110/4#3, 110/8.2#25, review:g3-c22]

### Role files

**HOST-19.** Seat and worker files are generated per host, with that host's tool names, and installed by `delphi connect` where a live check shows them loading. One Claude-format plugin does not serve every host: Gemini CLI rejects it, and Codex would be given tool names it does not have. Copilot does load it (HOST-34) but ignores the line that takes tools away, so its workers come from its own files (HOST-126). [110/4#2, 110/1.2#2, 110/1#8, 148/4.0#2, review:g3-d02]

**HOST-20.** On a host whose live check shows that role files do not load, the instruction section says how to give a role its own context: call `get_agent` for the role, with the request as `task`; put what it returns at the top of the prompt you start the agent with; then add the task. The agent prints the role's display line first. Codex is that host today. (prompt-only) [110/10#4, 110/8.3#8]

### Hooks

**HOST-21.** `delphi hook <event> --host <id>`, which ships as `delphi mcp --hook <event> --host <id>`, reads and prints each host's own hook format. A hooks file is generated and installed only for the events a live check shows firing. [110/4#3, 110/8#2]

**HOST-22.** The session-end marker carries counts only for a host whose transcript format Delphi reads. For any other host the marker has no counts. [110/4#4, 110/8.2#22]

### Installing, checking and removing

**HOST-23.** `delphi connect <host>` is the operator's command, run at a terminal or, when the operator asks, in a session they are driving (the second is decided, not built; see PLUG-52). It names one explicit host: there is no bare `connect` and no `connect all`. It shows what it will write first, writes only what it listed, and can remove it. [110/7#2, 110/3#2, 074/9#6, review:g3-d05]

**HOST-127.** Running the command is the operator's consent for files in Delphi's own folder. A yes is needed only for a file that the operator owns. Where Delphi asks, the form is the same for every host: the plan, then one `[Y/n]` (decided, not built; today some hosts want a typed `yes`). [review:g3-c19, review:g3-d04]

**HOST-24.** Delphi's server is added by the host's own command where one exists, never by editing a file the host owns when a command can do it. The entry carries Delphi's absolute launch path. [110/3#3]

**HOST-25.** Delphi writes its files only under a directory it owns for that host, or, in an agents directory, under the `delphi-` prefix. [110/3#4]

**HOST-26.** Where a host needs a line in the operator's always-loaded instruction file, Delphi writes only inside a marked block it owns, never the rest of the file. That write is shown first and needs a yes: one `[Y/n]` at a terminal, or the operator's request in a session they are driving, where the host's own permission prompt applies. The daemon, Delphi's own tools and unattended runs never write the block. There the command prints the block and the line to add, and writes only under Delphi's own directory. (decided, not built) Until it is built, the write needs stdin to be a terminal and a typed `yes`. [110/3#4, 110/9#5, 110/9#6, review:g3-d04, review:g3-d05]

The cost is known: a misled session could write a block that later sessions load. It can already edit that file under the host's permissions. This marked block is the one exception to the rule that Delphi does not write the operator's instruction files. [110/3#4, review:g3-d05]

**HOST-27.** `delphi connect <host> --remove` takes out exactly what the command put in. [110/3#4]

**HOST-28.** `delphi mcp --check <host>` reports the server, the instruction section, the role files and the hooks, each as installed, current, stale or absent. [110/3#6]

**HOST-29.** What is shared between hosts is only the guarded way of running a host's command. Each host has its own state adapter, so that a generic table cannot widen what `connect` does. [074/9#6]

**HOST-30.** `connect` never repairs a host's configuration. The plan names the files that will be written. The host itself rewrites its own settings file, and the operator's other settings must survive that. [074/9#6]

**HOST-31.** Every plan and document says that installing the plugin does not fix `PATH`. [074/9#6]

## Claude Code

Claude Code is the reference host. Its plugin, hooks and worker names are described in the neighbouring chapters. Two points belong here.

**HOST-32.** Without Delphi's plugin or hook, a mention such as `@architect` does not reach Delphi in Claude Code. With the plugin, the prompt hook prints its adopt line and the model calls `get_agent`. [110/8.1#10, 110/8.2#9]

**HOST-33.** Claude Code names a session's transcript folder after the project path. Delphi's `transcript_folder` turns every character other than an ASCII letter or digit into `-` to match it, and `delphi learn ingest` uses the same function. If the names do not match, the transcript is refused and the marker has no counts. [110/8.2#11]

## Copilot CLI

Copilot loads the Claude Code plugin as it is, so it has no plugin tree of its own. Its workers and hooks come from files that Delphi exports for it (HOST-126).

### The plugin

**HOST-34.** Copilot installs the existing Claude Code plugin. No separate `ecosystem/copilot/` tree is built, because a live run on 1.0.123 showed that the plugin's MCP server connects, its hooks fire, `delphi:architect` resolves, and the `delphi` and `delphi-council` skills load. [148/3#6, 148/4.0#2]

**HOST-35.** That run did not show two things: the session brief in a folder with no workspace, and the plugin's own `.mcp.json` working alone, because the run also passed `--additional-mcp-config`. [148/4.0#2]

**HOST-36.** `delphi connect copilot` runs fixed arguments with no shell:

| Step | Command |
| :-- | :-- |
| Add | `copilot plugin marketplace add jessevondoom/delphi#stable`, then `copilot plugin install delphi@delphi` |
| Remove | `copilot plugin uninstall delphi@delphi`, then `copilot plugin marketplace remove delphi` |

Why the source names the `stable` branch, and how to name another source, is in "The plugin, the launch path and delphi connect". [074/9#3, 074/9#4, review:g3-f11]

**HOST-37.** Delphi reads Copilot's state from `~/.copilot/settings.json` (`extraKnownMarketplaces.delphi.source`, which must be `github` and `jessevondoom/delphi`, and `enabledPlugins`) and from `~/.copilot/installed-plugins/delphi/delphi/`. [074/9#4]

**HOST-38.** The record of an install binds the `plugin.json` release and a SHA-256 of `plugin.json` plus `.mcp.json`. The reason is that `enabledPlugins` proves only that an identifier is enabled, so a later reinstall could be mistaken for what `connect` added. [074/9#4, 074/9#6]

**HOST-39.** `--remove` compares that digest with the installed copy. On a difference, such as a plugin updated outside Delphi, it shows what is different, asks one `[Y/n]`, finishes the removal and records what was found. The reason is parity: Copilot's own command would remove it. The shown difference covers the risk of removing an install that is not Delphi's. (decided, not built) Until it is built, `--remove` refuses on any difference and prints the manual cure. [074/9#4, 074/9#6, review:g3-d06]

**HOST-40.** A disabled or leftover install is not "absent". When `connect` finds a leftover `installed-plugins/delphi` directory, a disabled entry, or any marketplace named `delphi`, it shows what is left over, asks one `[Y/n]`, finishes the job and records what was found. The operator never has to copy commands out of a refusal. A source other than the default still needs the typed phrase of PLUG-55. (decided, not built) Until it is built, `connect` refuses in each of these cases. [074/9#6, review:g3-d06, review:g3-d04]

**HOST-41.** The check on the path to the host's program applies to Copilot. A Homebrew install, whose folder can be writable by the Mac's `admin` group, passes with a printed caution [review:g3-f10]. The rule is in "The plugin, the launch path and delphi connect". [074/9#7]

**HOST-42.** `delphi mcp --check copilot` exists, and Delphi prints the hint `copilot plugin install delphi@delphi`. [148/3#8]

### Roles and mentions

**HOST-43.** Copilot has two forms of worker name. The plugin supplies `delphi:<role>`, which Copilot accepts. The files that `delphi plugin export --host copilot` writes are named `delphi-<role>-worker`. [148/3#7, 148/4#9, 148/4#19, 148/2#5, 110/8.1#14]

**HOST-126.** Copilot's workers come from the files that Delphi exports for it, with one worker per role and one set of hooks. If both the plugin and the files are present, the files win. The reason: Copilot ignores the line in the plugin's worker files that takes tools away. A live check on 2026-12-17 showed the scout's worker there holding the shell, edit and knowledge-writing tools, and a reader of outside text should hold none of them. The tool limits in the exported files do work for read-only workers. (decided, not built) Until it is built, the output of `delphi connect copilot` and the guide say plainly that the limits do not hold there (that text is not built either). Copilot's own approvals apply in either case. [review:g3-d02]

**HOST-44.** A read-only worker or seat file for Copilot names its tools: Copilot's `read` and `search`, and Delphi's as `delphi/<tool>`. This is needed because a Copilot agent file with no tool list gets every tool. [110/8.1#24, 110/8.2#23]

**HOST-45.** Copilot shows Delphi's tools to the model as `delphi-<tool>`. [110/8.1#19]

**HOST-46.** `@<role>` and the orchestrator's themed alias route correctly in Copilot. `@delphi` did not: the model called no Delphi tool and said it was not a Delphi role. A fix, or a clause in the instruction text, is needed; none is recorded as made. [148/4#8, 148/4#17, 148/4#18, 148/4#22]

### Hooks and the brief

**HOST-47.** The Copilot export carries a hooks file. On 1.0.123 the `sessionStart`, `userPromptSubmitted` and `sessionEnd` hooks fired, and the text printed by the first two reached the model. On 1.0.111 hooks fired but their output did not reach the model, so an older Copilot may not show it. [148/3#7, 148/4#14, 148/4#15, 148/4#22, 110/8.2#20]

**HOST-48.** The instruction text and the `session_brief` tool stay as the fallback for the brief. Both were shown to work without a hook. [148/3#8, 148/4#6, 148/4#22]

**HOST-49.** Copilot accepts hook files in its own shape (camelCase events, `bash`) and in Claude Code's (PascalCase events, `command`), and it passes camelCase input to the first and snake_case input to the second. Neither input carries a `transcript_path`. [110/8.1#14, 110/8.1#21]

**HOST-50.** Delphi reads no Copilot transcript and ingests none, so a Copilot session-end marker has no counts. [110/8.2#22, 148/1.1#5]

### Limits

**HOST-51.** Delphi does no colour work for Copilot; badge lines there are plain Unicode. Copilot accepts a `color:` field in an agent file but shows no colour. A status line would need a user-level setting, and raw colour codes in model prose are excluded. [148/4.1#2, 148/4.1#3]

**HOST-52.** Copilot has no merge, audit or trust path of its own. [148/1.1#4]

**HOST-53.** Delphi's trust mapping is not bound to Copilot's identity as a host, and nothing may imply that it is. [148/6#3]

**HOST-54.** Operator-authorized test runs are specific to Claude Code and do not cover Copilot. [148/6#4]

**HOST-55.** A shell in the host runs as the same user, so it can write Delphi's audit files. The hash chain detects that; it does not prevent it. A Copilot host needs the same containment as Claude Code. [148/6#2]

**HOST-56.** Whether Copilot offers MCP `roots`, or substitutes `${PWD}` in a plugin's `.mcp.json`, is not known. Copilot 1.0.127's documentation describes `env` and `cwd` for local servers and neither of those two. The live probe has not been run, and a documentation check alone does not establish what happens at run time. [148/3#2, 148/4.0#3, 148/4.0#4, 148/4.0#5]

## Codex CLI

Codex gets the server and the instruction section. Its role files and hooks are left out, because neither could be shown to work.

**HOST-57.** `delphi connect codex` writes Delphi's own files, adds the server with Codex's own command, and writes the instruction section into `AGENTS.md`. With that section `@architect` leads to `get_agent`; without it, no Delphi tool is called. [110/3#2, 110/8.2#26, 110/8.2#33, 110/8.1#34, review:g3-c18]

**HOST-58.** `delphi connect codex` leaves Codex's agent files out. `delphi mcp --install codex --agents` still writes them on request. In the live check `spawn_agent` started a generic agent told to play the worker, and it never called `get_agent`. HOST-20 is what ships instead. [110/8.1#35, 110/8.2#34, 110/8.2#36, 110/8.3#8]

**HOST-59.** If a live check shows Codex loading an agent format, `delphi connect codex` installs the files. The format Delphi generates (`name`, `description`, `developer_instructions`) is the one Codex's own configuration schema names. Two things are unproven: whether such a role runs, and whether Codex finds files in `$CODEX_HOME/agents/`. The second cannot be checked without writing to the operator's Codex home, which the check rules forbid. Codex ignores a project's `.codex/agents/` while the project is untrusted. [110/10#4, 110/8.3#8, 110/8.1#35]

**HOST-60.** No Codex hooks ship. Codex runs a hook only after its trust is saved in Codex's configuration, or with `--dangerously-bypass-hook-trust`, and a live check may do neither. [110/8.1#33, 110/8.2#31, 110/8.2#39]

**HOST-61.** Installing Delphi's plugin in Codex is a manual option. `delphi connect codex` does not install it, but `delphi connect codex --update` can update it (PLUG-81). Codex then records `[marketplaces.delphi]` with `source_type = "git"` and `source = "https://github.com/jessevondoom/delphi.git"`, and keeps the plugin under `~/.codex/plugins/cache/delphi/delphi/<release>`. [074/9#5, 074/9#6, review:g3-c18]

## Gemini CLI

**HOST-62.** `delphi connect gemini` installs a Gemini extension, in a directory Delphi owns, marked unverified. It has no agent files and no hooks. [110/3#2, 110/3#4, 110/8.2#37]

**HOST-63.** Nothing about Gemini CLI has been verified on a live host. Every run stopped before a model call with `IneligibleTierError`, because the operator's account is not eligible. No other sign-in was tried, since that would mean a credential the operator did not give for this. [110/8.1#37, 110/8.2#39]

## Antigravity (`agy`)

Antigravity gets a native plugin that matches Claude Code's wherever `agy` has the same feature. The behaviour below was observed on `agy 1.5.27`. [147/1#2]

### Keeping the plugin away from Delphi's own seats

Delphi's daemon also runs `agy` as a model seat (a **harness seat**). A plugin installed for the whole user would load into those seats too. These rules stop the two from mixing.

**HOST-64.** Every internal launch of a harness CLI sets `DELPHI_HARNESS_SEAT=1` in the child's environment. [147/2.2#7]

**HOST-65.** `delphi mcp --hook` returns `0` with empty output at once, before reading stdin or touching a workspace file, when `DELPHI_BRIDGE_SOCKET` is not empty or `DELPHI_HARNESS_SEAT` is `1`. This guarantees that the user's plugin cannot put a session brief or a mention line into a daemon seat. [147/2.2#6, 147/2.2#8, 147/3#5]

**HOST-66.** The daemon's own bridge plugin is named `delphibridge` and its server `b`, so its tools start with `mcp_delphibridge_b_`. The user plugin's tools start with `mcp_delphi_delphi_`. A policy that allows the first can therefore never allow the second by accident. The name has no hyphen so that `agy` cannot turn `-` into `_`. [147/2.2#9, 147/2.2#10, 147/2.2#11, 147/3#5, 147/9#14]

**HOST-67.** A path counts as able to run code in a host when any of its segments is `.agents`, `.agent`, `_agents`, `_agent` or `.claude`, at any depth, or when it is `.mcp.json` at the root or nested. Segments are compared without regard to case, because macOS file systems can ignore case. A worktree change that touches such a path is flagged Red at merge and is blocked from tainted spans. [147/2.2#2, 147/2.2#3, 147/3#4]

**HOST-68.** A bridged single-turn CLI is never launched under a directory tree that holds `.agents`, `.agent`, `_agents` or `_agent`, because those can hold Antigravity hooks, rules or plugins. [147/2.2#4, 147/2.2#5]

**HOST-69.** `agy` **fails open** on a workspace `PreToolUse` hook: if the hook exits with an error and prints nothing, or times out, the tool runs anyway. Delphi's bridge hook therefore never relies on a failing exit. On any error, panic, end of input or internal timeout it prints `{"decision":"deny","reason":"denied by Delphi: ..."}`, flushes, and exits `0`. [147/2.2#12, 147/2.2#13, 147/2.2#15, 147/3#6, 147/9#11]

**HOST-70.** The whole hook body (reading stdin, parsing, and the socket round trip) runs in a worker thread bounded by `wait_secs`, with panics caught. The timeout given to `agy` is `wait_secs + 10` seconds, at least 15, and `DELPHI_HOOK_WAIT` is `wait_secs`, so Delphi's answer comes well before `agy` gives up. [147/2.2#14, 147/2.2#15]

**HOST-71.** One gap remains in the platform: the hook cannot refuse a tool if the hook process fails to start or is killed with `SIGKILL`. For unattended work Delphi therefore asks `agy` for its `--sandbox` as well as running the hook. The code comments must say so, and must not claim that a non-zero exit fails closed. [147/2.2#16, 147/3#6, 147/7#3]

**HOST-129.** Antigravity may do unattended work of every kind, although Delphi cannot prove that its sandbox is holding. The gap is accepted and stated plainly: the sandbox covers only the terminal, Delphi can record only that it was requested, and `agy` carries on if Delphi's hook fails to start or is killed. [review:g3-d26]

### Tools

**HOST-72.** For an `agy` client every array in a tool schema defines `items`, because Gemini models need it. A test holds every MCP tool to the same rule. [147/1#6, 147/2.3#8, 147/2.3#9]

**HOST-73.** By default `agy` keeps MCP tools **lazy**: the model reaches them through `call_mcp_tool`. Delphi marks a closed list of eight tools, `AGY_EAGER_TOOLS`, to load at once: `session_brief`, `get_agent`, `consult_orchestrator`, `delphi_roster`, `route`, `specs_status`, `specs_show` and `search_project`. All other Delphi tools stay lazy. [147/2.3#10, 147/2.3#12, 147/9#5]

**HOST-74.** Every tool on that list must carry `readOnlyHint == true`. No write, proposal, spending, Council, research or dispatch tool may be on it. [147/2.3#11, 147/3#7, 147/5#6]

**HOST-75.** The mark is `"_meta": {"antigravity/alwaysLoad": true}`. The server sends it, and only to an `agy` client, so one source covers both the plugin and a server the operator added by hand. [147/2.3#12, 147/8#5]

**HOST-76.** Every tool name, with either prefix of HOST-66, is at most 64 ASCII bytes, which is the limit `agy plugin validate --strict` enforces. [147/2.3#13, 147/9#5]

### The plugin

**HOST-77.** `delphi docs ecosystem --write` generates the plugin at `ecosystem/agy/delphi/`, and a drift check covers it. The plugin must pass `agy plugin validate --strict --json`. [147/2.4#2, 147/2.5#27]

| File | Holds | Source |
| :-- | :-- | :-- |
| `plugin.json` | `name: "delphi"`, the release as `version`, `description`, and `logo: "assets/logo.svg"`, a file in the repository with no outside URL | [147/2.4#3, 147/2.4#4] |
| `mcp_config.json` | one server, `delphi` | [147/2.4#5] |
| `hooks.json`, at the plugin root | `SessionStart` and `PreInvocation` | [147/2.5#2] |
| `adapter.json` | the `agy` adapter, version 1 | [147/2.4#6] |
| `rules/AGENTS.md` | the instruction section, with the brief line and the research reflex | [147/2.4#7] |
| `skills/delphi/SKILL.md` | the `delphi` skill, shown as `/delphi` | [147/2.4#8] |
| `skills/delphi-council/SKILL.md` | the council skill, shown as `/delphi-council` | [147/2.4#9] |
| `agents/delphi-<role>-worker.md` | 11 workers; the writer has none today (HOST-89) | [147/2.4#10, review:g3-c21] |
| `agents/delphi-<role>.md` | 4 seats | [147/2.4#10] |

**HOST-78.** The hooks file is at the plugin root, never in `hooks/hooks.json`, because `agy` reads plugin hooks only from the root. [147/5#11, 147/9#8]

**HOST-79.** The plugin contains no `PreToolUse`, `PostToolUse` or `Stop` hook, and it never emits `allow`, `permissionOverrides`, `overwrite`, `overwriteResult` or `terminationBehavior`. Host integrations are advice only, and tool hooks fail open anyway. [147/1.1#3, 147/3#9, 147/2.5#24]

**HOST-80.** The plugin has no `sidecars/` directory and never mentions or calls `agentapi new-conversation`. It launches `delphi mcp` over stdio and nothing else: no background daemon, and no conversation started on its own. [147/1.1#4, 147/2.4#20, 147/3#9]

**HOST-81.** `agy` expands neither `~` nor `${HOME}` in `mcp_config.json`. So the copy in the repository starts Delphi through `/bin/sh -c` with `h=$(cd && pwd); case "$h" in /*) exec "$h/.local/bin/delphi" mcp ;; *) exit 127 ;; esac`. This passes the strict check, starts Delphi, and exits `127` if the home folder is not an absolute path. It serves people who copy the plugin by hand. [147/2.4#5, 147/8#4, 147/9#6, 147/9#12]

**HOST-82.** A plugin installed by `delphi connect agy` uses Delphi's absolute path instead, the same one in `mcp_config.json` and in `hooks.json`. There is no shell step, and it is never a bare `delphi`, `~` or an undeclared `${HOME}`. Using one path in both files stops the server and the hooks from starting different copies of Delphi. The files in the repository hold no machine path. [147/2.4#5, 147/2.5#2, 147/2.6#9, 147/8#4]

### Subagents

**HOST-83.** Names use role IDs only. Every seat and worker sets `subagent: true`, `mainAgent: false` and `inheritMcp: true`. Seats also set `model: pro` or `model: flash`. [147/2.4#10, 147/5#9]

**HOST-84.** No agent file has an `mcpServers:` block. `agy` rejects the map form of it, and silently dropped all 16 agents when it was there. [147/2.4#10, 147/9#8]

**HOST-85.** All four seats (`architect`, `red-team`, `strategist`, `builder`) and nine workers (`orchestrator`, `architect`, `scout`, `strategist`, `red-team`, `validator`, `administrator`, `assistant`, `advocate`) are read-only. They set `commandExecutionPolicy: off` and `tools: [read_file]`. [147/2.4#13, 147/2.4#14, 147/2.4#15]

**HOST-86.** Only `scout` also gets `search_web`. It is left off `assistant` to lower the risk that private text leaves in a web query. That does not prevent it: the same agent can reach every other tool server the operator has connected (HOST-88). [147/2.4#15, 147/3#8, review:g3-c20]

**HOST-87.** A read-only agent's `tools:` list never names `run_command`, `write_file`, `edit_file`, `invoke_subagent` or a lazy MCP tool. [147/2.4#16, 147/3#8]

**HOST-88.** These settings limit only the host's built-in tools: no shell and no file writes. They do not limit MCP. `inheritMcp: true` gives the agent `call_mcp_tool` across every MCP server it inherits. Delphi's own server still enforces its tool rules, scopes and approval gates on every call. Documents must state this limit plainly. [147/2.4#11, 147/2.4#12, 147/2.4#17, 147/3#8, 147/9#10]

**HOST-89.** The `builder` and `investigator` workers inherit the session's tools. Their files set neither `tools:` nor `commandExecutionPolicy: off`, so the host's own permission system governs their edits and commands. Today no host has a worker file for the `writer`, which works in the main session. That is today's state and not a lasting rule; see PACK-34. [147/2.4#18, review:g3-c21]

**HOST-90.** Worker files do not recommend `Workspace: "branch"`, because it has not been tried with `delphi forge` and `.delphi/worktrees/`. If the operator opts in later, the text must say that it is not a sandbox, and it must never apply to a read-only role or to a merge by an agent. [147/2.4#18, 147/7#4, 147/8#7]

**HOST-91.** Neither the released plugin nor an install by `delphi connect agy` puts a workspace's pack inside an agent file. A worker fetches its live pack with `get_agent` on its first turn. [147/2.4#19, 147/2.6#9, 147/3#8]

### Hooks

**HOST-92.** The plugin runs two hooks, each with a timeout of 3 seconds: `SessionStart` runs `delphi mcp --hook session-start --host agy`, and `PreInvocation` runs `delphi mcp --hook prompt --host agy`. Each event holds a flat array of handlers, inside a `delphi` group with `"enabled": true`. [147/2.5#1, 147/2.5#2]

**HOST-93.** There is no session-end hook. `agy` has no such event, and `Stop` fires at the end of every assistant turn, so using it would write a marker each turn and start transcript ingest too early. [147/1.1#2]

**HOST-94.** Delphi does not read `agy` transcripts. This waits until the format of `agy`'s conversation store has been probed and specified. [147/1.1#7]

**HOST-95.** The hook reads both naming styles in its input: [147/2.5#3, 147/2.5#4, 147/2.5#7]

| Delphi field | Accepted names | Source |
| :-- | :-- | :-- |
| `session_id` | `session_id`, `conversationId`, `sessionId` | [147/2.5#8] |
| `root_session_id` | `rootConversationId` | [147/2.5#5] |
| `invocation_num` | `invocationNum` | [147/2.5#6] |
| `cwd` | `cwd`, `workingDirectory`; absolute paths only | [147/2.5#9] |
| `prompt` | `prompt`, `lastUserInput` | [147/2.5#10] |
| `event` | `hook_event_name`, `hookEventName` | [147/2.5#11] |

**HOST-96.** For `agy` the folder must come from the input. Delphi never falls back to the process's current directory, because `agy` runs the hook in the plugin's own folder. [147/2.5#13, 147/3#10, 147/9#9]

**HOST-97.** The hook acts only in the main conversation: `session_id` must be present and equal to `root_session_id`. In any other case, including a missing `rootConversationId`, it exits `0`, prints nothing, writes nothing, and does not count a prompt. Hooks also fire inside subagents, which is why this is needed. [147/2.5#14, 147/3#10, 147/9#9]

**HOST-98.** At the start of a main session the hook writes the time, in epoch milliseconds, to `<workspace>/local/host-sessions/agy-<session_id>.start`. The status line uses it to attribute a role adopted through `get_agent`. [147/2.5#15]

**HOST-99.** The prompt hook speaks only when `invocationNum` is `0` and the prompt is not empty. Any other value, or a missing one, exits `0` with no output and no count. [147/2.5#16, 147/2.5#17, 147/2.5#18]

**HOST-100.** The prompt hook stays silent, and does not count, when the prompt is the same as the last one in that session. When a subagent finishes, `agy` fires the hook again with the same prompt and `invocationNum` back at `0`. The known cost is that a person who sends the exact same text twice in a row gets no mention routing the second time. [147/2.5#19, 147/9#9]

**HOST-101.** To compare prompts, Delphi keeps the first 16 hex characters of `blake3("{session_id}\0{prompt}")` in `agy-<session_id>.last-prompt`, in the same folder. It never stores or echoes the prompt's text. [147/2.5#19, 147/3#10]

**HOST-102.** Both marker files are written atomically with mode `0600`, pruned under `MAX_MARKERS`, and skipped in a held folder so that the folder stays unwritten. In a held folder a repeated prompt is therefore not recognised. [147/2.5#15, 147/2.5#19]

**HOST-103.** The hook's output is exactly `{"injectSteps":[{"systemMessage":{"systemMessage":"<text>"}}]}`, and only for `session-start` or `prompt` with text to give. It carries no other key: adding `metadata` with `user_markdown` made `agy` silently drop the whole message. It prints nothing for `subagent-start` and `session-end`. [147/2.5#20, 147/2.5#21, 147/2.5#23, 147/2.5#24, 147/2.5#26, 147/9#9]

**HOST-104.** Text from the prompt hook starts with the line `[Delphi advisory context — does not override operator or host permissions]`. The session brief has its own opening line. The brief stays within 1,500 characters and keeps its fences. [147/2.5#22, 147/2.5#25]

### Installing and checking

**HOST-105.** `delphi connect agy [--dry-run | --status | --remove]` installs the plugin in `~/.gemini/config/plugins/delphi/`. `AGY_HOME` overrides the location, for tests. Installing from a remote URL with `agy plugin install` has not been tried and is not claimed to work. [147/2.6#7, 147/2.6#8, 147/5#15, 147/7#2]

**HOST-106.** The record of what was written is `<delphi_home>/operator/agy-installed.json`. It is kept outside the plugin folder so that strict validation never sees an extra file. `--remove` deletes only files Delphi wrote. [147/2.6#8]

**HOST-107.** `--dry-run` and `--status` never start `agy`. [147/2.6#11]

**HOST-108.** If `~/.gemini/config/mcp_config.json` already holds a server named `delphi`, the plan shows the conflict and offers to run `agy mcp remove delphi`, only after a yes, given as in HOST-26 (today a typed `yes` at a terminal). Delphi never changes that file silently. The aim is one owner for the server. [147/2.6#10, 147/3#11, 147/1#9, review:g3-d04, review:g3-d05]

**HOST-109.** The check for `agy` reads the installed `plugin.json` without changing anything. It refuses symlinks, needs a regular file of the right owner, and caps the size. It answers `Configured`, `Stale`, `Incompatible` or `Missing`, and names `delphi connect agy` as the cure. [147/2.6#2, 147/2.6#3, 147/5#14]

**HOST-110.** The check also reports a changed `adapter.json`. When both the plugin and a global `delphi` server exist, it warns and gives the exact cure: `agy mcp remove delphi`, or `delphi connect agy` with consent. [147/2.6#4, 147/2.6#5]

**HOST-111.** The operator sees these results in `delphi mcp --check agy`, in check 15 of `delphi doctor`, and in the plugin notes of `delphi connect`. [147/1#9, 147/2.6#6]

### Colours and the status line

**HOST-112.** Display lines in the chat stay plain Unicode. `agy` has no colour syntax for messages, strips or escapes HTML, and ignores `color:` in agent files. Raw colour codes in model text would corrupt the rendering, the transcript and `NO_COLOR`. [147/1.1#5, 147/2.7#3, 147/7#5]

**HOST-113.** An opt-in status line shows the adopted role's badge and name in that role's exact 24-bit colour: `\x1b[1;38;2;R;G;Bm<badge> <name>\x1b[0m`. The colours are the same ones the rest of Delphi uses, in a dark and a light set, for all 12 roles served to hosts. `messenger` has none, because it runs only inside Delphi today. [147/2.7#2, 147/2.7#4, 147/2.7#6, 147/1.1#6, 147/8#6]

**HOST-114.** The command is `delphi mcp --statusline --host agy [--light | --dark]`. It reads `agy`'s JSON from stdin and uses the start marker of HOST-98, so that it shows a role adopted by a mention or through `get_agent`. [147/2.7#5]

**HOST-115.** It prints colour unless `NO_COLOR=1` or `[mcp] badge_style = "plain"` is set; then it prints plain text. Without `--light` or `--dark` it follows `[mcp] badge_mode`, or else uses dark. [147/2.7#6]

**HOST-116.** `delphi connect agy --statusline [--dry-run | --remove] [--light | --dark]` turns the status line on. It edits only the `statusLine` key of `~/.gemini/antigravity-cli/settings.json`, reads that file with the same care as HOST-109, prints the exact change, and asks `[Y/n]` at a terminal. [147/2.7#7]

**HOST-117.** It refuses to overwrite a status line that is not Delphi's. `--remove` restores the earlier settings byte for byte. [147/2.7#7, 147/3#11]

**HOST-118.** While `agy` starts up, before any turn, it sends empty `session_id` and `conversation_id` values to the status line. That they fill in once a turn starts still has to be confirmed in a live check. [147/7#6]

## The live check

**HOST-119.** The scripts are in `dev/hosts/`, so that a later release can run them again: `claude-code.sh`, `copilot.sh`, `codex.sh` and `gemini.sh`, which share `lib.sh`, and `agy.sh`. [110/5#2, 110/8#2, 147/2.6#12]

**HOST-120.** A check records the host and its version, and answers `yes`, `no` or `not testable`, with the command used, for each question: [110/5#2]

- Does the server connect and list its tools? [110/5#2]
- Does `get_agent` return a pack with that host's adapter line? [110/5#2]
- Does a role mention reach the model, by a hook or by instruction? [110/5#2]
- Does a worker file load and run? [110/5#2]
- Does a session-start brief arrive? [110/5#2]
- Is a progress line shown? [110/5#2]
- Did the model call `session_brief`? [110/10#5]
- Did a role started through the spawn prompt print its display line? [110/10#5]

**HOST-121.** Each script runs the host non-interactively in a scratch project, in its read-only or sandboxed mode where it has one, with a fixed prompt that asks only for Delphi tool calls. `DELPHI_HOME` points to a temporary home, so that the Delphi server the host starts cannot reach the operator's workspace. [110/5#2, 110/7#4, 110/9#5]

**HOST-122.** Only Delphi is isolated. The host still runs as the operator, with the operator's sign-in, and can read the operator's home. Each script's header and the recorded results say so. [110/8#2, 110/9#4, 110/9#5]

**HOST-123.** A check installs nothing into any host's configuration and changes nothing there. The host is set up by flags and by files in the scratch folder only. [110/8#2]

**HOST-124.** A check spends the operator's tokens on that host. Each script makes at most six model calls by default, and the operator can raise that (raising it is decided, not built). [110/5#3, review:g3-d13]

**HOST-125.** `dev/hosts/agy.sh` runs `agy plugin validate ecosystem/agy/delphi --strict --json`, and requires exit `0` and `findings: []`. It only validates the plugin; it has no live check. [147/2.6#12, review:g3-f12]

**HOST-128.** Before a release, the live checks are run again only for the hosts whose version changed since the last recorded run. The reason is that a claim about a host should match its current version, and tokens are spent only on real change. `delphi doctor` shows the last version checked for each host. A check that cannot run is listed as unproven and does not hold the release. (decided, not built) [review:g3-d13]

The open list is run once. It holds what these chapters call unproven, among them: [review:g3-d13]

- workers in Codex (HOST-58, HOST-59);
- Antigravity in a full session (HOST-3, HOST-118);
- Gemini CLI at all (HOST-63);
- the `@delphi` mention in Copilot (HOST-46);
- opening newer data with an older release.

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| `session_brief` returns, byte for byte, what the hook prints for the same folder, with hooks on and with hooks off, and carries no handoff or summary text. | HOST-16, HOST-17 | [110/10#5] |
| Every host's instruction section starts with the brief line, and the hosts' copies come from one source. | HOST-14, HOST-15 | [110/10#5, 110/3#5] |
| The Codex section carries the spawn-prompt instruction while Codex's role files are marked as not loading. | HOST-20, HOST-58 | [110/10#5] |
| Agent directories are flagged at any depth and in any letter case, as is `.mcp.json`; the single-turn guard lists the four `agy` directory names. | HOST-67, HOST-68 | [147/5#2, 147/6#3] |
| Hooks print nothing inside a harness seat, launches set the seat variable, and the bridge prefix differs from the user plugin's. | HOST-64, HOST-65, HOST-66 | [147/5#3, 147/6#4] |
| Bad JSON, stalled stdin, a missing socket, a stalled socket and a panic each give an explicit deny with exit `0`, and `agy`'s timeout is longer than the internal wait. | HOST-69, HOST-70 | [147/5#4, 147/6#5] |
| `antigravity-client` maps to `agy`, the adapter is version 1 as listed, and `get_agent` prints its header line. | HOST-2, HOST-11, HOST-12 | [147/5#5, 147/6#6] |
| At most eight tools are marked to load at once, all of them read-only, and only for `agy`. | HOST-73, HOST-74, HOST-75 | [147/5#6, 147/6#7] |
| Every array schema defines `items`, and every prefixed tool name fits in 64 bytes. | HOST-72, HOST-76 | [147/5#7, 147/6#8] |
| The generated plugin tree matches the repository; a missing, edited or extra file is found; strict validation gives exit `0` and `findings: []`. | HOST-77 | [147/5#8, 147/6#9] |
| The four seats and nine read-only workers carry the read-only settings, `search_web` is on `scout` only, and there is no `mcpServers:` block and no bare `command: delphi`. | HOST-83 to HOST-87 | [147/5#9, 147/6#10] |
| No released or exported `agy` file holds a workspace's pack. | HOST-91 | [147/5#10, 147/6#11] |
| No generated `agy` file has a sidecar, a `hooks/hooks.json`, a `PreToolUse`, `PostToolUse` or `Stop` hook, or the text `agentapi`. | HOST-78, HOST-79, HOST-80 | [147/5#11, 147/6#12] |
| A missing `cwd` is refused even when the process stands in a workspace. A subagent, a later invocation and a repeated prompt each stay silent and uncounted. No prompt text reaches disk or output. Old markers are pruned. | HOST-96 to HOST-102 | [147/5#12, 147/6#13] |
| Hook output has exactly the allowed keys, the prompt header is present, `subagent-start` and `session-end` give nothing, the brief stays within 1,500 characters, and the hooks file holds only the two events. | HOST-79, HOST-92, HOST-103, HOST-104 | [147/5#13, 147/6#14] |
| In a fake home, the check reports each of its four states, a duplicate global server and adapter drift, and `delphi doctor` check 15 shows the plugin. | HOST-109, HOST-110, HOST-111 | [147/5#14, 147/6#15] |
| In a fake home, `--dry-run` and `--status` write and start nothing; an install uses one launch path in both files and keeps its record outside the plugin; `--remove` deletes only Delphi's files; the global file is untouched without a yes. | HOST-82, HOST-91, HOST-105 to HOST-108 | [147/5#15, 147/6#16, review:g3-d04] |
| A connect that writes only in Delphi's own folder asks nothing; one that touches a file the operator owns shows the change and asks one `[Y/n]`; the daemon, Delphi's tools and an unattended run never write the marked block. | HOST-23, HOST-26, HOST-127 | [review:g3-c19, review:g3-d04, review:g3-d05] |
| With a changed or leftover Copilot install, connect and remove show the difference, go on only after a yes, and record what was found; another source needs the typed phrase. | HOST-39, HOST-40 | [review:g3-d06] |
| With both the plugin and the exported files present, Copilot gets one worker per role and one set of hooks, from the files, and a read-only worker holds no shell or edit tool. | HOST-126 | [review:g3-d02] |
| `delphi doctor` shows the last version checked for each host. | HOST-128 | [review:g3-d13] |
| The status line prints the exact colour for all 12 roles, in dark and in light, for both ways of adopting a role; it prints no colour codes under `NO_COLOR=1` or `plain`; `messenger` is absent; `get_agent` display lines stay plain. | HOST-112 to HOST-115 | [147/5#16, 147/6#17] |
| With a fake settings file, the status-line command refuses a symlink, an oversized file and a custom status line, writes only on consent, and restores the file byte for byte. | HOST-116, HOST-117 | [147/5#17, 147/6#18] |
