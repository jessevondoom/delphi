---
id: rewrite-host-first-and-mcp
title: "Where agents run, and the MCP server"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, hosts]
---

# Where agents run, and the MCP server

An operator often works in another coding tool, such as Claude Code, Copilot CLI, Codex or Antigravity. This chapter calls such a tool a **host**. Delphi serves a host through one local program, `delphi mcp`, which speaks the Model Context Protocol (MCP): a standard way for a tool to offer functions, prompts and files to a model.

The main idea is **host first**. A role's work happens in the host, with the host's own tools and permissions. Delphi supplies what the host lacks: the role's instructions, its memory, the project's specs, the knowledge base, and the checks a host cannot do for itself. Delphi runs a role **inside** (in its own daemon) only where its audit trail or its other model families are the point.

Through the server a host can do five things: act as a Delphi role, learn about the project, ask for help, ask for a Council, and propose what it learned back to Delphi. `[062/1#2, 062/1#3, 062/1#4, 062/1#5, 062/1#6, 062/1#7]`

Four terms recur:

- **Agent pack**: the assembled text of one role, ready for a host to adopt.
- **Daemon**: Delphi's background process. It does everything that writes, dispatches or spends.
- **Taint tier**: how far a text is trusted. `L0`, or `external_untrusted`, is the lowest.
- **Seat**: one role taking part in a Council, a Panel or a review.

## Where work runs

**MCP-1. Host first.** A role runs in the host unless the table in MCP-2 says otherwise. Delphi grants the host nothing. Skills translate between the two sides; they do not limit either. `[098/1#2, 098/2#2, 098/3.1#9, 098/14#3]`

**MCP-2. The table of places.** `[098/3.1#2, 098/3.1#3, 098/3.1#4, 098/3.1#5, 098/3.1#6, 098/3.1#7, 098/3.1#8, 098/3.1#9]`

| Activity | Runs | Notes |
| :-- | :-- | :-- |
| Council | Inside, always (console or headless) | A typed error if the daemon is unreachable (MCP-76) |
| Panel | Host, plus inside seats for families the host lacks | One family is allowed, and labelled |
| Red team | A host seat plus inside seats of other families, as the caller chooses | One family or several |
| Research and investigation (`scout`, `investigator`) | Host, on the source ladder: Delphi's knowledge and trusted sources first, then the host's own tools and connectors | Offer the inside route when Delphi was not invoked explicitly |
| Build (`builder`) | Host, against an approved spec | See "Building in the host" |
| Spec drafting and review | Drafting anywhere; before approval, a red-team read by another model family | See MCP-115 |
| Everything else | Host | |

**MCP-3. A Council is never imitated.** It runs in the daemon because its audit trail is the product. If the daemon cannot be reached, the answer is a typed error. `[098/2#3, 098/3.1#3]`

**MCP-4. Authority does not widen.** Nothing here lets a host act outside its own permissions or a sandbox, approve its own action, or raise the trust of content it read. Red actions still always ask. A role served to a host is instructions, not authority: it does not inherit Delphi's merge gates, sandbox worktrees or right to spend on its own. `[062/1.1#2, 072/1.1#2, 098/1.1#2]`

**MCP-5. Same mind, different execution.** A role outside Delphi has the same instructions, heuristics and counterweights as inside, and acts strictly under the host's permission model. `[072/1#2, 072/2#2]`

**MCP-6. Host behaviour is best effort.** What this chapter asks of a host's own conduct (reaching for a role, making the research offer, writing a summary) is guidance Delphi cannot enforce. `(prompt-only)` `[098/2#5]`

**MCP-7. Labels carry the honesty.** Every record says where each seat ran and in which model family. A single-family Panel is labelled, not refused. `[098/2#4, 098/14#4]`

**MCP-8. Code decides the place.** Routing, place and thresholds are code and data. No model runs to decide where a role runs. `[098/2#7]`

**MCP-9. What Delphi still runs itself.** `[098/23.1#2, 098/23.1#3, 098/23.1#4, 098/23.1#5, 098/23.1#6, 098/23.1#7]`

| Path | Carrier | Writes? |
| :-- | :-- | :-- |
| Council seats | A CLI or API seat in the daemon | No: the code offers a seat eight reading tools and no other Delphi tool. Native tools: not traced |
| Panel and red-team seats of other families | `claude`, `agy` or an API seat | Read-only by role; not checked in code |
| API-key and gateway seats | API dialects | Depends on the role; not traced |
| `delphi run`, including `/build` cases | The operator's CLI by default | Yes |
| App chat | The daemon; carrier not traced | Not traced |

An agent must trace what Council seats, seats of other families and app chat can write, native tools included, before this chapter states it as fact. Until then the cells that say "not traced" or "not checked in code" are open. [review:g3-c43]

### The `locus` declaration

**MCP-10. A role or skill can say where it runs.** Roles (`agents/<role>/AGENT.md`) and skills (`skills/<name>/SKILL.md`) take an optional frontmatter field, `locus: host | inside | either`. Absent means `either`: the host runs it unless MCP-2 sends it inside. `[098/3.2#2, 098/3.2#3]`

**MCP-11. `inside` means the host must not run it.** The one skill that is `inside` is `council-moderation`, so that Council records stay trustworthy. The skills `external-comms-dispatch`, `github-ops-sync` and `mcp-server-integration` are served to a host. Each opens with a line that says Delphi's approval cards do not apply there and the host's approvals do. The reason: they are only instructions, and the host can already do these things under its own approvals. `(decided, not built: today the three are marked inside)` `[098/3.2#4, 098/14#18, review:g3-d09]`

**MCP-12. A role that hosts are not served is `inside`.** A role with `host_servable: false` is `inside` by that rule, and `locus` does not override it. The `messenger` no longer carries that mark once MCP-19 is built. `[098/3.2#5, review:g3-d09]`

**MCP-13. `locus` is a declaration; `venue` is a fact.** `get_agent` and `get_skill` return the `locus` in the pack header. The record of a run carries `venue`, which the daemon sets from the transport and which says where the run really happened. `[098/3.2#6, 098/14#19]`

**MCP-14. The field is checked.** The files under `schemas/` and `docs/reference/` describe it, and frontmatter is linted. `[098/3.2#7]`

## Acting as a role: agent packs

**MCP-15. One builder.** The code that builds prompt blocks 1 to 4 for a Delphi agent also builds the pack. There is never a second renderer, so the pack cannot drift from what the agent has learned. `[062/2#2]`

**MCP-16. What a pack holds, in this order.** `[062/4.2#2, 062/4.2#3, 062/4.2#4, 062/4.2#5, 062/4.2#6, 062/4.2#7, 062/4.2#8, 062/4.2#9, 062/4.2#10, 062/12#10]`

| Part | Content |
| :-- | :-- |
| 1. Governance preamble | Includes the fixed statement that nothing later relaxes it |
| 2. Role instructions | `agents/<role>/AGENT.md` and any bundle extension |
| 3. Heuristics | Release, team, operator and workspace scope, filtered by role, broadest first |
| 4. Lessons | Operator then workspace; only this role's lessons |
| 5. Operator profile summary | At most 1 KiB. Left out of host packs; no setting to include it exists yet `[review:g3-f28]` |
| 6. Project layer | When the folder is a registered project: project memory for this role and the `_index.md` pointer |
| 7. Skill index | Names and one-line descriptions, not bodies |
| 8. Header | The content hash, the scopes included, the Delphi version, and `tuned_for` (the model class Delphi gives this role), so the host can judge fit |

**MCP-17. Size and provenance.** The 12 KiB combined cap and the per-scope budgets of agent memory apply to parts 3 to 6. Every part carries its scope, tier and provenance. Compact packs and their budgets are in "Role packs, worker files and session hooks". `[062/4.2#11]`

**MCP-18. Any role may be asked for by name, unless it refuses.** The manifest field `host_servable` (default `true`) lets a role refuse. A `host_servable` that is not a boolean also refuses, until the operator corrects it. `[062/4.3#2, 062/12#3, 062/14#9]`

**MCP-19. The `messenger` and the `builder` are served, and each pack says what does not travel with it.**

- The `messenger`'s pack opens with a line that says Delphi's approval cards do not apply in the host and the host's approvals do. The host's approvals guard what the host sends, and Delphi's cards still guard what Delphi sends. `(decided, not built)` Today it ships with `host_servable: false` and is refused, and the operator turns it on by changing that field in the workspace's ratified agent override.
- A host acting as the `builder` gets the role's judgement, test-first discipline and lessons. It does not get the isolated worktree, the sandbox or the merge gates, so the host's own permissions govern its writes. The pack header says so.

`[062/4.3#2, 062/12#9, 062/14#9, review:g3-d09]`

**MCP-20. A pack is advice.** It states the role's access scope as advice; the host is bound by its own permissions, not the role's. The server's `instructions` and every pack header say so. Turn budgets, circuit breakers, handoff contracts and Council behaviour are Delphi harness code and do not run in a host. The rule linter rejects role or pack text that claims to grant a host authority. `[062/4.4#2]`

**MCP-21. The fixed disclaimer.** Every pack header and the MCP instruction string carry this text unchanged, because a host runs without Delphi's sandbox or merge gates:

> *"[Advisory only — Host sandboxing, shell permissions, and approval gates apply. Instructions do not confer system authority.]"*

The pack also keeps its standing sentence: "Your host's permissions apply to everything you do. You have no authority beyond them." `[072/3.2#2, 072/3.2#3, 098/4#4]`

**MCP-22. A served role signs its answers.** The operator can then see that Delphi's discipline is active. The text of the signature, now `(role, via delphi)` after the badge and the display name, is set in "Names, badges, headers and personas", with the header rule. The display name comes from the theme at run time, and control characters are removed from it. `[072/1#3, 072/3.1#2, 072/3.1#3, 072/3.1#4, 072/10#2, review:g3-f02]`

**MCP-23. A pack does not change during a session.** It is byte-stable for a given content hash, and the same inputs give the same hash. A host fetches again only when the hash changes. Lessons learned mid-session go in the tail, never the prefix, which keeps the prompt cache stable. `[062/4.5#2, 062/14#11]`

**MCP-24. Packs need no daemon.** Packs, role and skill listings and project reads work with no daemon running. Everything that dispatches or writes needs it. `[062/4.6#2]`

**MCP-25. A pack names capabilities, not Delphi's tools.** The names are `read`, `search_code`, `search_web`, `fetch`, `edit`, `shell` and `delegate`. An adapter under `ecosystem/<host>/` maps each to the host's own tool; for Claude Code these are `Read`, `Grep`, `WebSearch`, `WebFetch`, `Edit`, `Bash` and `Agent`. The adapter carries a `version` and a content hash. `get_agent` returns the hash of the adapter the pack was written for, and `delphi doctor` reports a stale adapter. Other hosts' adapters are in "What differs by host". `[098/4#2]`

**MCP-26. A missing capability is said, not hidden.** The pack header marks it unavailable; the role goes on without it and says so. `[098/4#3]`

### Generated packs

**MCP-27. How a generated pack is made.** `spawn_agent_pack` makes a one-off specialist from a base role, for a task that needs a persona beyond the built-in ones. Code joins four parts in order: the governance preamble; the base role's `AGENT.md`, which keeps its counterweights; the active project's context (specs, plans, index); and the specialized heuristics and focus. A model may not invent permissions or leave out the disclaimers, and no input can override the preamble. `[072/2#3, 072/4.2#2, 072/4.2#4, 072/4.2#5, 072/4.2#6, 072/4.2#7, 072/4.2#8, 072/10#5]`

**MCP-28. Its input.** No other field is accepted. `[072/4.2#3]`

| Field | Rule |
| :-- | :-- |
| `base_role` | Required. One of `architect`, `builder`, `investigator`, `scout`, `red-team`, `strategist`, `writer`, `validator`, `administrator`, `assistant`, `advocate` |
| `specialization` | Required. 1 to 64 characters |
| `domain_focus` | At most 200 characters |
| `custom_heuristics` | At most 5 items of at most 200 characters |

**MCP-29. Task work only.** `council_open`, `council_brief` and red-team seats accept only canonical roles or registered bundle agents. A pack id is refused there with a fixed sentence. `[098/9#2, 098/9#3, 098/12#7, 098/14#6]`

**MCP-30. A pack never widens its base role.** Scope, tools and counterweights come from the base role; the pack may narrow or equal them. For any `custom_heuristics`, the pack text contains no grant of a tool, permission, approval or scope. `[098/9#4]`

**MCP-31. No cap on the number of packs.** `spawn_agent_pack` is not refused for how many packs a task or a session has made. The reason: limits belong in tokens, and making a pack spends none of Delphi's. `(decided, not built: today [mcp] max_packs_per_task (5) and max_packs_per_session (20) still refuse)` `[098/9#5, 098/14#21, review:g3-d08]`

**MCP-32. A pack is ephemeral.** It has a content hash. Free-form agent authoring is not offered. A pack is not turned into a new role. To keep a craft, the operator adds it as a bundle specialist under a shipped role; see "Roles, manifests and the registry". `[098/9#6, 098/1.1#6, review:g2-d05]`

## The server

**MCP-33. The command.** `delphi mcp [--workspace <name>] [--home <dir>]` is an MCP server on stdio. Its limits are a 64 KiB request line, a 500-character query and a 256 KiB result. It always gives an answer or silence, never a crash. It shares its framing, limits and path guard with `delphi bundle serve`. `[062/3.1#2]`

**MCP-34. The MCP process is offline and writes only a few files of its own.** It opens no network connection. The files it writes are a short list: the adopted-role marker, imported agendas, session messages and a spec read counter. Anything else that writes, and anything that dispatches or spends, goes through the daemon's local socket, which applies scope, taint and the on/off switch. No new MCP tool may write outside that list and Delphi's own log. `[062/2#3, 062/14#2, 098/12#10, review:g3-c06]`

**MCP-35. Same machine, same user.** Standard input and output are local by construction, and no new authentication is added. A remote host is out of scope; a later design would bring back a first-call approval card and a stronger identity. `[mcp] allow_remote = false` is reserved for it, and `true` is refused with a clear message. `[062/1.1#3, 062/3.2#2, 062/3.2#3, 062/12#5, 098/1.1#5]`

**MCP-36. The host socket.** The daemon binds a separate unix socket for hosts, `<hash>.host.sock`, beside the console, narrator and relay sockets.

- It is `0600` in a `0700` directory and refuses a peer whose user ID differs.
- Its token scope is `host`, which needs no terminal, because another tool starts the MCP process.
- It may call exactly the registered list of host methods, which is fixed in the code and checked by a test. `[review:g3-c07]`
- It cannot subscribe to events, and no other scope's token works on it.

`[062/3.2#2, 062/3.2#4, 062/14#5]`

**MCP-37. The server never starts a daemon.** With none running, a tool that needs one answers `daemon_not_running`, and the host keeps working in pack mode: tools that only read still answer from files. `[062/2#6, 062/3.2#4, 062/14#3]`

**MCP-38. No card for a first call.** The operator works both sides, so none is raised. What remains is read-only dispatch, content-not-commands and the switch. These stay mandatory, because a host steered by injected content is the remaining risk. `[062/3.2#5, 062/12#5]`

**MCP-39. What a host sends is content, not commands.** A question, a note or a pointer is untrusted data at the host's tier. It cannot dispatch, choose a scope or tier, name a tool, name a role other than its request's, or raise trust. `[062/2#4, 062/14#4]`

**MCP-40. No argument sets the record.** No tool argument can set, override or hint at `venue`, `locus` or `adopt`. `[098/12#6]`

**MCP-41. Which project.** The workspace and project are found from the server's folder, or `--workspace`. A folder outside every registered project gets the home layer and the shared default project (decided, not built; today the home layer only). Lessons from unrelated folders will therefore meet there. The server never registers or scaffolds a folder. A duplicate or corrupt registration falls back to home scope with a diagnostic. The full order of sources is in "Projects: identity, scaffold, moves and resolution". `[062/3.3#2, review:g4-d24]`

**MCP-42. The switch.** `[mcp] enabled = true` is the default. The operator turns it off in `config.toml`, or with `delphi mcp --enable off` and `delphi mcp --enable on`. When it is off, `delphi mcp` still starts, so the host's configuration does not break; every tool call answers `disabled_by_operator` and nothing reaches the daemon. The file is read at each call, so a change takes effect at once. `delphi status` and `delphi doctor` show the state. The command goes through the running daemon, which edits `config.toml` in place, keeps every comment and other key, and refuses a file it cannot parse. `[062/3.4#2, 062/8.3#4, 062/9#4, 062/14#8, 062/15#7, review:g3-c14]`

**MCP-43. No limits and no quotas.** There is none on local MCP use and none on running the CLI. No setting limits how often a host may call Delphi, and a second Council at the same time is not refused. Other `[mcp]` settings exist, for example for badges, hooks and messages, but none of them is a limit on calls. `[review:g3-c09, review:g3-c10]` The operator decided this because using Delphi from another tool is encouraged, not a risk to meter; dollar budgets were rejected as too complex across services. `max_help_per_session`, `max_concurrent_councils`, `cooldown_seconds` and `max_proposals_per_session` are rejected as unknown keys. Metering later would be a new decision with its own spec. Three things are not quotas and stay: the `[budget]` settings for what a task may spend, the size limits on one input, and the authority rules (tier `L0`, read-only narrowing, the sandbox). `[062/1.1#4, 062/9#2, 062/9#5, 062/9#6, 062/12#6]`

**MCP-44. A host session.** It is one server process's lifetime, named by a random 16-hex ID that the process makes. The model never supplies the ID, the tool name or the folder; the process takes them from the handshake and its working directory. The ID labels what a session staged and groups its requests. It is not a counter. `[062/9#7]`

**MCP-45. `delphi bundle serve` is a separate server.** It keeps its two tools and its golden `tools/list`. `[062/1.1#6, 062/3.1#2]`

## The tools

**MCP-46. The tools this chapter describes.** Panel tools such as `council_open` are in "Panels and seats from other families"; research tools are in "Running a piece of research". `[062/4.1#2, 062/4.1#3, 062/4.1#4, 062/4.1#5, 062/4.1#6, 062/5#4, 062/8.1#2, 062/8.1#3, 062/8.1#4]`

| Tool | Purpose | Needs the daemon |
| :-- | :-- | :-- |
| `list_roles` | Each role's ID, one-line purpose, whether it is servable, and the skills it may use | No |
| `get_agent(role)` | The agent pack. Also an MCP prompt per role, so a host can adopt it with a slash command | No |
| `list_skills`, `get_skill(name)` | The skill catalog and one `SKILL.md`, loaded on demand and never part of the pack's frozen prefix | No |
| `spawn_agent_pack` | A generated pack (MCP-27) | No |
| `route(task, domain?, role?)` | Which agent fits; a dry run that dispatches nothing | No |
| `consult_orchestrator` | A briefing on a task (MCP-56) | No |
| `specs_status` | What may be built | No |
| `search_project`, `search_memory`, `query_memory` | Project and memory search | No |
| `kb_retrieve` | Passages from the knowledge base and the project | See the research chapters |
| `scaffold_status` | Whether the folder is a Delphi project | No |
| `request_help`, `help_result` | Ask Delphi's agents | Yes |
| `request_council` | A Council inside Delphi | Yes |
| `propose_note`, `record_session_summary`, `propose_kb_entry`, `handoff_put`, `handoff_get` | Send work back | Yes |
| `propose_council_record` | Import the result of an unaudited agenda | See MCP-80 |
| `cancel_job` | Stop a job this session raised, or another session's when the operator asks (MCP-113) | Yes |

**MCP-47. Role IDs only.** Theme names never appear outside `themes/`, and packs and project resources contain none. `[062/4.1#7, 062/14#10]`

### Project awareness

**MCP-48. Project files as resources.** In a registered project the server offers `delphi://project/<path>` for `_index.md` and the `.md` files under `specs/`, `plans/`, `context/` and `research/`. Only a path that was listed is served. Symlinks, hidden files and anything past the size and count caps are skipped. Each carries its scope, tier and provenance, and none is an order. `[062/5#2, 062/5#3]`

**MCP-49. `specs_status` answers "what may be built?"** It lists each spec and its status. A spec is `buildable` only when it is `approved`. `[062/5#4]`

**MCP-50. `search_project(query)` and `search_memory(query, role?)`.** They search the project and home layers. `search_memory` covers the named role's own memory plus summaries the operator promoted; with no role, only the shared ones. Every result is `external_untrusted`.

- The search index only **orders** documents that are already allowed: indexed hits lead and the keyword ranking follows. A path the index returns that is not an allowed document is never served, so role isolation holds.
- The index is opened read-only, with no schema work. A missing or foreign index file is an error, never a new index.
- An embedder is used only if the index already holds vectors from that same model, because the server cannot rebuild them.
- With no index, no model or no hit, the search is by keyword.

`[062/5#4, 062/11#12]`

**MCP-51. A search says what it left out.** A reply from these two tools adds: `[062/11#20]`

| Field | Meaning |
| :-- | :-- |
| `matched` | Documents that matched before the cut |
| `returned` | Documents returned |
| `limit` | The limit applied, after it is held to at most 10 |
| `hint` | Only when it helps: one of Delphi's fixed sentences with at most one number |

- The hint never repeats the query or any document text, so a hostile query or file cannot write into it.
- `detail` is `full` (default) or `concise`. `concise` drops the line preview and keeps the layer, path, line, `source_type` and the note that the result is data. It is a plain string and not an array, because `agy` and Gemini hosts refuse an array schema without `items`. Any other value is refused with a fixed sentence that does not repeat it.
- When the bridge cuts a result over 400,000 characters, its notice gives the limit, the result's size and how to ask for less.

**MCP-52. Isolation.** Through Delphi's tools a host may not read another role's memory, another project's memory, operator-private files, or anything outside the closed set the path guard lists. Registering a project does not ratify its content: files keep their real provenance and taint. `[062/5#5, 072/1.1#4, 062/14#10]`

**MCP-53. `query_memory`.** It searches lessons, heuristics, decisions and reflections across roles.

| Field | Rule |
| :-- | :-- |
| `query` | Required, 1 to 500 characters |
| `role` | A role ID of at most 64 characters; omit it for shared team memory |
| `facet` | `all` (default), `lessons`, `heuristics`, `decisions`, `reflections` |
| `limit` | 1 to 20, default 10 |

Results stay within the active project layer and the shared home layer (`$DELPHI_HOME/operator/`). An unclear project fails closed. A query that names another project is refused with `error: forbidden_cross_project_query`. Credentials, event logs and unratified `L0` proposals from other sessions are excluded. `[072/1#6, 072/2#4, 072/6.1#2, 072/6.1#3, 072/6.2#2, 072/6.2#3, 072/6.2#4]`

**MCP-54. `kb_retrieve`.** It returns passages for a host to use as retrieved context.

| Field | Rule |
| :-- | :-- |
| `query` | Required, 1 to 500 characters |
| `limit` | 1 to 10, default 5 |
| `status_filter` | `all` (default), `validated_only`, `propositions_included` |
| `scope` | `all` (default), `project_only`, `core_only` |

Each passage is wrapped in `<!-- delphi:rag … -->` and `<!-- delphi:rag:end -->` with its `chunk_id`, `status`, `source` and `confidence`. The status is `noted`, `checking`, `validated` or `contested`. Ranking and labels are in "Search and retrieval". `[072/1#5, 072/5.1#2, 072/5.1#3, 072/5.2#2, 072/5.2#3, 072/5.2#4]`

**MCP-55. Scaffolding is suggested, never done.** `scaffold_status` takes no input and reports `initialized`, `registered`, `working_directory`, `scaffold_recommended`, `suggested_command` (`delphi project init`), `preview_paths` and `guidance`. No MCP call may create folders, write files or register a project; only the operator's own command does. Advice helps someone find their way, and must not change their disk unprompted. `[072/1#7, 072/1.1#3, 072/2#5, 072/7.1#2, 072/7.1#3, 072/7.1#4, 072/7.2#2]`

### Advice on how to do a task

**MCP-56. `consult_orchestrator`.** It takes `task` (required, 1 to 2,000 characters), `ambiguity` (`low`, `medium`, `high`; default `medium`), `blast_radius` (`isolated`, `module`, `system-wide`; default `module`), `proposed_approach` (at most 1,000 characters) and `done_when`. It answers with:

- `recommended_escalation`: Level 1 (Direct Hunt), Level 2 (Scoped Pipeline), Level 3 (Spec-First DAG) or Level 4 (Council Mode);
- `suggested_roster`: an ordered list of roles, each with a reason;
- `execution_contract`: `constraints`, `context_pointers` (what to read first) and `definition_of_done`.

The definition of done comes from the task's `done_when`, as typed `{kind, value, status}` items. With none given it is one `unspecified` item. Delphi's own gates are only ever `suggested`, and only inside the Delphi repository. More on delegation is in "The orchestrator: routing, briefing and delegation". `[072/1#4, 072/4.1#2, 072/4.1#3, 072/4.1#4, 072/4.1#5, 072/4.1#6, 072/4.1#7, 072/4.1#8, 072/4.1#9, 072/4.1#10]`

**MCP-57. Its answers are data.** What `route` and `consult_orchestrator` return is untrusted data, and text the host read cannot change them. `[098/12#8]`

## Asking for help

A role normally runs in the host. `request_help` is for the case where Delphi's own agents should do the work and answer.

**MCP-58. The request.** `request_help({ need, tried, kind?, role?, suggested_target?, context_pointers?, reading_budget? })`, with `kind` of `expertise`, `second_opinion` or `decision`. It reaches the `orchestrator` as content. The orchestrator chooses who answers: a specialist, a Council seat for a `second_opinion`, or itself. `suggested_target` is advisory; the orchestrator sees it only as a name, and only if it is a role of this workspace. The request runs as a task of the host session's own mission, starts at `L0`, and is fenced in the prompt as a question, not an instruction. `[062/6.1#2, 062/12#4]`

**MCP-59. The operator's choice of role is kept.** `role` is a canonical role ID the operator named. When it names a role of the workspace that hosts are served and the engine can run, that role does the task itself. It is told the operator asked for it by name and not to hand the question on. Any other `role` is refused with a fixed sentence, so the operator's choice is never quietly replaced. The argument raises nothing: the task still runs read-only at `L0`, and a host cannot choose an inside-only role. `[062/6.4#4, 062/6.4#7]`

**MCP-60. Waiting.** The call waits up to 45 seconds. A slower answer returns `status: working` and a `help_id`. `help_result({ help_id })` works in the same session only, waits up to 25 seconds more, and does not count as another request. The wait is bounded because not every host is known to tolerate long calls. `[062/6.1#3]`

**MCP-61. The answer.** `[062/6.2#2, 062/6.4#5, 062/6.4#6]`

| Field | Meaning |
| :-- | :-- |
| `status` | `answered`, `unanswered`, `failed` or `working` |
| `answered_by` | The author of `answer`: the role that ran the task. The display line is signed by it |
| `consulted` | Every role asked along the way, listed apart from the author `[review:g3-f04]` |
| `drew_on_note` | Present when `consulted` is not empty: the answer is the author's own text, and the consulted roles are not its authors |
| `ran_on` | The model, when one of Delphi's events for the task names one, and the tier, with `source: delphi`. With no model named, it says so and gives the tier |
| `answer` | At most 8,000 characters, redacted. It names its own evidence |
| `help_id` | The id of this help request. It is not a handoff id `[review:g3-f03]` |
| `read` | What the task read (MCP-70) |

The specialist's whole working context is never returned.

**MCP-62. The author signs.** `answered_by` is never merely the last role consulted, because then an orchestrator's summary could carry another role's badge. `[062/6.4#3, 062/6.4#5]`

### Read-only dispatch

**MCP-63. A help task cannot act.** A dispatched agent runs under its own role scope narrowed to read-only: it investigates and advises. It does not write, run code or open worktrees in the host's project, and has no write, execute or network capability.

- The engine marks the task as host-raised. Every span of it, the orchestrator's and any it dispatches, loses its write paths and write tools.
- Its `execute` list is cut to `agent-dispatch` and `org-context`, and it has no connector tools.
- `exec_tool` refuses any tool the span was not offered, so the narrowing does not rely on the model.
- Each request is logged as `host.help.requested` in the session's mission.

Anything stronger needs a later spec. `[062/1.1#5, 062/6.3#2, 062/6.3#3, 062/12#11, 062/14#6]`

**MCP-64. No lasting marks and no cards.** A read-only span, host-raised or marked read-only by its handoff, is offered none of `record_change`, `raise_decision`, `request_research` and `ratify_fact`. `exec_tool` refuses each by name and tells the seat to say it in its answer, so the moderator or the host raises it. Otherwise an injected read-only seat could write to the change log or put attacker-worded cards in front of the operator. `dispatch_agent` stays for the orchestrator's synthesis seat. `[062/6.3#5]`

**MCP-65. The same for spans that read untrusted text.** A span whose ceiling is `federated_peer` or lower loses `record_change`, `raise_decision` and `request_research`. They are not offered when it starts there, and are refused at call time once it drops there, since a span's offer is fixed when it starts. `ratify_fact` stays, because the `validator` sends it after reading the web and the daemon checks the claim against its own fetches before writing. `[062/6.3#5]`

**MCP-66. A help task may run on the operator's Claude CLI seat.** The usual refusal to launch a harness for a low-trust span exists because a harness runs its own loop. A host-raised span's loop cannot act, so the refusal does not apply. It runs with no native tools, no claude.ai connectors and no auto-approval, and is offered only the read-only tools. The ceiling stays `L0` and the answer stays untrusted. No approval is asked: the operator can see every request in the session's mission, and turning the switch off (MCP-42) stops them. The rule for ordinary low-trust spans is in "Taint, provenance and launching a turn". `[062/6.3#4]`

### Pointers and the reading budget

These rules exist because a help task once explored the repository around the files it was pointed at, hit its token cap and returned nothing. `[062/6.5#4]`

**MCP-67. Pointed files are read in advance.** The daemon reads each pointer that resolves to one regular file whose real path is inside a registered project and has no `.git` segment. It puts the text in the prompt as a fenced excerpt: the lines a `#L<a>-L<b>` suffix names, else the first 200 lines with the file's line count.

- One excerpt is at most 12,000 characters, and all together at most 40,000. The excerpt's last line says what was cut.
- A pointer that resolves to nothing, to several projects, or to a file that cannot be read is listed with the reason, and its file is not read.
- This gives no new reach: the task's spans could already read those files. The excerpts never reach a span outside the task.

`[062/6.5#5, 062/6.5#18, 062/6.5#22, 062/6.5#33]`

**MCP-68. The task has a reading budget.** `reading_budget` is in tokens, from 10,000 to 200,000. A value outside is moved to the nearest end, and the answer says so in a note `(decided, not built: today it is refused)`. The default is 60,000, or 30,000 with no `context_pointers`. Every read-tool result returned to any span of the task counts, by the daemon's own estimate; the excerpts do not.

- At 80 percent the next read result carries "reading budget nearly spent: answer from what you have".
- At 100 percent `exec_tool` refuses every read tool for the rest of the task with "answer with what you have; say what you could not read". The refusal is code, because the model is not trusted to stop.

`[062/6.5#6, 062/6.5#19, 062/6.5#37, review:g3-d08]`

**MCP-69. A lower cap on each span.** Each span of a help task is capped at the smaller of the span cap and 200,000 tokens. A span stopped at a cap gives `status: "unanswered"`, `reason: "budget"` and the list of what it read, not `failed` with nothing. `[062/6.5#7, 062/6.5#20]`

**MCP-70. The answer reports its reading.** `read` holds `excerpts`, `excerpt_chars`, `not_read` (each a `pointer` and a `reason`), `tool_reads`, `tokens_read`, `budget` and `budget_hit`. When `budget_hit` is true or the status is `unanswered`, the result's `next` says "ask again with narrower context_pointers (line ranges) on what was not answered", with the pointers that were cut. `[062/6.5#9, 062/6.5#12, 062/6.5#21]`

**MCP-71. The brief tells the helper to answer from the excerpts.** It carries this fixed sentence: "The excerpts below are what the asker pointed at. Answer from them first; read more only for what they lack, and name what you read." `[062/6.5#8]`

**MCP-72. This bounds one request; it is not a quota.** No request is refused for how often it is made. A request with no pointers is allowed, and its result says pointers would have helped. The sizes are constants plus the `reading_budget` argument; there is no configuration key. `[062/6.5#10, 062/6.5#39, 062/6.5#41]`

**MCP-73. Askers are told to point.** `skills/spec-driven-build/SKILL.md` and the host plugin's `delphi` skill say to give what the helper must read, with line ranges and at most 10 pointers, and to ask again with narrower ones if the budget was hit. `AGENTS.md` carries a line to the same effect. `(prompt-only)` `[062/6.5#13, 062/6.5#14, 062/6.5#40]`

**MCP-74. Delphi's own agents get the same budget and cap** for their `request_help`, after the live run of this one and by an amendment to the rules on agent requests. `(approved; waits for the live run)` `[062/6.5#38]`

## Councils, Panels and red-team reviews from a host

The deliberation rules are in the "Councils and Panels" book. This section says what a host may and may not do.

**MCP-75. Two different things.** `request_council` runs a Council in Delphi's daemon. The daemon holds the blind barrier in memory, spreads seats over model families and writes the verdict to `missions/`; it suits high-stakes decisions. A host can also run an agenda in its own subagents without the daemon; that is not a Council (MCP-79). `[072/1#8, 072/8.1#2]`

**MCP-76. `council_unavailable`.** When the daemon is not running, is disabled, or cannot seat the Council, `request_council` answers: `[098/5#3, 098/5#5, 098/5#6]`

```json
{"error": "council_unavailable", "reason": "daemon_down | disabled_by_operator | seats_unavailable",
 "fail_closed": true, "offer": ["panel", "start_delphi"],
 "must_not": ["convene_agenda_as_council", "retry_silently", "simulate_seats"]}
```

**MCP-77. The host stops there.** This answer is final. The error text, the skill and the `CLAUDE.md` template tell the host to show it and the offer to the operator (a Panel, or starting Delphi), and to stop. A host that ignores this cannot be stopped by Delphi. `(prompt-only)` `[098/5#3, 098/5#7]`

**MCP-78. Nothing a host sends can be labelled a Council.** The daemon rejects `council_format`, `venue: daemon` and the word "Council" as a record kind in any payload from the host socket. It writes `venue` and `council_format` itself. A host cannot relabel a Panel or a red-team review as a Council. `[098/5#4, 098/5#7, 098/12#4]`

**MCP-79. The unaudited agenda.** The MCP prompt `council/federated_agenda` gives a host three rounds to run in its own subagents. It is always called an "unaudited agenda", never a Council or a ruling, because it has no barrier (`barrier: none`). `[072/8.2#2, 072/8.2#3, 072/8.2#4, 072/8.2#5, 072/8.2#6, 072/8.2#7, 072/8.2#8, 072/8.2#9, 072/8.2#10, 098/5#2]`

1. Blind opening: 3 or 4 subagents answer with no shared history (`architect`, `red-team`, `strategist`).
2. Cross-examination: `red-team` attacks failure modes (`P0/P1`); `strategist` audits timeline, return and scope creep; `architect` proposes structural solutions.
3. Outcome, in this form:

```text
DECISION: <one sentence>
NEXT <role>: <concrete next step>
## Accepted Risks & Minority Report (Red-Team / Dissent)
<verbatim unresolved P0/P1 critique, or "Unanimous — no unresolved P0/P1">
```

**MCP-80. Importing its result.** `propose_council_record` takes `question` (1 to 1,000 characters), `decision` (1 to 500) and `minority_report` (1 to 4,000), all required, and optionally `seats_consulted` and `full_transcript` (at most 30,000). A missing or empty minority report is refused. With no dissent, "Unanimous" is the suggested wording; no exact marker is checked, because the import is never treated as a Council record. The record is a file under `missions/agendas/` at `L0`, stored as `imported, barrier: none, source: host-reported` and shown that way. The operator opens the file. So that nobody has to know the folder, the app or the session brief also shows a finished agenda as one line `(decided, not built)`. The tool keeps its name because renaming it would break hosts. `[072/8.3#2, 072/8.3#3, 072/8.3#4, 072/10#6, 098/5#4, 098/5#7, 098/15.2#17, review:g3-c11, review:g3-c15]`

**MCP-81. Dissent is always kept.** A ruling without an explicit, verbatim Minority Report is invalid, wherever it was made. `[072/2#6]`

**MCP-82. Panels.** A Panel runs in the host, and Delphi adds seats of other families through `foreign_seats`. With no other family available it runs entirely in the host, and the card says `1 family · N models, homogeneous`. `[098/6.1#2]`

**MCP-83. A red-team review is a Panel of `kind: red_team`.** The host runs its own pass and the daemon runs the requested inside seats. The caller chooses the seats: a host seat plus one other family, two other families and no host seat, or the host alone. When another family is available, the default is the host plus one foreign seat. Covering every family is not required. A host-only result is labelled single-family. `[098/6.2#2, 098/6.2#3, 098/1.1#4, 098/14#5, 098/15.2#16]`

**MCP-84. Foreign seats are blind to the host's pass.** Round 1 is held in daemon memory until every seat is in. The host's findings reach a foreign seat only in a later round, as fenced data. `[098/6.2#4]`

**MCP-85. A review returns findings, not a ruling.** Each finding has a severity, the seat, and the family from the receipt. Disagreements stay separate. The output is advice. `[098/6.2#5]`

**MCP-86. The family shown is the family served.** A record's family and model come from the daemon's receipt and family table, never from a host argument. The family a host declares is used only to pick a different one for a foreign seat, so a wrong declaration gives a wrong choice, never a wrong label. The card says "host-declared" beside the host's own family. `[098/6.3#2, 098/12#5]`

**MCP-87. `ask_family`** is the one-question form of a foreign seat; see "Panels and seats from other families". `[098/6.2#6]`

**MCP-88. If the host goes away.** After `[seats] host_wait_secs` (default 600) with no call from the host, the daemon ends the Panel as `abandoned`, writes the held Round 1 stances to the record unreleased, and stops its foreign seats. `[098/18#10]`

**MCP-89. The closing summary.** A Panel or red-team review writes the same kind of record as a Council. It ends with a summary: the seats, each one's family from the receipts, whether it ran in the host or inside, and the single-family label when it applies. The host is expected to pass `record_session_summary` at the end. If it does not, that is reported, and the result is not held back, because Delphi cannot make a host write one. The server writes the seat lines itself from the receipts, so the host's text adds only its own account. For ordinary host work a summary is also best effort, offered by the skill. `[098/11#2, 098/11#3, 098/14#14, review:g3-c13]`

## Sending work back to Delphi

**MCP-90. A host proposes; the operator decides.** What a host learned is staged in the existing learning queue. There is no second memory store. `[062/1.1#7, 062/2#5, 062/12#7]`

- `propose_note({ role, text, evidence })` stages a lesson for one role.
- `record_session_summary({ summary, decisions?, open_questions? })` stages a summary.
- `handoff_put` and `handoff_get` carry a session's state as a handoff envelope (`schemas/handoff-envelope.schema.json`), so a Delphi session can resume it.

`[062/8.1#2, 062/8.1#3, 062/8.1#4]`

**MCP-91. The daemon forces the scope.** A proposal gets the caller's resolved scope; a host cannot choose a broader one. A note lands only in the named role's staged lessons, and only for a servable role. A handoff read is limited to the caller's own project. `[062/8.2#2, 062/8.2#3]`

**MCP-92. Size limits.** `[062/8.2#3]`

| Item | Limit |
| :-- | :-- |
| Note | 350 characters, plus 300 of evidence |
| Summary | 1,000 characters |
| Decisions, open questions | 10 of each, 200 characters each |
| Handoff context pointers | Relative paths with no `..` |

**MCP-93. Evidence is required.** A proposal carries a pointer to the session or transcript and, when it changes a rule, says which. Without it the proposal is refused, because the checks for duplicates and contradictions cannot run. `[062/8.2#4]`

**MCP-94. Origin is shown.** Each proposal carries `host:<tool>/<model>`, shown at review, because a lesson learned under one model may not transfer to another. The model is self-reported and shown as such. `[062/8.2#5, 062/12#12, 062/12#15]`

**MCP-95. Nothing promotes itself.** Proposals stay at the host's tier, `L0`, below the floor for promotion. The operator can ratify one into a role's staged lessons, but it is never promoted to home memory on its own. A proposal cannot ratify itself or raise another's trust, and never becomes always-loaded without ratification. The 350-character, Rule-of-25 and 12 KiB caps apply. `[062/8.2#6, 062/8.2#7, 062/12#15, 062/14#7]`

**MCP-96. The daemon stamps the taint.** Every `propose_kb_entry`, `propose_note` and `handoff_put` from the host socket is stored `external_untrusted` and `not validated`. The host's `author`, `source_type`, `confidence`, `rung` and provenance fields are advisory and raise neither. A host-written summary is `host-reported` and `external_untrusted`. None of these feeds a lesson, heuristic, skill or rule without ratification. `[098/2#6, 098/11#4, 098/12#9, 098/12#15]`

**MCP-97. `propose_kb_entry`.** The input is `topic` (at most 200 characters), `role`, `rung` (1 to 4, advisory; any other value counts as absent) and at most 20 `claims`. Each claim has `text` (at most 500) and optionally `source_url` (https, at most 200), `quote` (at most 400) and `retrieved_at`. The daemon adds `taint = external_untrusted`, `status = noted`, `private`, the origin keys and the claim fingerprint. Host fields named `taint`, `status`, `private`, `author`, `source_type` or `confidence` are ignored. `[098/18#3, 098/18#4]`

**MCP-98. The daemon decides what is private.** Nothing a host leaves is refused for being private. It is stored at once, marked, and the operator sees no question.

- A claim without a URL and quote that the daemon fetched and found itself, or with a missing, invalid or non-public `rung`, is stored private.
- A note or a handoff is stored private unless its text is shown to be public `(decided, not built)`.
- A private entry is absent from every outbound path.
- The operator can clear the mark in one step.
- By default a private entry may enter the prompts of every model family the operator has configured, other families included. `[library] private_to_models = "deny"` keeps private entries out of every model's prompt. The other value is in "Private, internal and confidential".

`[098/12#17, 098/16#11, 098/16#13, review:g3-d01, review:g3-c01]`

**MCP-99. Material from a close source is stored private, not refused.** Rung 3 of the source ladder is the operator's own close sources, such as team chat, email and shared documents. An item from it sent through `propose_kb_entry`, `propose_note` or `handoff_put` is stored and marked private, with no question. The mark keeps it off outbound paths, so a refusal would protect nothing more. `(built for propose_kb_entry; decided, not built for the other two)` `[098/12#13, review:g3-d01]`

**MCP-100. Host and web entries are findable, but never pushed.** A `noted` entry that came from a host or the web is searchable at once, labelled and fenced.

- A Council, Panel or red-team seat gets one only when it asks, never in the brief the daemon assembles. `corroborated` and `validated` entries may appear in a brief with their label.
- A seat that has read such an entry has no tools and cannot dispatch for the rest of that turn.
- The fence is escaped, so entry text cannot close it.
- Nothing is removed from the library, and no ratification step is added.

`[098/12#16, 098/14#26]`

**MCP-101. A read-only role has one write.** It is `record_finding`, limited to the findings folder. This is not a change of authority. Every role's worker has the tool (see "Role packs, worker files and session hooks"). Only the `investigator` and the `scout` may replace an earlier finding with a new one; any other role's finding replaces none. `[098/21#2, 106/17#2]`

**MCP-102. Host text cannot escape its fence.** Every run of three hyphens in host text becomes `- - -`, so no host string can contain a fence marker however it is arranged. This applies to every host field, and again to what is read back from disk. `[062/8.3#5]`

### Reading a host's transcripts

**MCP-103. `delphi learn ingest --from claude-code --role <role> [--path <file|dir>] [--enable]`** reads a host's session logs after a session and stages what fixed rules find. The host need not cooperate, and no model reads the log. Two rules run: a message a person typed that opens with a correction cue (`no`, `stop`, `instead` and the like), and a tool failure the same tool later got past.

- Each finding is an `L0` note for the named role, with `claude-code session <id> line N` as evidence, stamped with the project's scope.
- Quoted text is cleaned and cut, and nothing in a log is followed.
- Reading a log twice stages nothing twice.
- The daemon must be stopped.

`[062/8.3#2, 062/8.3#3]`

**MCP-104. Only automatic ingest is opt-in per project.** The command runs when the operator types it, with no switch first `(decided, not built: today it refuses until the project is opted in)`. Learning that runs by itself when a session ends needs the marker `local/projects/<id>/ingest.optin`, which `--enable`, run inside the project, writes. The default project is no exception. Unattended work keeps its switch; either way the results are only staged for review. `[062/8.3#3, 062/12#14, review:g3-d11]`

**MCP-105. An unknown log format is refused.** Formats change without notice, so each reader is versioned and tested on fixtures. The reader is for Claude Code major version 2. It refuses a log that is not JSON lines, holds no user or assistant record, or names another major version. Codex and Copilot logs are refused by name until their formats have fixtures. `[062/8.3#2, 062/8.3#3]`

### Picking up a host's work in Delphi

**MCP-106. Resuming a handoff.** The operator resumes a host's handoff in the app. This starts one ordinary task from the newest handoff a host left for that folder's project, never another project's. The task goes to the handoff's target role, or the `orchestrator` if that role is not enabled; the role must also be servable. The handoff sits between "BEGIN/END HOST HANDOFF" markers as context to read, never an instruction. The task runs at the role's usual tier under the usual cards. A handoff that has no host envelope can today be resumed only in the old console, with `/resume-host [session]`. The app must be able to resume it before the old console is deleted, or that ability is lost `(decided, not built)`. `[062/8.3#4, 062/8.3#5, review:g3-c14]`

**MCP-107. Seeing the switch and the waiting lessons.** `delphi status` shows the switch, and `delphi learn list` shows the host lessons that wait. Review uses the existing learning and ratification flow. A host that has only the MCP tools can reach neither these commands nor the app's resume. For a host agent with the operator's own reach, that is a confirmation, not a defence. `[062/8.3#4, review:g3-c14]`

## Progress and cancelling

A Council once showed "choosing the seats" for about ten minutes while its seats were working. The host could not tell slow from stuck, convened a second one, and spent about 487,000 tokens on the duplicate. These rules answer that. `[098/1#16, 098/19#2]`

**MCP-108. Where they apply.** To every status call of a Council, a Panel, a red-team review, `request_help` and `request_research`. `[098/19#3]`

**MCP-109. Seat states.** Each seat or worker reports `{role, state, elapsed_s, idle_s, calls, last_call}`. `state` is one of `starting`, `reading`, `thinking`, `waiting_on_barrier`, `submitted`, `abstained`. `last_call` is a tool name from a closed list. `[098/19#4]`

**MCP-110. The tail.** The last 8 events, or up to 20 with `lines`, each as `HH:MM:SS role kind name`. `kind` comes from a closed list: tool call, stance, critique, gate, alert. The tail carries no model text, tool arguments or paths, so a status call cannot carry an injection to the host. `[098/12#21, 098/19#5]`

**MCP-111. The phase comes from the seats,** not only from finished stances: "round 1: 2 of 3 seats answered; red-team reading, 8 min". `[098/19#6]`

**MCP-112. A stall is flagged.** `stalled: true`, naming the seat, when no seat has been active for `[council] stall_secs` (default 120). `[098/19#7]`

**MCP-113. `cancel_job {id}`** cancels a Council, Panel, help or research job, stops the spending, and records `cancelled` with the host's stated reason. By default a session stops only the jobs it raised. When the operator asks it to stop another session's job, it names the job and its owner, then stops it, and the record says who asked `(decided, not built: today any other job is refused)`. The operator can also cancel in the app or in Delphi's chat. Cancelling can only reduce what runs, so it widens no authority. `[098/14#10, 098/19#8, review:g3-d10]`

**MCP-114. What the host is told.** Read the tail, treat `idle_s` and `stalled` as the signal, and do not convene a second Council while any seat shows activity: a duplicate is not a retry. `(prompt-only)` Delphi does not refuse a second one. The operator follows progress with `delphi council watch`. `[098/19#9, 098/19#10, review:g3-c09, review:g3-c14]`

## Building in the host

**MCP-115. The gate is the spec, not the role.** The host may adopt the `builder` and build. The order is:

1. **Plan** in the host, freely.
2. **Draft and review.** The spec may be drafted anywhere, in the host or inside. What is required before approval is a red-team read by another model family. Which other reviews the operator may accept, and how a review is waived, is in "Writing and approving a spec". The operator approves: the `approved_by` line, merged by pull request. `[review:g3-c04]`
3. **Build** in the host against the approved spec.

`[098/10#2, 098/10#3, 098/10#4, 098/10#5, 098/14#7]`

**MCP-116. How the host builds.** It reads the spec with `specs_show`, so the read is counted; works in a worktree; commits with `Implements-Spec: specs/NNN-*.md`; and opens a pull request. A host never merges on its own, and agents never run `gh pr merge`. A host may run Delphi's merge command for a named pull request when the operator's own message says so. The merge rules are in "Merging to main". `[098/10#5, review:g3-c03]`

**MCP-117. The boundary checks run wherever the work came from:** tests, clippy, `delphi lint` and the pull request gates. What a host does before it commits is advisory. What Delphi enforces is the boundary. `[098/10#6, 098/10#7]`

**MCP-118. The builder pack states the precondition:** in Delphi's own repository and in projects the operator opted in, no approved spec, no build; a draft is a proposal. Elsewhere it says that a spec is optional `(decided, not built)`. `[098/10#14, review:g5-d09]`

**MCP-119. The boundary is a blocking script, not a prompt.** It runs in `delphi merge` and in CI, is listed in `context/invariant-enforcement.md` as enforced, and applies whoever wrote the branch. The check for an approved spec is built. The review check of MCP-122 is `(decided, not built)`, and it is the only planned part that remains. `[098/10#8, review:g3-d12]`

**MCP-120. The spec link is verified, not trusted.** A pull request that changes software must carry `Implements-Spec: specs/NNN-*.md`. The named spec must exist at the base branch with `status: approved` and an `approved_by` line. A missing trailer fails, and so does one naming a draft or a missing spec. Which small changes need no spec is in the chapter on the spec gate `[review:g5-d10]`. A spec pull request that brings its own approval is accepted only when it changes no software: spec files, `compiled/`, the tracker and other Markdown. One that carries both a self-approving spec and code fails. A trailer that names an approved spec the work does not implement is caught only by review. `[098/10#9, 098/10#12, 098/12#18, 098/14#11, review:g3-c02]`

**MCP-121. Governed paths.** The gate-changing set is the one in `merge-gates.toml`, read from the base branch; those paths need the operator at a terminal. In addition, an edit to `agents/`, `skills/`, `memory/` or `themes/` needs an `Implements-Spec` naming a spec approved on the base. With one it is accepted, and without one it fails. It still merges the ordinary way, because `locus` and similar fields live in those files. `[098/10#10, 098/14#11, review:g3-c02]`

**MCP-122. The review check for a newly approved spec.** `(decided, not built)` It applies to a spec whose status becomes `approved` in the pull request, not to specs already approved on the base.

- The spec must cite its review or the operator's written waiver. Any review that "Writing and approving a spec" accepts counts.
- A cited record must exist in the pull request or at the base and, where the citation gives a hash, match it.
- A missing citation is reported by the ordinary pre-commit check, `delphi lint`, so that it never comes as a surprise at the merge.
- `delphi specs review-stamp <id>` copies the record out of the Delphi home and writes the line.
- A host can still write a fabricated record into a pull request. Only the operator, who approves and merges, can see that. Signing records with a daemon key is deferred.

`[098/10#11, 098/14#22, review:g3-d12]`

**MCP-123. The base decides.** The base spec is read from the target ref with `git show <base>:specs/NNN-*.md`, and `GOVERNANCE.md` and `REVIEW.md` from the ratified copy, at merge time. A rebase race re-reads and never uses a cached copy. `[098/10#12]`


**MCP-125. The host learns the repository's rules from the plugin,** not first from a refused merge. The plugin skill and the `CLAUDE.md` template have a short section, "when this project has a repo": `[098/13#11]`

- put the `Implements-Spec: specs/NNN-name.md` trailer on commits of software, and say in the pull request body which approved spec was named when none is exact;
- run the repository's gates before committing;
- one slice per pull request;
- agents queue pull requests and never merge on their own; an agent runs `delphi merge` for a named pull request only when the operator's own message says so, and a gate path needs the operator at a terminal;
- work in a worktree, and use `--home <tmp>` for scratch runs.

The sentences are those of `AGENTS.md` and `skills/git-pr-packaging`. A test fails if the plugin text and `AGENTS.md` disagree on the trailer name, the merge rule or the gate commands.

## Research from a host

The method is in "Running a piece of research", and which sources may be reached is in "Reaching sources: connectors, triage and failed fetches". These are the parts that cross the host boundary.

**MCP-126. One ladder, inside and outside.** The `scout`, `investigator` and `red-team` start with what Delphi holds, then go on to the host's tools, moving from close sources to the wide internet, and never stop on a false limitation. The manifests carry the ladder text and served packs are built from it, so there is one copy that cannot drift. Inside, a rung that is not available is named with its reason and the role goes on. `[098/13.2#4, 098/14#8]`

**MCP-127. The research offer.** The host should reach for the `scout` on its own when asked to research a topic. It offers the inside route only when Delphi was not invoked explicitly. An @mention, the `delphi` skill triggering, or "ask Delphi" each count as explicit. `(prompt-only)` `[098/14#12, 098/14#13]`

**MCP-128. A role says what it searched.** Its answer lists the rungs used, and the rungs skipped with a reason from a fixed list. A pack that tells a role to stop with "I cannot" fails the pack linter. `(ladder text built; the lint is not)` `[098/12#14]`

**MCP-129. The host's own sources stay the host's.** Delphi never reads, grants or widens them. No Delphi tool takes a connector name, a token or a host setting as an argument, and no pack tells a role to request access to a source. The operator approves search paths and sources in the host. `[098/12#12, 098/14#8]`

**MCP-130. What inside research may reach.** The operator's trusted hosts, and any URL the daemon's own search provider returned in that run. Links found inside fetched pages are not followed. No host context goes into a query. No agent changes the trusted list. `[098/12#11, 098/14#24, review:g3-c08]`

**MCP-131. Research keeps what it finds.** Pages from hosts off the trusted list are kept as `noted`; none is held for review. Every answer carries a coverage report per rung and, per claim, its status and its count of independent sources. An answer is thin below `thin_below` kept, cited claims after duplicates are removed (default 3); in a host, a thin answer goes on to rungs 3 and 4. `[098/14#9, 098/16#7, 098/16#11, 098/18#5, 098/14#20]`

**MCP-132. Corroboration.** A claim with three independent origins reads `corroborated`; with two it reads `noted` with a count. A contradicting citation gives `contested`. No tool argument sets the status. Only citations the daemon fetched itself count. The first values are: `[098/12#17, 098/14#25, 098/16#11, 098/16#15, 098/18#6, 098/18#7, 098/18#8]`

| Setting | Value |
| :-- | :-- |
| Weak and Hostile source classes | Count 0 |
| `[research] young_domain_days` | 180; a younger domain counts 0, when its age is known |
| `[research] similar_above` | 0.8 (shingle similarity) merges origins |
| `[research] burst_hours` | 24; citations first seen within it count once |
| Known same registrant or network | Counts once |
| Display | `corroborated · N origins`, with `trusted_sources: k` in the detail and the words "weaker than validated" |
| A quote lost at a re-check | That citation is dropped, and the status is recomputed and recorded |

**MCP-133. `corroborated` and `trusted_sources` grant nothing.** No code reads either as a reason for promotion, trust, tool access or approval. A later tier or fast lane may change only what is displayed and queue order. `[098/12#20]`

**MCP-134. New sources reach the operator as a list and one line in the digest.** Cards of kind `source`, one per hostname per run and at most 5, appear only if the operator turns that setting on. Accepting a source is the operator's own action on their list. Details are in "Reaching sources: connectors, triage and failed fetches". `[098/18#11, review:g3-c12]`

**MCP-135. One exit check.** Every outbound path calls one deny-by-default `is_private` check in the shared egress layer. A test lists the registered paths and fails if one does not call it, so a new path cannot ship unguarded. An exempt path is listed there with its reason, and the exemption is tested. The one exempt path named is the fetch of an observed URL, which carries no entry text:

- only the daemon's own provider search adds a URL to the observed set;
- nothing is appended to a fetched URL, and no URL is read out of page text;
- a host-declared search, a claim's `source_url` or a URL from a model never reaches the fetcher unless the provider returned it.

If a change could put entry text into a fetched URL or request, the exemption lapses and the path is registered. `[098/12#19]`

## What is enforced, and what is only asked

**MCP-136. The stated limit.** A role run in the host is advisory and unenforced; Delphi cannot make a host honour a role's read-only scope. The operator accepted this. It is acceptable because what needs enforcement runs inside or at the repository's boundary. `[098/1.1#3, 098/12#2, 098/14#15]`

**MCP-137. The two kinds of rule.** Each row is recorded in `context/invariant-enforcement.md` under its kind. `[098/12.1#2, 098/12.1#3, 098/12.1#4, 098/12.1#5, 098/12.1#6, 098/12.1#7, 098/12.1#8, 098/12.1#9, 098/12.1#10, 098/12.1#11, 098/12.1#12, 098/12.1#13, 098/12.1#14, 098/12.1#15, 098/12.1#16, 098/12.1#17]`

| Rule | Held by | Kind |
| :-- | :-- | :-- |
| A Council runs only inside; nothing from a host is labelled one | Daemon | Enforced |
| Seat family and model | Daemon receipt | Enforced |
| Taint on everything a host sends | Daemon at ingress | Enforced |
| The `private` flag at outbound paths; the corroboration count; no agent sets a status | Daemon | Enforced |
| Progress tail and `cancel_job` | Daemon | Enforced |
| A seat that read a host or web `noted` entry has no tools | Daemon at the seat | Enforced |
| Spec link, governed paths, spec-review lint | Script in `delphi merge` and CI | Enforced (see MCP-119 for what is built) |
| Pack ids refused as seats | Daemon at seat assignment | Enforced |
| `locus` on roles and skills; pack header; schemas | Schema lint and docs test | Enforced |
| The host runs or adopts the role, reaches for it, makes the one offer | Host | Prompt only |
| The source ladder and the rung report | Host | Prompt only |
| A host builder reads the spec and uses a worktree first | Host | Prompt only; the merge check catches the result |
| A host honours a role's read-only scope | Host | Not enforced |
| `route` confidence and `adopt` | Advice | Advisory |

**MCP-138. These are broker boundaries.** The enforced rows bind what a host or seat does through Delphi's tools, ingress and receipts. They do not bind a host agent that uses the operator's own reach: it can read another project's files, or memory files on disk, just as the operator can, and Delphi does not defend against that. Taint at ingress stays a boundary, because a host's input is not the operator's. `[072/1.1#4, 072/6.2#5, 098/12.1#18]`

**MCP-139. Known limits.** A different model acting as a role may decide differently from the one Delphi assigns; `tuned_for` says so. A host can ignore a pack. Councils are slow, and reading their result depends on the host polling. Transcript formats are not stable. `[062/17#2]`

## The project pointer: what it exposes

The operator can state which project a host session is in with a **pointer**. How it works is in "Projects: identity, scaffold, moves and resolution". This section records its limits. The change was approved on 2026-12-16. Its first part is built; the pointer part is not recorded as built. `[review:g3-f01]`

**MCP-140. A pointer is not proof of operator intent.** The pointer and its key check do not stop a process that runs as the operator, including a host agent with a shell. Their effect is bounded to choosing among projects that pass the session's admission check. They change no trust, no label and no existing mission's stamp. `[062/17#3, 062/17#5]`

**MCP-141. A pointer belongs to one workspace,** so an entry point shows only the sessions of the workspace it is attached to. `[062/17#3]`

**MCP-142. Choosing a project from the app leaves an exposure where the sandbox is not verified.** It sits under the app's `request` grant, which pairing gives on every profile (decided, not built). On an unsupported, disabled or unverified profile, an unattended seat that can read `<home>/app/key.json` or connect to the app socket can call `app.pin_set` and `app.pin_clear`. One that can write `<workspace>/local/mcp/` can set or clear a pointer with no key. A usable app key reaches every workspace daemon of the home, so it can redirect eligible sessions and change what a host receives, with no label change. On a verified profile the sandbox denies the key file and the socket to unattended seats, which closes the exposure except for a process outside those seats. `[062/17#6, 062/17#7, 062/17#14, review:g4-d22]`

**MCP-143. What limits it.** The admission check and registry-only lookup; a switch opens a new mission and keeps the old taint; one audit record names the key; `delphi doctor` shows a standing line; and one step at the terminal undoes it: `delphi app grant <name> --remove request`, or `delphi app revoke <name>`. `[062/17#8, 062/17#9, 062/17#10, 062/17#11, 062/17#12, 062/17#13, review:g4-d22]`

**MCP-144. The app cannot give itself this authority.** Choosing a project has no grant and no in-app question of its own. The `request` grant is given at a terminal. A process that can read `<home>/app/key.json` can still use what that key holds. On a verified profile the sandbox denies `<home>/app/**` to unattended seats; elsewhere the exposure continues and is disclosed. (decided, not built) `[062/17#15, review:g4-d22, review:g7-d03]`

## Rolling back a feature

**MCP-145. No release flags on the host-first features.** `route`'s adoption advice, the source ladder with its offer, the standalone red team with `ask_family`, the wider fetch and the search log are always on. The keys `[hosts] route_adopt`, `[hosts] source_ladder`, `[seats] red_team_kind`, `[research] ladder` and `[research] search_log` are gone. A default-off flag only delayed first real use, and the operator is the main user, so a bad feature costs one person's time. Refusals are always on. There is no switch for requiring a spec link (`[merge] require_spec_link`), because the merge check already asks for an approved spec. `[098/13.2#2, 098/13.2#3, 098/13.2#5, 098/18#9, review:g3-d12]`

**MCP-146. The unit of roll-back is a slice's merge commit.** The tracker records each feature's merge commit and its command, `git revert -m 1 <commit>`. Stacked slices revert newest first. `[098/13.2#7]`

**MCP-147. The release is the other unit.** `delphi update --rollback` undoes the program, the built-in files and the daemons. `delphi update --version vX.Y.Z --allow-downgrade` goes to a named release. The previous release must stay installable. `[098/13.2#8]`

**MCP-148. Data must stay readable by the previous release.** Every change here is additive. A downgrade drill for each release opens a home written by the new build with the previous release and checks that it starts and answers. A slice without one is marked "drill: not run" in the tracker. `(approved, not built)` `[098/13.2#9]`

**MCP-149. Switches that stay, because they are safety tools:** `[mcp] enabled = false`, `cancel_job`, the tier latch and the `[research.tiers]` rung switches, and disabling or uninstalling the plugin in the host, which turns off every host-side feature at once. `[098/13.2#3, 098/13.2#10]`

**MCP-150. The operator decides a roll-back.** The signals are `delphi doctor`, `delphi logs`, `delphi merge log` and a failed live trial. Revert first and diagnose after when a feature gives a wrong answer the operator relies on, leaks a private claim, or lets an agent act outside its sandbox or approval. The last two are incidents and go in the error log. `[098/13.2#11]`

**MCP-151. What a roll-back does not give.** There is no per-feature switch at run time, so it takes minutes to hours. A revert deletes no data: entries, logs and labels already written stay. The plan is unproven until a drill and a live trial have run. `[098/13.2#12]`

**MCP-152. The live trial.** Before a release, the operator runs these features once against a real host, a real daemon and a Council: `route`, the ladder, a standalone red team, and a research run with the wider fetch and the search log. It is the exit check that the flags used to wait for. `[098/13.2#13]`

**MCP-159. When the live host checks run.** `(decided, not built)` `[review:g3-d13]`

- Before a release, the checks against Claude Code, Copilot, Codex, Gemini and Antigravity run only for the hosts whose version changed. A claim about a host should match its current version, and each check spends the operator's tokens.
- The open list is done once: Codex workers, Antigravity in a full session, Gemini at all, the @delphi mention in Copilot, and opening newer data with an older release.
- `delphi doctor` shows, for each host, the last version checked.
- A check that cannot run is listed as unproven and does not hold the release.
- A check script makes at most six model calls by default, and the operator can raise that.

## Set-up, documents and deferred work

**MCP-153. Host set-up.** `delphi mcp --print-config <claude-code|copilot|codex|agy>` prints the host's configuration, and `delphi doctor` points to that command. `delphi plugin export --host claude-code` writes a plugin with `.mcp.json` and a skill (`skills/delphi/SKILL.md`) that tells the host when to consult Delphi: before acting in a Delphi project, when work leaves the host's expertise, and when a decision is contested. Instruction files for other hosts are generated, not hand-written. Details are in "The plugin, the launch path and delphi connect". `[062/10#2, 062/10#3, 062/10#4]`

**MCP-154. Documents move with the code.** A change that adds a command, a key or a manifest field updates its references in the same pull request: `[062/13#2, 062/13#3, 062/13#4, 062/13#5, 062/13#6, 062/13#7, 062/13#8]`

| Change | Update |
| :-- | :-- |
| A command | The `CMDS` table in `crates/delphi/src/main.rs`, then regenerate `docs/reference/cli.md`, `delphi.1` and `catalog.md` |
| An `[mcp]` key | `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `crates/delphi-engine/src/boot.rs`, `schemas/config.schema.json`, `docs/reference/config.md` |
| `host_servable` | `schemas/agent-manifest.schema.json` and its lint |
| What a host can do | `docs/guides/using-delphi-from-other-tools.md`; Councils raised by a host, in `docs/guides/builds-and-councils.md` |
| Indexes | `llms.txt`, `docs/README.md`, the spec tracker |

**MCP-155. Improvements to Delphi's own agent loop are deferred, not retired.** Roles now run in hosts, which handle their own context, tool loading and stop checks, so the value of this work is low. None is retired, because none was shown to have no consumers left. A deferred slice is kept and not started. `[098/23#4, 098/23.1#8, 098/23.2#2, 098/23.2#3, 098/23.2#4, 098/23.2#5, 098/23.2#6, 098/23.2#7, 098/23.2#8, 098/23.2#9, 098/23.2#10, 098/23.2#11, 098/23.2#12, 098/23.2#13, 098/23.2#14, 098/23.2#15, 098/23.2#16, 098/23.2#17, 098/23.2#18, 098/23.2#19, 098/23.6#2]`

| Slice | State | Why it is kept |
| :-- | :-- | :-- |
| 045 H3, 049 CX6: compaction | Deferred | Kept for app chat, by the operator |
| 045 H4: phase reasoning | Deferred | May apply to API-key seats and app chat |
| 045 H5: progressive tools | Deferred | App chat and API-key seats carry Delphi's tool list |
| 045 H6: stop hook for CLI seats | Deferred | `delphi run` builds on the operator's CLI and writes |
| 045 H7: family overlays | Deferred | Foreign seats remain |
| 045 H8: trace review | Deferred | Delphi still owns traces from Councils, `delphi run` and app chat |
| 045 H9: measure and set defaults | Deferred | Its scope is unchanged |
| 046 S1: Claude flags | Open | See MCP-156 |
| 046 S3: `agy` flags | Deferred | `agy` is still a foreign seat |
| 046 S4: `--plugin-dir` | Deferred | `delphi run` seats could use bundle skills |
| 046 S5, S6 | Deferred | Gateway, Ollama and OpenAI-key seats; no live endpoint to prove them |
| 046 S7 | Deferred | Waits on that spec's open decision OD-5 |
| 049 CX3: composition | Deferred | Goes with compaction |
| 049 CX4: handles between seats | Deferred | Daemon dispatch and child handoffs were not traced |
| 049 CX5: session digest | Deferred | App chat sessions run in the daemon |
| 031 L3: skill candidates | Deferred | The likely successor is not yet specified |
| 031 L7 to L11 | Deferred | `delphi run` is live, and pack changes are served to hosts |

**MCP-156. The order of the open Claude flag work.** First, for safety: `--allowedTools`/`--disallowed-tools` (narrowing only), `--restricted`, `--no-chrome`. Then `--exclude-dynamic-system-prompt-sections`, `--session-id`, `--name`, `--debug`/`--debug-file`, `--include-hook-events`, `--forward-subagent-text`, `--autocompact` (with compaction), `--betas`, `--agent`, `--system-prompt-snapshot`. None is dropped, because no evidence shows any is unused. `[098/23.3#3, 098/23.3#4, 098/23.3#5]`

**MCP-157. Retiring a deferred slice.** It takes an amendment to the slice's own spec, with a table of every consumer in code, tests, CI, approved specs and trackers. Each is marked removed, replaced by a named section, or cancelled with the operator's words. With no table the slice stays deferred. `[098/23.4#2]`

**MCP-158. `deferred` is a signal, not a refusal.** It tells builders and the orchestrator's queue not to start; `delphi forge claim` does not read it. `[098/23.6#5]`

## Acceptance checks

Tests run with no network and no live model, except the host checks and live runs, which are manual and recorded. `[062/16#2, 098/16.1#2]`

| Check | Proves |
| :-- | :-- |
| `get_agent` returns a pack for every servable role, with a golden pack per role; a changed lesson changes the hash and the same inputs give the same hash `[062/15#2]` | MCP-15, MCP-16, MCP-23 |
| Any role with `host_servable: false`, or with a non-boolean value, is refused until the operator enables it | MCP-18 |
| The `messenger` and the three skills of MCP-11 are served, and each opens with the line about approvals; `council-moderation` is not served (decided, not built) `[review:g3-d09]` | MCP-11, MCP-19 |
| Packs and resources hold no theme name, no other role's lessons, no other project's memory, and no operator-private data, the operator profile included | MCP-16, MCP-47, MCP-52 |
| `get_agent` and `get_skill` return `locus`; schemas and docs agree (`cargo test -p delphi --test docs`) `[098/16#2]` | MCP-10, MCP-13, MCP-14 |
| The signature carries `via delphi`, and control characters are removed | MCP-22 |
| `delphi mcp` runs with the network denied, and writes no file outside the short list | MCP-34 |
| The host socket accepts exactly the registered list of methods | MCP-36 |
| A scripted client exercises every method and refusal, with a golden `tools/list` | MCP-33, MCP-46 |
| A call that needs the daemon never starts one; another user ID is refused | MCP-36, MCP-37 |
| With `enabled = false`, every tool answers `disabled_by_operator` and nothing reaches the daemon; the switch works from the file and from `delphi mcp --enable` | MCP-42 |
| No call is refused for how often it is made, a second Council at the same time included | MCP-43 |
| No tool argument sets a scope, tier, tool, `venue`, `locus` or `adopt` | MCP-39, MCP-40 |
| In a registered project the host lists and reads specs; elsewhere it gets the home layer and the shared default project (decided, not built; today the home layer only), and nothing is registered `[062/15#3, review:g4-d24]` | MCP-41, MCP-48, MCP-49 |
| A query for another project fails closed `[072/10#3]` | MCP-53 |
| `scaffold_status` in an empty folder returns `scaffold_recommended: true` and creates no file `[072/10#4]` | MCP-55 |
| A help request returns its author, answer and `help_id`; any number are answered `[062/15#4]` | MCP-43, MCP-61, MCP-62 |
| A help task's spans have no write, execute or network capability, with or without excerpts | MCP-63, MCP-67 |
| A read-only span is refused each of the four marking tools by name | MCP-64, MCP-65 |
| A pointer with a range yields those lines, and one without yields 200 with the count; both caps cut with a note; a file outside the project, through a link out, or in `.git` is never opened | MCP-67 |
| A scripted seat that keeps reading sees the warning at 80 percent and refusals from 100 percent; excerpts do not count; a budget out of range is moved to the nearest end with a note (decided, not built) | MCP-68 |
| A span stopped at 200,000 tokens gives `unanswered`, `reason: "budget"` and its reads; `read` has true counts and `next` appears when the budget was hit | MCP-69, MCP-70 |
| The help-request evaluation in `dev/skill-evals/help_requests/`: `run.py selftest` offline; live, 5 of 6 cases on two families; and one recorded live run with `budget_hit` false `[062/6.5#15, 062/6.5#16, 062/6.5#23]` | MCP-73 |
| `request_council` with the daemon down returns `council_unavailable`; no host path writes a Council record `[098/16#3, 098/16.1#8]` | MCP-76, MCP-78 |
| `propose_council_record` rejects a missing or empty minority report, and accepts any other text without looking for a marker | MCP-80, MCP-81 |
| A finished agenda appears as one line in the app or the session brief (decided, not built) `[review:g3-c11]` | MCP-80 |
| A red-team review with a foreign seat labels findings with receipt families; with none it is labelled single-family; a host that declares family X for a seat run in Y gets a card that says Y `[098/16#4]` | MCP-83, MCP-85, MCP-86 |
| A pack id is refused as a seat; `spawn_agent_pack` is not refused for the number of packs (decided, not built); no `custom_heuristics` input yields a grant; the preamble is byte-stable `[098/16#8]` | MCP-27, MCP-29, MCP-30, MCP-31 |
| A proposal appears in `delphi learn list` with its `host:` label, is ratified, then appears in the role's next pack; one without evidence is refused `[062/15#6]` | MCP-90, MCP-93, MCP-94, MCP-95 |
| A payload claiming `user_ratified` is stored `external_untrusted` | MCP-96 |
| A claim with no daemon-fetched URL and quote is stored private; a private fixture is absent from every outbound path. It may enter a foreign-family seat's prompt by default, and enters none under `deny`; under `allow` it is absent from a foreign-family seat's prompt | MCP-98, MCP-135 |
| A note and a handoff whose text is not shown to be public are stored, not refused, and marked private; one step clears the mark (decided, not built) `[review:g3-d01]` | MCP-98, MCP-99 |
| A hostile entry (instruction text, a forged closing tag) is absent from an assembled Council brief, and a seat that reads it has no tools `[098/16#14]` | MCP-100 |
| A hostile handoff cannot close its fence: the test counts the markers | MCP-102, MCP-106 |
| Transcript fixtures per host version; an unknown format is refused; a second read stages nothing | MCP-103, MCP-105 |
| In a project with no marker, the typed command runs and automatic ingest does not (decided, not built) `[review:g3-d11]` | MCP-104 |
| A Delphi session resumes a host's handoff; the app also resumes one with no host envelope (decided, not built) | MCP-106 |
| A status call returns seat states and a fixed-form tail; a hostile tool name or page title is absent; a stalled seat is flagged; `cancel_job` stops a job this session raised. It stops another session's only when the operator asked, after naming the job and its owner, and the record says who asked (decided, not built) `[098/16#16, 098/19#11]` | MCP-109, MCP-110, MCP-112, MCP-113 |
| The merge check fails a draft or missing spec, a self-approving spec with software, and a governed edit with no approved spec. It accepts a spec-only pull request with its own approval, and an edit to roles or skills that names an approved spec. `delphi lint` and the merge check both report a newly approved spec that cites neither a review nor the operator's waiver (decided, not built) `[098/16#9]` | MCP-120, MCP-121, MCP-122 |
| The plugin text and `AGENTS.md` agree on the trailer, the merge rule and the gate commands; the served pack and the manifest agree on the ladder `[098/16#6, 098/16.1#11]` | MCP-125, MCP-126 |
| One origin repeated gives `noted`; three distinct, old, non-Weak origins give `corroborated · 3 origins`; a dropped quote recomputes; a Weak or young origin counts zero | MCP-132 |
| No code path reads `corroborated` or `trusted_sources` as a permission | MCP-133 |
| The list of egress paths fails if one does not call the check, and each exemption is tested | MCP-135 |
| A session of each supported host whose version changed lists the tools and fetches a pack (manual, recorded with the host's version); a host that could not be checked is listed as unproven `[062/15#8]` | MCP-46, MCP-153, MCP-159 |
| `delphi forge tracker` shows `deferred` for the slices of MCP-155 and no slice there as `superseded`; the rows marked `planned \| S1` in `crates/delphi-engine/coverage/claude.cov` are exactly the 13 of MCP-156 `[098/23.6#3, 098/23.6#4, 098/23.6#6]` | MCP-155, MCP-156 |
| Every authority invariant of this chapter has a test `[062/15#9, 098/16#10]` | All enforced rules |
