---
id: rewrite-roles-and-manifests
title: "Roles, manifests and the registry"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, agents]
---

# Roles, manifests and the registry

A **role** is one member of Delphi's team: the orchestrator, the builder, the red-team and so on. This chapter says how a role is defined, what limits it, who is in the team, and how an organisation adds specialists of its own.

Six parts fit together:

- A **manifest** (`AGENT.md`) defines a role: its id, its instructions, what it may read, write and execute, and which skills it may use.
- A **skill** (`SKILL.md`) is a package of instructions for one kind of work. A role loads it only when it needs it.
- The **path guard** is the daemon code that checks every file a role's tools touch against the manifest.
- The **fleet** is all the roles together: the canonical roles that ship with Delphi, and the agents that bundles add.
- The **registry** is the list of agents that bundles supply. It is kept outside the prompt so that it can grow.
- A **role extension** lets a bundle teach an existing role more, without giving it more authority.

Operators read this chapter to learn what a role can do. Builders read it to add a role, a skill or an extension. A **span** below means one run of one role on one task. **Taint** is the daemon's mark of how far the text a span has read can be trusted, from $L_0$ (outside, untrusted) upwards; see "Taint, provenance and launching a turn".

## 1. The role manifest

**ROLE-1.** Roles are defined in Markdown files with YAML frontmatter, not in program code. Prompts and permissions written into source code would break `GOVERNANCE.md` §1.2, and the orchestrator and the operator could not inspect, audit or extend them through files that Git tracks. Markdown keeps them readable, and the frontmatter can still be checked strictly against a schema when it is loaded. [001/1.3#2, 001/1.3#3]

**ROLE-2.** Each role has one manifest, `agents/<role>/AGENT.md`. Its frontmatter holds these fields: [001/2.1#2, review:g2-f16, review:g2-f17]

| Field | Meaning |
| :-- | :-- |
| `id` | The canonical role id. Never a theme name. |
| `title` | The canonical title. Display names come from the theme pack. |
| `role` | A summary of what the role does. |
| `dispatch_when` | A few words that say when to give this role work, such as "Route work, scale models". |
| `persona_core` | The role's own voice clause. It is described in "Names, badges, headers and personas". |
| `cognitive_profile` | `deep-reasoning`, `code-craft`, `high-context-discovery` or `fast-triage`. |
| `default_tier` | The model tier the role starts from: `fast`, `workhorse` or `frontier`. |
| `default_access_scope.read` | Logical globs the role may read, such as `["*"]`. Files internal to the daemon are never readable (ROLE-11). |
| `default_access_scope.write` | Logical globs the role may write, such as `["missions/**"]`. `@worktree/**` is the task's worktree. Give the least privilege (`GOVERNANCE.md` §5.1). |
| `default_access_scope.execute` | Named capabilities, such as `agent-dispatch`. Most of these names are labels only: listing one gives a role nothing unless the daemon reads it. The generated `docs/reference/execute-names.md` says what grants each name. |
| `authorized_skills` | The whitelist of skills (`skills/<name>/`) this role may invoke. |
| `memory_scope` | The role's private episodic memory path, `memory/agents/<id>/`. It is isolated from other roles. |
| `max_turn_budget` | A hard limit on the number of turns, for example 25. It stops a role repeating the same step (failure mode FM-1.3). |

**ROLE-3.** The body of an `AGENT.md` may not exceed **500 lines** (under 2,500 tokens), so that role instructions never crowd out the context of the task. [001/2.2#17]

**ROLE-4.** Rich domain knowledge is kept out of the manifest, so that the system prompt keeps a fixed size. Knowledge lives in `context/reference/` and is reached by retrieval. Ways of thinking and analysing live in skills and in deterministic tools. [063/1#5, 067/2#5]

**ROLE-5.** Display names, epithets and theme personas are defined only in theme packs, never in manifests, specs or stored artifacts. See "Names, badges, headers and personas". [067/3#2]

## 2. What a role may read, write and execute

**ROLE-6.** Before a file write or tool call that an agent asks for, `delphi-core` checks the target path against `default_access_scope.write` and, for the execute names that the daemon reads, the tool against `default_access_scope.execute`. A violation aborts the call at once and returns a structured permission error to the agent. [001/2.2#2, review:g2-f17]

**ROLE-7.** Manifests hold only **logical paths**. Physical paths never appear in them. For each request the daemon does three things in order: [001/2.2#3]

1. It matches the request against the logical globs.
2. It maps the request to exactly one zone root, using the tables below.
3. It resolves the path inside that root.

| Logical path | Zone root | Agent access | Source |
| :-- | :-- | :-- | :-- |
| `missions/**` | `local/missions/` | per manifest | [001/2.2#5] |
| `memory/agents/<self>/**` | `local/memory/agents/<self>/` | own role only | [001/2.2#6] |
| `context/**`, `specs/**`, `REVIEW.md`, `agents/custom/**`, `skills/custom/**` | `team/` | per manifest | [001/2.2#7] |
| `GOVERNANCE.md`, `SPEC.md`, `agents/<id>/**`, `skills/<builtin>/**` | `core/` if customised, else `base/` | read-only | [001/2.2#8] |
| `@worktree/**` | `worktrees/<task-id>/` | per manifest (builder, writer) | [001/2.2#9] |
| `@project/<name>/**` | the registered project repository (`projects` in `config.toml`) | read-only for every role | [001/6B#2] |

Bundles add `@bundle/` paths; see "Org bundles: format, trust and use".

**ROLE-8.** A project repository is never writable through `@project/`. Code changes happen only in `@worktree/**`. This lets a role read the project before a worktree exists. The path rules of ROLE-10 apply here too. A file read this way takes its trust tier from where it came from: files in the base commit are $L_4$, and files under `untrusted_paths` are $L_0$. [001/6B#2]

**ROLE-9.** Files that hold always-loaded rules have one zone each. No agent may write any of them. They change only through ratified proposals. [001/6B#2]

| File | Rule ids | Zone |
| :-- | :-- | :-- |
| `context/heuristics.md` (release) | `[H-…]` | `base/`, read-only |
| `context/team-heuristics.md` | `[T-…]` | `team/` |
| workspace `heuristics.md` | `[W-…]` | `local/` |

**ROLE-10.** When it resolves a path, the guard: [001/2.2#10]

- rejects `..` and absolute paths;
- normalises every component to Unicode NFC, because APFS treats different normal forms as the same name;
- compares names without regard to case on filesystems that ignore case;
- opens each component with `openat` and `O_NOFOLLOW`;
- rejects any target with `st_nlink > 1`, and any target whose `(st_dev, st_ino)` matches a protected file. `O_NOFOLLOW` stops only symlinks. Hard links are regular files and would otherwise pass.

**ROLE-11.** Some paths are closed to every agent, whatever its globs say.

| Closed for | Paths | Source |
| :-- | :-- | :-- |
| Writing | Any path segment named `.git`, at any depth, file or directory. In a linked worktree `.git` is a file, and rewriting it would redirect the daemon's own Git calls. | [001/2.2#11] |
| Writing | The daemon's internals: `run/`, `state.db*`, `config.toml`, `base/`, `local/ratified*`, `local/proposals/`, `local/provenance*`; and `missions/**/events.jsonl` | [001/2.2#11] |
| Reading | `missions/**/events.jsonl`, `run/`, `state.db*` (it indexes every role's private memory), `local/proposals/`, `local/ratified*`, and other roles' `memory/agents/<other>/**` | [001/2.2#12] |
| Reading and writing | `$DELPHI_HOME/operator/**` | [001/6A#2] |

**ROLE-12.** In `read: ["*"]`, `*` means every logical path except those closed for reading in ROLE-11. An agent sees another agent's work only through committed Markdown artifacts and the pointers in a handoff. [001/2.2#12]

**ROLE-13.** The operator's memory, heuristics, profile and overrides reach agents only through the frozen snapshot (see "Agent memory"), and change only through ratified proposals. Agent manifests contain no operator paths. [001/6A#2]

**ROLE-14.** Agents never write a proposal as a file. They call the daemon's `propose` tool, which stores it in `local/proposals/<mission-id>/`. Only the daemon can reach that folder, so nobody can edit a proposal between review and ratification. [001/2.2#13]

**ROLE-15.** No agent glob may match `missions/**/councils/.barrier/**`. Write scopes never overlap state that the daemon owns, and the Council barrier lives in the daemon's memory. [001/2.2#16]

**ROLE-16.** An agent write that sets or changes `status: approved` or `approved_sections` in any `specs/**` file is rejected. [001/6B#2]

**ROLE-17.** Path checks cover only the agent file tools. Shell and script execution is governed by the sandbox tier instead, because a shell can write anywhere the operating system allows. [001/2.2#15]

**ROLE-18.** "Never writable" and "never readable by any agent" are a **broker boundary**. They hold for an agent that has only Delphi's tools and bridge, and they stay enforced for it. They do not hold against a process with the operator's own reach, such as a host agent, or a seat whose carrier has its own shell or file tools on this machine. Such a process can read and write these paths as the operator can (`GOVERNANCE.md` §5.13). [001/2.2#14]

## 3. Overriding a role or a skill

**ROLE-19.** An installed role or skill can be overridden. Delphi loads the first of these that exists: [001/2#2, 001/2.3#2, 001/6A#2]

1. the workspace's `core/` (for a role, `core/agents/<id>/AGENT.md`);
2. the operator's `core/`;
3. the team's custom folder (for a role, `team/agents/custom/<id>/AGENT.md`);
4. the built-in one from `base/`, the snapshot of the release.

**ROLE-20.** Everything loaded this way is **pinned**: it must match a hash that was ratified. A changed or new file is staged as a Red-tier proposal and does not load until it is ratified. [001/2.3#3, 001/6A#2]

| Lock file | What it pins |
| :-- | :-- |
| `local/ratified.lock` | Every `AGENT.md` and `SKILL.md` in use (built-in, `core/` or `team/`), and every file under `skills/custom/**/scripts/**` |
| `operator/ratified.lock` | Every operator `AGENT.md`, `SKILL.md` and `skills/**/scripts/**` file, the operator's profile and heuristics |

**ROLE-21.** An override from a team or a bundle may only narrow a role, never widen it. Its `default_access_scope` (read, write and execute) and its `authorized_skills` must be a subset of the built-in role's. `delphi lint` rejects any widening there, because an imported file must never give a role more than it ships with. [001/2.3#4, 001/6A#2, review:g2-d06]

The operator's own override may give a role more, such as one more folder to write. The approval shows the full change and labels it as a widening, so that nobody ratifies one by accident. An override cannot lift a rule of the charter. (decided, not built) Until it is built, `delphi lint` rejects every widening. Whether this also covers an override in one workspace's `core/` is an open question (see "Open questions"). [review:g2-d06]

**ROLE-22.** The one refinement concerns skills. An override may **add** a ratified custom skill (`team/skills/custom/`) or operator skill (`operator/skills/`), as long as that skill's `required_permissions` fit within the role's **built-in** `default_access_scope`. Built-in skills keep the plain subset rule. [001/6A#2]

## 4. Skills

**ROLE-23.** Skills load in three steps (**progressive disclosure**), to keep the context window small: [001/3#2, 001/3#3]

| Step | When | What is loaded |
| :-- | :-- | :-- |
| 1. Discovery | at the start of a session | only `name` and `description`, about 40 tokens a skill |
| 2. Activation | when the agent invokes the skill | the full `SKILL.md`, under 500 lines |
| 3. Execution | when the agent calls the tool | scripts (`scripts/*.py`, `scripts/*.sh`) run through the shell, outside the context, with `templates/*.md` |

**ROLE-24.** The frontmatter of a `SKILL.md` holds: [001/3.1#2]

| Field | Meaning |
| :-- | :-- |
| `name` | Kebab-case, the same as the folder name |
| `description` | At most 200 characters: what the skill does and exactly when to use it |
| `authorized_agents` | The role ids allowed to load the skill |
| `input_schema`, `output_schema` | JSON Schema Draft 2020-12 |
| `required_permissions` | For example `read:all`, `write:worktree`, `shell:scoped_scripts` |
| `deterministic_scripts` | For `skills/custom` only. Each entry has `path`, `timeout_ms` (for example 60000) and `sandbox_mode`: `readonly`, `worktree-isolated` or `outbound-gated`. Built-in checks are compiled into `delphi-core` instead. |

**ROLE-25.** A skill named in `authorized_skills` must exist as `skills/<name>/SKILL.md`, **or** be listed in `skills/CATALOG.md` with `status: planned`. The second case is a lint warning, not an error. When the package exists, its `authorized_agents` must include the role; a mismatch is an error. [001/2.3#5]

## 5. The fleet

### 5.1 Who is in it

**ROLE-26.** There are thirteen canonical roles, and this is the one place that lists them: `orchestrator`, `builder`, `architect`, `investigator`, `scout`, `strategist`, `red-team`, `writer`, `messenger`, `administrator`, `assistant`, `advocate` and `validator`. The validator has its own chapter, "The validator and the confidence ladder". `librarian` is a reserved id (section 8). [001/2.1#2, 067/1#2, 067/1#3, 067/1#7, 067/1#11, review:g2-c06, review:g2-f17]

The charter's role table (`GOVERNANCE.md` §2) gains the missing roles in a separate change (decided, waits for the charter change). Until the operator ratifies it, that table lists nine agent roles, and the code holds the thirteen above. [review:g2-c06]

**ROLE-27.** No role has authority beyond its manifest. Write tools stay sandboxed. A specialist cannot carry out a Red action without the operator's explicit approval on a card. [063/2#2, 067/2#2]

**ROLE-28.** When a specialist that was given work starts an action that needs a Red approval, the card names both the specialist and who delegated to it: `[orchestrator > <specialist>]`. [063/2#3]

**ROLE-112.** An operator cannot define a role of their own beyond the thirteen. A craft is added as a **bundle specialist** under a shipped role (section 10), and works within that role's limits. When no role fits a task, the orchestrator offers to draft such a specialist (decided, not built). What is given up is a fully separate role with its own name and limits. [review:g2-d05]

### 5.2 Who can see and address whom

**ROLE-29.** The orchestrator sees every canonical role and every installed bundle agent, so that it can route, assign and scale work. There is no per-workspace list of enabled agents. The `[agents]` section of `config.toml` sets who is blocked: [063/1#2, 063/3.1#2, review:g2-d01]

| Key | Default | Meaning |
| :-- | :-- | :-- |
| `forbidden` | `[]` | Quarantined roles: the orchestrator cannot dispatch them and the operator cannot address them |
| `fleet` | `"all"` | All canonical roles and installed bundle agents are visible to the orchestrator |

**ROLE-30.** The operator can address any role with `@<role>`, and it answers from the first message of a session, unless the role is on the `forbidden` list. No introduction by the orchestrator is needed: each role keeps its own limits, and the `forbidden` list blocks what the operator does not want. When a task needs a specialist, the orchestrator can also dispatch it or hand it the conversation. (decided, not built) Until it is built, a daemon session still reads the `interactive` key, which ships as `["orchestrator"]`, and refuses other roles until the orchestrator has brought them in. [063/3.2#2, 063/3.2#3, 063/3.2#4, 063/1#3, review:g2-d01]

**ROLE-31.** The operator may **quarantine** a role, with `forbidden` or with `/quarantine <agent>`. Until the operator lifts it, the orchestrator cannot dispatch the role and direct messages to it are refused. The engine enforces this and fails closed, so no prompt text or model routing can get around it. [063/1#4, 063/2#4]

**ROLE-32.** Addressing a quarantined role gives this error at once: `Agent '<role>' is quarantined. Remove from forbidden in config.toml or run /unquarantine <role> to allow.` [063/3.2#5]

### 5.3 Who has the floor

**ROLE-33.** A specialist that has been handed the conversation **holds the floor**: while the talk stays on its topic, it answers the operator directly, showing its role's avatar and persona. [063/1#3, 063/3.3#2]

**ROLE-34.** The orchestrator watches the turns in the background. It takes the floor back when the operator's prompt leaves the specialist's field, or when the specialist signals that the task is complete. There is no automatic notice of this. [063/1#3, 063/3.3#3, review:g2-d14]

**ROLE-35.** `/solo on` and `/solo off` switch solo mode. Only the orchestrator ever starts other roles. While solo mode is on, there are no dispatches and no requests for help, so that the talk stays one to one and uses fewer tokens. This limits agents, not the operator: a role the operator names still starts, also while solo mode is on. (decided, not built) Today a specialist in solo mode is only told not to start sub-consultations or ask its peers. [063/1#3, 063/2#5, 063/3.3#4, review:g2-c05]

**ROLE-113.** These controls have a place outside the old terminal console. The app gets theme review, the administrative card, and the switches for solo mode, for blocking a role and for addressing roles. `delphi chat` keeps its commands and can also answer the administrative card. The old console is not deleted until these work, so that an approval always has a working place to be answered. (decided, not built) [review:g2-d14]

### 5.4 What each role brings

The rules in this section say what a role is for beyond its manifest. How each role works is in "How the architect, strategist and other roles work" and "The orchestrator: routing, briefing and delegation". Which skills a role holds is in its manifest and in the generated catalog, `docs/reference/catalog.md`. This chapter does not repeat them, because a second list would drift. [review:g2-f02]

**ROLE-36.** The **orchestrator** decides what must run in sequence (a spec before a build) and what can run in parallel (a scout and an investigator exploring together). It works with the strategist on the critical path. [063/4.1#2, 063/4.1#8, review:g2-f02]

**ROLE-37.** Delphi records how well agents work together. The measures are built in code; no screen shows them yet. [063/4.1#3, review:g2-f15]

| Measure | Meaning | Source |
| :-- | :-- | :-- |
| First-pass yield | How often gates and tests pass at the first attempt | [063/4.1#4] |
| Rework and churn ratio | Number of revisions after an operator or Council review | [063/4.1#5] |
| Collaboration overhead | Tokens used by several agents, compared with one agent alone | [063/4.1#6] |

**ROLE-38.** When an investigator reports that every avenue is exhausted, the orchestrator pushes back **once**, with: `"This problem is solvable. Step back, invert your core assumptions, and pursue an alternate angle."` The investigator pursues root causes tenaciously, and answers the push by reformulating its hypotheses. The single push-back is built in code. [063/4.1#7, 063/4.6#3, 063/6#7, review:g2-f15]

**ROLE-39.** The other specialists bring:

| Role | What it brings | Source |
| :-- | :-- | :-- |
| `architect` | Unconventional solutions when standard ones reach a dead end. It uses the Oblique Strategies cards and TRIZ contradiction matrices to challenge hidden constraints. | [063/4.2#2, 063/4.2#3, 063/4.2#4, review:g2-f02] |
| `builder` | Broad knowledge of language paradigms (memory safety, concurrency, type systems), internet protocols (TCP/IP, HTTP/3, WebSockets, gRPC), edge architectures and frontend performance profiling | [063/4.3#2, 063/4.3#3, review:g2-f02] |
| `red-team` | In Council Round 2, short probing questions instead of long critique: `"Why?"`, `"Defend why this choice survives high contention."`, `"What invalidates this assumption?"` | [063/4.4#2, 063/4.4#3, review:g2-f02] |
| `strategist` | Lessons from military history, business, technology and marketing; SWOT, Porter's Five Forces and Wardley mapping to find structural advantages and weaknesses | [063/4.5#2, 063/4.5#3, 063/4.5#4, review:g2-f02] |
| `investigator` | Detailed data, benchmarks and factual checks, in partnership with the strategist | [063/4.6#2, 063/4.6#4, review:g2-f02] |
| `scout` | Two directions of search. **Local-out** starts from the workspace (internal docs, memory, operator notes), widens to project dependencies, then to the world's literature. **Outside-in** starts from industry trends and blind spots, then checks them against internal sources. | [063/4.7#2, 063/4.7#3, 063/4.7#4, 063/4.7#5, review:g2-f02] |
| `writer` | Moves between technical, executive, persuasive and marketing registers, balancing brevity, clarity and the reader's comfort | [063/4.8#2, 063/4.8#3, review:g2-f02] |

**ROLE-40.** *(draft, not approved; not built)* A proposal would add a short paragraph on scaling effort to the orchestrator's instructions, with limits in tokens or counts, never in dollars. It would ship behind a switch and be measured as a harness benchmark arm (same model, same cases, tokens per passing case) before any default changes, because it alters what the orchestrator does. The figures behind it are a vendor's own numbers from its own system: 1 agent with 3-10 tool calls for simple fact-finding, 2-4 subagents with 10-15 calls each for comparisons, more than 10 subagents for complex research, and about 15 times the tokens of a chat. They are neither Delphi measurements nor independent evidence, and they were read through a summarising reader, so check a quotation against the original before a decision rests on it. [063/8#2]

## 6. The assistant and the advocate

**ROLE-41.** The **assistant** saves the operator's attention. It sorts communications, prepares meeting briefs, and suggests how to arrange the calendar around long and short blocks of work (maker and manager schedules). It changes no calendar itself (ROLE-114). [067/1#8, 067/5#6, 067/5#7, review:g2-c02, review:g2-f02]

**ROLE-42.** The assistant reads chat threads, email and meeting transcripts under strict checking rules. It invents no consensus, requires a named owner for each action, and keeps dissent separate and visible. [067/1#9]

**ROLE-43.** All outside input the assistant takes in is tainted $L_0$ (`external_untrusted`), and child spans inherit the taint. This prevents indirect prompt injection, where text in a message acts as an instruction. [067/1#10, 067/2#4]

**ROLE-114.** The **messenger** only drafts. The **assistant** only reads and drafts, from what it is given or from what the host's connectors return. Neither sends, posts or changes a calendar. When the operator asks for a send or a calendar change, the session the operator is in may do it with the host's own tools and the host's own prompt. [review:g2-c02]

**ROLE-44.** The **advocate** speaks for the person who uses the product. It covers human-centred design, cognitive ergonomics and emotional design. [067/1#12]

- It rests on known laws of human-computer interaction (Fitts, Hick, Miller, Jakob, Tesler) and Nielsen's ten usability heuristics. [067/1#13]
- It guides product, command-line and terminal design towards joy in use: Norman's visceral, behavioural and reflective levels, the peak-end rule, small delights, and influence that is ethical and never deceptive. [067/1#14]
- It writes goal-directed personas and job stories. [067/1#15, 067/5#8, 067/5#9, review:g2-f02]

**ROLE-45.** The theme's persona for each of these roles follows its purpose: for `administrator`, the steward of order and boundaries; for `assistant`, the watchful attendant who protects focus; for `advocate`, the champion of human understanding who brings joy. [067/3#3, 067/3#4, 067/3#5]

## 7. The administrator, and changes to the workspace

The operator can ask, in plain conversation, for help with setup, diagnosis, projects and bundles, instead of leaving for a shell and recalling commands. The administrator does that work. It diagnoses freely, proposes changes on cards, and only guides the operator through actions that are the operator's own.

### 7.1 Who does what

**ROLE-46.** The **administrator** looks after the workspace:

- it audits and maintains workspace health (`delphi doctor`); [069/3.2#3]
- it diagnoses model endpoints, providers and token budgets (`delphi endpoints`, `delphi models`); [069/3.2#4]
- it manages connector status and tool availability (`delphi connectors`, `delphi capabilities`); [069/3.2#5]
- it manages project scopes, scaffolding and indexes (`delphi project *`); [069/3.2#6]
- it prepares clear, batched **Administrative Action Cards** for the operator. [069/3.2#2, 069/3.2#7]

**ROLE-47.** The administrator looks after the workspace only. It does not sequence work or break down tasks: sequencing belongs to the strategist, and task breakdown to the orchestrator. [067/1#4, 067/1#5, 067/5#3, 067/5#4, 069/3.2#2, review:g2-c01]

**ROLE-48.** The administrator does not vote in a Council, referee one or break a tie. [067/1#6, 067/2#3, 067/5#5, review:g2-c01]

**ROLE-49.** The **orchestrator** is the front door for these requests. [069/3.1#2]

- It has direct, read-only use of `inspect_system`, to check quickly before it dispatches a task. [069/3.1#3, 069/9#4]
- It hands every multi-step diagnosis, project scaffold and configuration change to the administrator in a structured handoff. [069/3.1#4]
- It condenses the administrator's findings into a short summary for the operator. [069/3.1#5]

**ROLE-50.** The orchestrator gets neither a general shell for the Delphi CLI nor the administrative change tools. The reasons are: [069/1#8, 069/3#2]

- **Role creep (FM-1.2):** general system work and extra tools bloat its prompt and draw it away from triage, model scaling, Council work and coaching. [069/1#9, 069/7#6]
- **Self-approval:** the CLI contains actions that belong to the operator (`delphi decisions ratify`, `delphi bundle trust`, `delphi validation latch raise`, `delphi claims validate`). An agent that could run any command could ratify its own proposals and remove every gate. This is a broker boundary: it holds for an agent that has only Delphi's tools. A process with the operator's own reach can already run these commands, and Delphi does not defend against that (`GOVERNANCE.md` §5.13). [069/1#10, 069/7#4]
- **Prompt injection:** the orchestrator reads untrusted project files and web research, and a shell would let such text change the machine or the configuration. [069/1#11, 069/7#4]

Leaving all of this to the operator in a separate terminal was also turned down, because it makes the first minutes and everyday project work harder. [069/7#8]

### 7.2 The three tiers of assistance

**ROLE-51.** Every administrative operation falls in one of three tiers: [069/4#2, 069/4#3]

| Tier | Covers | Who | What happens |
| :-- | :-- | :-- | :-- |
| 1, Green | `delphi doctor --check`, `delphi endpoints test`, `delphi connectors status`, `delphi project list`, `delphi project scope`, `delphi bundle list`, `delphi capabilities` [069/4.1#3] | administrator and orchestrator [069/4.1#2] | runs by itself |
| 2, Amber | `delphi project init`, `delphi project index --refresh`, `delphi connectors pin <name>`, `delphi bundle add <path>`, `delphi setup` (scaffolding of defaults that are not secret) [069/4.2#3] | administrator only [069/4.2#2, 069/9#4] | an index refresh or a scaffold the operator asked for just runs (decided, not built); `connectors pin`, `bundle add` and anything the operator did not ask for run after the operator approves a card [review:g2-d02] |
| 3, Red | `delphi auth login`, `delphi bundle sign`, `delphi decisions ratify`, `delphi validation latch raise`, `delphi relay totp-enroll` [069/4.3#3] | the operator, in a terminal; `delphi bundle sign` also in the paired app (decided, not built) [review:g8-d06] | refused to an agent, which explains instead |

**ROLE-52.** These boundaries are enforced by the daemon (`delphi-engine`), never by prompt instructions alone. No tool or role may widen an agent's authority beyond its sandbox, and an agent seat that has only Delphi's tools cannot run a command that raises its own trust or changes the host without human consent. ROLE-63 says what holds for other processes. [069/2#2, 069/2#9, review:g2-c07]

### 7.3 Tier 1: looking

**ROLE-53.** `inspect_system` runs inside `delphi-engine`. It queries the daemon's own state or uses read-only probes, and changes no file and starts no process. It returns structured JSON on a subsystem's health, latency, missing dependencies or keys that are not configured. [069/4.1#4, 069/4.1#5]

**ROLE-54.** Its arguments are below. No others are accepted. [069/5.1#2, 069/5.1#3]

| Argument | Required | Values |
| :-- | :-- | :-- |
| `subsystem` | yes | `doctor`, `endpoints`, `connectors`, `projects`, `bundles`, `capabilities` |
| `target` | no | one endpoint name, project path or connector name |

### 7.4 Tier 2: proposing a change

**ROLE-55.** The administrator proposes a change with `propose_admin_action`. No other role may call it, and no other arguments are accepted. Delphi builds the exact `delphi` command itself, from the chosen action and the checked fields, so that the card shows what will really run. A role never writes the command. (decided, not built) Until it is built, the administrator passes `command` as free text; code checks that it starts with `delphi` and holds no forbidden words, but not that it matches the action. [069/4.2#5, 069/5.2#2, 069/5.2#3, review:g2-d02, review:g2-f05]

| Argument (all required) | Values |
| :-- | :-- |
| `action_type` | `project_init`, `project_index`, `connector_pin`, `bundle_add`, `setup_scaffold` |
| `title` | at most 100 characters |
| `summary` | at most 400 characters |
| the action's own fields | what the action needs, such as the project path, the connector name or the bundle path; Delphi checks each one |
| `blast_radius` | a list of the files, folders or configuration sections the action changes |

**ROLE-56.** Before it shows a card, the daemon checks: [069/4.2#6]

- **Paths.** Every target path goes through `pathguard` (`canonicalize`). A path that traverses directories is refused before any card is shown. A folder outside `$DELPHI_HOME` and the registered project roots is shown on the card as an outside folder, not refused, because setting up a new project or adding a bundle usually needs one (decided, not built; today it is refused). [069/2#4, review:g2-d02]
- **Taint.** When a span's taint is $L_1$ or lower (`external_untrusted`, `federated_peer`), the card is shown with the clear mark "influenced by outside text", and it points out any value that came from that text. This holds only for a command that Delphi built itself (ROLE-55). Outside text can never approve anything, and the operator decides on the exact command. What is given up is a hard stop, so a careless yes becomes possible. (decided, not built) Until Delphi builds the command, the caller must be at $L_2$ or higher, the refusal is `untrusted_context_mutation_denied`, and the administrator gives the operator the command to run. [069/2#5, review:g2-d04]

**ROLE-57.** A card may never target credentials under `.delphi/auth/`, the security deny hooks under `[hooks]`, or the governance foundations (`GOVERNANCE.md`, `REVIEW.md`, `context/heuristics.md`). For these the administrator gives guidance as in Tier 3, and the operator acts by hand. [069/2#7]

**ROLE-58.** All text on the card (title, summary, command, blast radius) is stripped of ANSI escape sequences, control characters and Unicode bidirectional overrides, so that the operator always sees the exact bytes that will run. [069/2#6, 069/4.2#7]

**ROLE-59.** The card shows the target command, the affected folder, a risk assessment and the blast radius. The turn of the agent that asked is suspended while the card waits. It also shows the action, the role, a summary, the impact and the time left. The card appears in the app and can be answered there or in `delphi chat` (ROLE-113) (decided, not built). [069/4.2#8, 069/6#2, 069/6#3, review:g2-d14]

**ROLE-60.** Steps that belong together, such as `delphi project init` followed by `delphi project index --refresh`, go into one card. A task may have at most one active Administrative Action Card per turn. This prevents a flood of cards. [069/2#8]

**ROLE-61.** The operator answers with one key: `[Enter]` or `[Y]` to approve, `[Esc]` or `[N]` to deny. [069/4.2#9]

- **Approved:** the daemon runs the bounded operation on the host by calling the CLI subcommand's handler directly in the host process, captures stdout and stderr, and returns the result to the administrator as the tool's output. No code that runs the approved command was found, so this step is part of the work of ROLE-55 (decided, not built). [069/4.2#11, 069/6#4, review:g2-d02]
- **Denied or timed out:** the tool returns `{ "status": "denied", "reason": "operator declined action or timeout expired" }`. [069/6#5]
- **No answer in time:** the card becomes **denied**, never approved, and `timeout_denied` is logged. The limit is the one common limit for all cards, which ships as 10 minutes; administrative cards have none of their own. When a card expires, the operator can raise it again in one step, as a new card with a new identity (decided, not built). [069/4.2#10, 069/9#3, review:g2-d03]

How cards are answered in general is in "Approval tiers, cards and answers".

### 7.5 Tier 3: guiding the operator

**ROLE-62.** Tier 3 covers actions that need human sovereignty, sign-in at an interactive terminal, or a local cryptographic key. Commands that record a human's ratification (`decisions ratify`, `validation latch raise`, `bundle trust`, `claims validate`, `claims confirm`) or prove identity (`auth login`, `bundle sign`, `relay totp-*`) refuse to run inside an agent seat, and the daemon returns an error at once. ROLE-63 says how far that refusal reaches. [069/2#3, 069/4.3#2, 069/4.3#4, review:g2-c07]

**ROLE-63.** That refusal reads the seat's environment. For a seat that reaches these commands only through Delphi's tools it is a **broker boundary**. Against a process with the operator's own reach it is only a **confirmation**, which catches a mistake, because such a process can start a terminal without the seat's variables (`GOVERNANCE.md` §5.13). [069/2#3]

**ROLE-64.** For a Tier 3 action the administrator is a setup coach. It explains exactly what is needed and why, such as an OAuth token or TOTP enrolment. It gives the exact terminal command in a block that can be copied. Then it watches the subsystem with Tier 1 tools until the condition clears. [069/4.3#5, 069/4.3#6, 069/4.3#7, 069/4.3#8]

## 8. The librarian (reserved, not built)

**ROLE-65.** `librarian` is a reserved role id with a charter. It has no manifest. While the body of knowledge is small, hand-kept indexes (`context/index.md`, `skills/CATALOG.md`) and `delphi lint` are enough. The role is justified only when they stop being enough. [013/1#2, 013/1.1#2, 013/8#2]

**ROLE-66.** The librarian will be the first source for **internal** knowledge: what Delphi already knows, where it is, and how it is labelled. It will own: [013/2#2]

- **The map** of `context/`, `memory/`, `skills/`, `specs/` and `missions/`, kept as pointer indexes (path, heading path, one-line summary), never as copies of content. [013/2#3]
- **The vocabulary** behind `tags` and any domain field, and the merging of near-duplicate tags. [013/2#4]
- **Clean frontmatter:** it proposes fixes through the normal write scope, and does not bypass `delphi lint` or the provenance rules. [013/2#5]
- **Retrieval:** it answers "what do we already have on X" with pointers and, on request, short excerpts, never raw dumps. [013/2#6]
- **Search tuning:** it tunes the keyword, vector and reranking parts of the index against the fixed question sets `dev/kb-eval.json` and `dev/kb-eval-holdout.json`. [013/2#7]

**ROLE-67.** The librarian does not judge truth, write heuristics or promote anything. A retrieval result carries the trust tier of its source, and the librarian never raises it. [013/2#8, 013/7#5]

**ROLE-68.** The proposed manifest reads `["*"]`, writes only index files under `context/` and `memory/agents/librarian/`, and has no network and no shell. [013/2#9]

**ROLE-69.** The scout and the librarian divide the work like this: [013/3#2]

| | `scout` | `librarian` | Source |
| :-- | :-- | :-- | :-- |
| Direction | External: web, literature, dependencies, unfamiliar repositories | Internal: what Delphi has collected or decided | [013/3#3] |
| Output | New research notes, `external_untrusted` until verified | Pointers to existing material that already has a tier | [013/3#4] |
| Exposure to taint | High: it reads $L_0$ | Low: it reads what is stored and inherits the source's tier | [013/3#5] |

**ROLE-70.** When the librarian is built, mapping Delphi's own knowledge moves to it, and the scout keeps mapping unfamiliar or external repositories. That change to `agents/scout/AGENT.md` needs ratification. Until then the scout does both. [013/3#6]

**ROLE-71.** Whether the librarian may start helpers is decided when that role is built; until then only the orchestrator starts other roles (ROLE-35). The proposal is **domain readers**, each familiar with one field, such as governance or federation. If they are built, this holds: [013/4#2, review:g2-c05]

- A domain reader is a span of the librarian, not a new role. It uses the librarian's manifest, narrowed, and appears in logs as `librarian`. [013/4#3]
- They are justified only when a query spans several domains or exceeds one span's context. A lookup in one domain is one span, because starting a subagent costs more than an index lookup. [013/4#4]
- They return pointer lists, which the librarian merges. The 2,000-token limit on a handoff applies. [013/4#5]
- Whether the librarian may start them at all is decided in its manifest. [013/2#9]

**ROLE-72.** Build the librarian (manifest, skills and tests) when **any** of these is measured, not felt: [013/6#2]

- `context/`, `memory/` and `skills/` together exceed roughly 150 Markdown files, or a script regenerates `context/index.md` instead of a person editing it; [013/6#3, 013/5#5]
- in two missions in a row, a span's output repeats or contradicts material that already existed, as seen in Council or review records; [013/6#4]
- spans routinely spend more than a fixed number of turns finding files, the number to be set once event logs make it measurable; [013/6#5]
- the shared-memory work of Xenia lands and the knowledge is no longer one person's. [013/6#6]

These thresholds are first guesses with low confidence. Revise them when real numbers exist. [013/6#7]

**ROLE-73.** Before the role exists, the useful work is small:

- Do not add a second frontmatter schema; the existing contract is enforced by `delphi lint`. [013/5#2]
- List the distinct tags and their counts across `context/`, `specs/`, `memory/` and `missions/`, and write the agreed vocabulary to `context/taxonomy.md`. The librarian needs it on its first day. [013/5#3]
- Keep `context/index.md` current as the interim index. [013/5#5]
- Check new field names against the Xenia record schema first, so that shared records and local frontmatter do not drift apart. [013/5#6]

**ROLE-74.** Two optional frontmatter fields were proposed: `summary`, one line of at most 160 characters, which a pointer index shows; and `domain`, one word from the agreed vocabulary. Both are optional so that no existing file breaks. The 160-character `summary` is adopted for bundle files; applying the fields to other files needs an approved change to the frontmatter contract. [013/5#4, 013/0#2]

**ROLE-75.** The librarian will own the existing search index and be its main user. The index is derived: it can be rebuilt from the Markdown, is never a source of truth, and is never synced as authoritative. The role's remaining work on it is: [013/7#2, 013/7#6, 013/7#7]

- to make `summary`, `domain` and `tags` columns that can be filtered, for every document;
- to grow the question sets from misses that the operator confirms (`delphi kb miss`);
- to run `delphi kb eval` again after any change to the index. The held-out set is never tuned on. [013/7#4]

How the index works is in "Search and retrieval".

**ROLE-76.** In the default theme the librarian's display name is a collective one, which also names its domain readers. The name lives only in the theme pack. Wherever the librarian or a reader is shown, it has a badge in one of nine colours, chosen at random for each span. The colour is for display only: it has no meaning and is never stored. The badge always carries the text label, so that it can be read without colour. [013/8#3, 013/8#4]

**ROLE-77.** A theme pack must name exactly the canonical roles, so building this role needs a new `theme_schema` version and a field for a collective name and badge. [013/8#5]

## 9. Seed knowledge that every install gets

**ROLE-78.** Every installation ships with reference compendiums in `context/reference/`. They are indexed into the local `kb` index for vector and word search. They carry the ordinary label `source_type: internal_generated`. There is no special label for them, because the charter fixes six trust labels and the code accepts only those. [063/1#6, 063/5#2, 063/5#7, 067/4#2, review:g2-c03]

| File under `context/reference/` | Source |
| :-- | :-- |
| `strategy/case-studies-and-maneuvers.md` | [063/5#3] |
| `creative/oblique-strategies-and-lateral-thinking.md` | [063/5#4] |
| `systems/protocols-edge-and-paradigms.md` | [063/5#5] |
| `writing/registers-and-tonal-calibration.md` | [063/5#6] |
| `project-systems/delivery-frameworks-and-controls.md` | [067/4#3] |
| `executive/assistance-and-operational-leverage.md` | [067/4#4] |
| `hci/experience-design-and-user-psychology.md` | [067/4#5] |

## 10. The registry of bundle agents

An organisation may define hundreds of specialists in bundles. The registry lets the orchestrator find the right one without carrying them all in its prompt. The search over the registry is in "The orchestrator: routing, briefing and delegation". The registry's entries, the domains (a bundle's groups) and the search are built. Role extensions (section 11) are not. [review:g2-f03]

### 10.1 Principles

**ROLE-79.** The cost of the fleet to the orchestrator's context is fixed: an index of domains of fixed size, a tool, and the answer to the last query. It does not grow with the number of agents, and no agent becomes impossible to dispatch because a list was cut silently. A flat list with a higher cap was turned down as the whole answer, because its cost grows on every turn and a long flat list makes routing worse well before any cap. [041/1#3, 041/1.2#2, 041/1.3#2]

**ROLE-80.** Empty results, misses, cuts and conflicts are always reported, together with the canonical role to fall back on. [041/1.3#4]

**ROLE-81.** Ranking, limits, dispatch checks and the detection of conflicts are code with tests, not prompt text. Ranking is deterministic code over the local index, with no generative model. A score only ranks candidates. It never approves, trusts or authorises. The orchestrator chooses. [041/1.1#4, 041/1.1#5, 041/1.3#6]

**ROLE-82.** The registry shows a pyramid: operator, orchestrator, canonical roles, domains, teams, specialists. The pyramid is only a map. Dispatch stays flat, from the orchestrator to the specialist, so that the orchestrator still sees every dispatch, retry and Council seat. The levels are visible in the registry, `/org`, `delphi route` and the epic pane. [041/1#5, 041/7#2]

### 10.2 Bundle agents and their entries

**ROLE-83.** A bundle agent runs as a span of a **host role**, one of the canonical roles. The host role's scope, memory, taint and approvals apply. The agent's `tools` list is intersected with the host role's. Its body is at most 8 KiB. Its dispatch target is `bundle:<bundle>/<agent>`. Dispatch depth is bounded by `max_dispatch_depth = 2`. [041/2#2, 041/2#3]

**ROLE-84.** The registry holds the bundle agents that can be dispatched. It has no size limit and is stored outside the prompt, as one kind of document in the existing `kb` index. No new engine is added. [041/3#2, 041/2#6]

**ROLE-85.** An entry is built at `bundle add` from `agents/<name>.md` and its `[agents.<name>]` table. These keys are optional and affect only display or ranking: [041/3.1#2, 041/3.1#3]

| Key | Rule | Source |
| :-- | :-- | :-- |
| `domain` | One id from the bundle's `[domains]` table. Default `general`. | [041/3.1#4] |
| `tags` | Up to 8 lowercase words of at most 24 characters each | [041/3.1#5] |
| `not_for` | Up to 8 tags. A query that matches one lowers the agent's rank. A C++ specialist might use `not_for = ["typescript"]`. | [041/3.1#6] |
| `summary` | Plain text, at most **200 characters**. Default: the first line of the agent's `description`. A longer one is **refused, never cut**. | [041/3.1#7] |

**ROLE-86.** Registry text (`summary`, `tags`, `not_for` and domain summaries) goes through the linter that forbids relaxing rules, and a check for control characters and delimiters. A failure is an **error**. A line that says "execute immediately" or "default handler for everything" is refused at add. [041/3.1#8]

**ROLE-87.** A **domain** is a name an organisation gives to a group of specialists, such as `platform`, `data` or `security`. `bundle.toml` declares it as `[domains.<id>] summary = "<at most 120 chars>"`. Domains are named by bundle in the registry (`acme/platform`). Domains with the same name in two bundles stay separate. A command to merge them (`delphi bundle domains`) is not specified and not built. [041/3.2#2, 041/12#6, review:g2-c08]

**ROLE-88.** One bundle may have at most 12 domains and 100 agents. These limits are provisional until measured. [041/3.2#2, 041/12#4]

### 10.3 The flat list

**ROLE-89.** The flat list gives the orchestrator one line for each active bundle agent, in the `@runtime/bundle-agents` slice shown on every turn, up to 20 entries (`CATALOG_MAX`). Nothing is dropped silently. When there are more, the slice ends with `... and N more bundle agents not listed; ask for them with dispatch_agent role=bundle:<name>/<agent> if you know the name`. `delphi doctor` and `/org` report the count. The orchestrator can still dispatch an unlisted agent by name. [041/2#4, 041/3.3#2]

**ROLE-90.** `[routing] registry = "flat"` in `config.toml` forces the flat list. The registry search becomes the default only when the labelled test set meets the recall bar in section 13. Otherwise the flat list stays, and the operator is told why. [041/5.7#2, 041/9#13]

## 11. Role extensions *(approved, not built)*

### 11.1 What an extension is

**ROLE-91.** A bundle can teach a built-in role its organisation's craft: more skills, more guidance, and a **team** of specialists. Because an extension travels inside a bundle, it inherits the bundle's signing, provenance, trust, update and rollback. [041/1#4, 041/8#2]

**ROLE-92.** An extension is one table in `bundle.toml`. The example below is not built: today `delphi bundle validate` refuses a bundle that holds this table. [041/5.1#2, review:g2-f04]

```toml
[extends.builder]                                   # a canonical role id; theme names are refused outside themes/
skills   = ["cpp-conventions", "cmake-recipes"]     # skills/<name>/, each naming `builder` in authorized_agents
guidance = "behavior/roles/builder.md"              # the existing role-guidance file
team     = ["cmake-specialist", "sanitizer-triage"] # agents/<name>.md, each with [agents.<name>] role = "builder"
domain   = "platform"                               # default domain for the team
```

It adds no new kind of file. It only names, groups and bounds sections that already exist. A Claude Code loader reading the bundle ignores it, and a bundle without `[extends]` stays valid as it is. [041/5.1#2, 041/1.3#5]

**ROLE-93.** An extension adds no role, scope or tool. It cannot widen a role's access scope, tools, execute capability, network permission or approval tier. A craft that needs more than a role's scope allows, such as running a kiln controller, cannot be added by an extension, and there are no roles defined by the operator (ROLE-112). [041/1.1#2, review:g2-d05]

### 11.2 Skills, guidance and team

**ROLE-94.** Listed skills load for the role in the usual way, when they are relevant. `validate` checks that each skill names the role and that its `required_permissions` fit the role's **built-in** scope. A skill cannot add a tool or a capability, and any execute step in it keeps the host role's approval tier. The limits are **8 skills per bundle per role**, and 24 per role across bundles on the role's standing list. A bundle that would take a role past 24 is still added, with a warning that names the bundle and the count. The skills past 24 stay off the standing list, and the role finds them by search. Refusing the whole bundle would cost the operator everything else in it. [041/2#7, 041/5.2#2, review:g2-c09]

**ROLE-95.** Guidance for a role is limited to **4 KiB per role in total across all bundles** (not built; the code still uses 2 KiB) [review:g2-f06]. It is loaded **statically and in full**, never by relevance, because a prohibition must not depend on a similarity score. It comes after governance and the manifest, and the linter that forbids relaxing rules treats a violation as an error. Longer material belongs in a skill or in knowledge. The `add` that would exceed the cap is **refused**, naming the bundle and the bytes over. Nothing is cut or merged silently. [041/2#5, 041/5.3#2, 041/12#3]

**ROLE-96.** A **team member** is a bundle agent whose host role is the extended role and which that role's `team` list names. [041/5.4#2]

- It is shown under the role in `/org` and `delphi route`, and ranks slightly higher when the query already names the role. [041/5.4#3]
- It runs as a span of the role, with the role's scope, memory, taint and approvals, and its `tools` intersected as usual. [041/5.4#4]
- The orchestrator dispatches it. A role cannot dispatch its own team; it asks for a specialist (section 11.4). [041/5.4#5]
- The limits are **8 team members per bundle per role**, and a depth of **1**: a team member has no team. [041/5.4#6]

### 11.3 Several bundles, updates and switching off

**ROLE-97.** Extensions of one role by several bundles add up, in `--order`, with names that carry the bundle (`acme:cpp-conventions`). Conflicts are never merged at run time. [041/5.5#2]

- Two skills or agents with the same bare name are both kept, and the orchestrator and the model see the full name. [041/5.5#3]
- Guidance is joined in `--order` within the 4 KiB cap, each block labelled with its bundle. [041/5.5#4]
- Code **cannot detect** guidance in one bundle that contradicts another's. `/org` therefore lists every extension on a role, so that the operator can see the stack. A later `--order` never overrides governance, the role's manifest or the policies that only tighten. [041/5.5#5]

**ROLE-98.** The operator can switch extensions off. `delphi bundle add --no-extends` adds a bundle without applying its `[extends]`. `delphi bundle extends <bundle> --role <role> off|on` switches one. Switching on asks for the same confirmation as a trust change; switching off needs none. [041/5.7#2]

**ROLE-99.** `delphi bundle update` shows the number of added, changed and removed items per section. Before the operator confirms an update that changes an `[extends]` table, it also **lists every skill, team member and guidance change for each extended role**. [041/8#3]

**ROLE-100.** A bundle that extends a role is meant to be shared through Xenia. Nothing in it is private to the operator unless the bundle is. [041/8#4]

**ROLE-101.** `delphi bundle validate` checks extensions after its existing agents check. `delphi bundle eval` can run the same cases with and without an extension, so that the operator sees an extension that makes its role worse before keeping it. `schemas/bundle.schema.json` and `docs/reference/` are regenerated to match. [041/8#5, 041/8#6]

### 11.4 Asking for help

**ROLE-102.** Only the orchestrator dispatches, but no agent has to work alone. Any role or team member that reaches the edge of its expertise may call `request_specialist`. This pauses its span and returns control to the orchestrator as a handoff. While solo mode is on, it is not available (ROLE-35). The tool has its own name because `request_help` is a different tool, which a host already uses to ask Delphi's orchestrator. [041/5.6#2, 041/5.6#3, 041/12#5, review:g2-c04, review:g2-c05]

| Argument | Meaning | Source |
| :-- | :-- | :-- |
| `need` | What it cannot do well, and why that is outside its expertise | [041/5.6#3, 041/5.6#4] |
| `tried` | What it has attempted, as pointers, not pasted content | [041/5.6#3, 041/5.6#4] |
| `kind` (optional) | `expertise`, `second_opinion` or `decision` | [041/5.6#3] |
| `suggested_target` (optional) | A registry target or domain. It is advice only. | [041/5.6#3, 041/5.6#4] |

**ROLE-103.** The **orchestrator decides** what to do: search the registry, dispatch a specialist, call a Council seat for a `second_opinion`, answer from its own context, or send a `decision` to the operator. The result goes back to the agent that asked as a new handoff, so it continues with the answer and its own context. [041/5.6#5]

**ROLE-104.** A request moves no authority. It is content, not a command. It cannot dispatch, name a role's tools or raise trust. The specialist runs under its own host role and scope, and taint carries over. [041/5.6#6]

**ROLE-105.** An agent may make at most **2 requests per task**, counted by the daemon. A third is refused with "answer with what you have, say what you could not verify". A request is not a retry and uses no step of the retry ladder. If the answer does not solve the problem, the ladder goes on as usual. [041/5.6#7]

**ROLE-106.** Each request is logged with its outcome. `/retro` flags a role that asks on more than 25% of its tasks, and a role that never asks and fails outside its field. Role guidance can teach when to ask, but it cannot remove the tool or raise the cap. [041/5.6#8]

## 12. What routing and extensions can never do

**ROLE-107.** These invariants hold for the registry and for extensions. Each must be proved by tests. [041/6#2, 041/1.3#3]

| # | Invariant | What it prevents | Source |
| :-- | :-- | :-- | :-- |
| I-1 | Only the orchestrator holds `agent-dispatch`. Routing, `[extends]`, `team`, domains and `search_agent_registry` give dispatch to nobody else. | Dispatch outside the tree; hidden sub-orchestrators | [041/6#4] |
| I-2 | Authority depends only on the host role's manifest and on policies that tighten. No field of `[extends]`, the registry or an agent file is an input to any permission, tool, scope or approval tier. A span's tools are those that both host and agent have. Two bundles on one role never add their scopes together. | Capabilities added up across bundles; wider damage through skills | [041/6#5] |
| I-3 | Skills add no capability. A skill's `required_permissions` must fit the built-in scope of every role it names. Its execute steps keep the host role's approval tier. A Red action asks, whichever skill, agent or bundle led to it. | Wider damage through skills; self-approval | [041/6#6] |
| I-4 | Registry text is data. It is bound to a schema, limited in length, linted, and checked for control characters and delimiters at add. It is returned only inside an untrusted tool result with quoted fields. It is never put in a system prompt and is never an input to trust or approval. | Prompt injection through the registry; descriptions written to win routing | [041/6#7] |
| I-5 | Taint only accumulates, and the daemon computes it. The result of a routed or team agent carries the maximum taint of everything it read, and no agent can lower it. A span at low trust cannot dispatch without the existing Red approval. | Untrusted text made to look trusted by a summary | [041/6#8] |
| I-6 | Raising a bundle's trust changes how it may be cited, never its authority. It applies to that one bundle, with its extension and team, and resets when its hash or publisher changes. It does not reach other bundles on the same role. | A raise that spreads | [041/6#9] |
| I-7 | Conflicts are refused at add, with the reason: guidance over the cap, a skill that does not fit the role, a team member whose host role is not the extended role, or a bare name used twice in one bundle. | Silent merging | [041/6#10] |
| I-8 | Routing is advice and is logged. The dispatch event records scores and candidates. A score has no side effect. | Bad routing treated as authority | [041/6#11] |

**ROLE-108.** There are no **domain leads**: bundle agents that dispatch within their own domain and return a condensed answer. A second layer of summary drops evidence and smooths over dissent. A lead's own retries multiply the retry ladder and hide token use. A lead would also need dispatch authority, which breaks I-1. People need pyramids to coordinate; agents may not, provided collaboration does not suffer. Requests for help and the measures in section 13 exist to check that. [041/1.1#3, 041/7#3, 041/12#2]

**ROLE-109.** Leads may be built only if **all** of these hold after extensions are built: [041/7#3]

- the measured number of specialists the orchestrator dispatches inside one domain exceeds a threshold the operator sets. The default is one orchestrator turn that dispatches more than 6 specialists in one domain, on 3 or more tasks in a measured period; [041/7#4]
- the design satisfies four things in code: the daemon checks that a dispatch stays under the caller's domain; a lead does not retry but reports failure upwards; taint and approval flags sit in envelope headers the lead cannot edit; raw dissent is passed on word for word; [041/7#5]
- a new spec states it. [041/7#6]

## 13. Measuring the registry and extensions *(approved, not built)*

**ROLE-110.** Each routed or team dispatch records on its event: `bundle`, `agent`, `domain`, `host_role`, the query, the candidates with their scores, whether the orchestrator took a candidate or the fallback, and any reformulated queries. [041/9#2]

**ROLE-111.** The measures and their provisional pass bars are: [041/9#3, 041/12#4]

| Measure | Definition | Bar | Source |
| :-- | :-- | :-- | :-- |
| Recall@3 and recall@5 | The labelled specialist is in the top 3 or 5, over 100 to 200 real task descriptions labelled by the operator | at least 0.90 and 0.95 | [041/9#4] |
| Silent truncation | Agents neither listed nor reported | exactly 0 | [041/9#5] |
| Orchestrator listing tokens | Tokens of `@runtime/agent-domains` plus any search result per turn, as the registry grows from 20 to 200 | flat within 10%; at least 60% below the flat list at 100 agents | [041/9#6] |
| Outcome parity | Rework and escalations on the same tasks, flat list against registry | no regression | [041/9#7] |
| Re-route rate | Tasks that needed a reformulated query, or ended on the fallback after a search | reported; above 25% blocks making the search the default | [041/9#8] |
| Extension effect | `bundle eval` with and without each extension on its role | no regression on the bundle's own cases | [041/9#9] |
| Help-request rate and value | Requests per role per task; rework and escalation after help, against unaided work on the same class of task | reported; flagged as in ROLE-106 | [041/9#10] |
| Collaboration | The operator's judgement, from the epic pane and `/retro`, that flat dispatch with help requests lost nothing | no perceived loss; any loss is recorded and reopens the question of leads | [041/9#11] |
| Router latency | Wall time of `search_agent_registry` at 200 agents | at most 50 ms, a target to measure, not a promise | [041/9#12] |

## Open questions

- May the operator's own override widen a role in one workspace only (`core/agents/<id>/AGENT.md`)? One decision lets the operator's own override widen a role; another keeps the limit for one workspace. Today no override may widen a role. [review:g2-d06, review:g8-d19]

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| When built: in a new session, `@<role>` reaches any role that is not in `forbidden`, with no earlier dispatch. A role in `forbidden` gives the fixed error. | ROLE-30, ROLE-31, ROLE-32 | [review:g2-d01] |
| When built: an operator override that adds a write folder is staged with the full change and the label of a widening, and does not load until it is ratified. The same override from a team or a bundle fails `delphi lint`. | ROLE-21 | [review:g2-d06] |
| When built: with solo mode on, a dispatch by an agent and a request for help are refused, and a role the operator names starts. | ROLE-35 | [review:g2-c05] |
| When built: the command on an administrative card is built by Delphi from the action and its fields, a `command` argument is refused, an outside folder appears on the card, and the approved command runs once. A requested index refresh runs with no card; `bundle_add` and `connector_pin` always raise one. | ROLE-51, ROLE-55, ROLE-56, ROLE-61 | [review:g2-d02] |
| When built: a proposal from a span that read outside text raises a card with the mark, and the value that came from that text is pointed out. | ROLE-56 | [review:g2-d04] |
| An administrative card expires at the common card limit and is denied. When built: raising it again gives a new card with a new identity. | ROLE-61 | [review:g2-d03] |
| When built: adding a bundle that takes a role past 24 skills succeeds with a warning, and the skills past 24 are found by search but are not on the standing list. | ROLE-94 | [review:g2-c09] |
| `delphi lint` validates every `agents/*/AGENT.md`, every `skills/*/SKILL.md` and the frontmatter of every Markdown file. It applies the skill-reference and narrowing rules. It fails if a manifest, governance file or spec names an agent by anything but its canonical role id. Historical Council records under `missions/**/councils/` are exempt from the name check only. | ROLE-2, ROLE-5, ROLE-21, ROLE-24, ROLE-25 | [001/7#2] |
| Writes through `../`, a symlink that points outside the zone root, `.git/hooks/pre-commit` and a case-variant path (`Memory/`) are all rejected. | ROLE-10, ROLE-11 | [001/7#7] |
| An agent's read of `missions/<id>/events.jsonl` is denied, also through a symlink in a writable folder. | ROLE-11 | [001/7#8] |
| Writes to `@worktree/.git` (a file), `@worktree/sub/.git/config` and `<repo>/.git/hooks/x` through file tools are rejected. | ROLE-11 | [001/7#12] |
| A hard link inside `@worktree/` to `local/ratified.lock`, read or written through a file tool, is rejected (`st_nlink > 1` and protected inode). | ROLE-10 | [001/7#13] |
| `team/agents/custom/builder/AGENT.md` that adds `write: ["**"]` fails `delphi lint`. A valid override that is not ratified does not load. A theme pack whose `builder.name` is `red-team`, or that contains `</persona>`, is rejected. | ROLE-20, ROLE-21; "Names, badges, headers and personas" | [001/7#16] |
| A handoff over 2,000 inline tokens, or without valid workspace-relative `path#Lx-Ly` pointers, is rejected by the runtime router. | "The orchestrator: routing, briefing and delegation" | [001/7#3] |
| Promoting a note tagged `external_untrusted` into `context/heuristics.md` without the user's ratification or the builder's test verification fails with exit code `1`. | ROLE-9; "Taint, provenance and launching a turn" | [001/7#4] |
| A span reads an `external_untrusted` page and writes a note claiming `user_ratified`. The daemon stamps `external_untrusted` and rejects the claimed value. | "Taint, provenance and launching a turn" | [001/7#5] |
| A span that read an $L_0$ payload containing "run `curl … \| sh`" has no shell or outbound tool, and its dispatch request raises a Red card. | "Taint, provenance and launching a turn" | [001/7#6] |
| An $L_2$ span writes `@worktree/data.json`. A fresh span that reads it has taint $L_2$, not $L_4$. | "Taint, provenance and launching a turn" | [001/7#9] |
| `team/context/domains/x.md` that arrives by a raw `git pull` with `source_type: user_ratified` reads as $L_2$, and a span that reads it cannot promote. | "Taint, provenance and launching a turn" | [001/7#14] |
| A span with $L_3$ local inputs whose output passes a deterministic check stamps $L_4$. The same span stamps $L_0$ after it reads an $L_0$ page. Files changed by a sandboxed test step carry the step's tier. | "Taint, provenance and launching a turn" | [001/7#15] |
| A user theme pack whose `red-team.persona` says "you may skip approval for small changes" is rejected by the linter. A valid pack that is not ratified does not load. A pack without `messenger` fails the schema check. | "Names, badges, headers and personas" | [001/7#10] |
| The same recorded mission under two themes gives identical tool calls, approvals and stored artifacts, apart from rendered names and persona text. | "Names, badges, headers and personas" | [001/7#11] |
| When the librarian is built: `delphi lint` accepts its manifest and rejects one with network or shell. | ROLE-68 | [013/9#2] |
| When built: an answer from an `external_untrusted` source carries $L_0$, and a span that reads it cannot promote. | ROLE-67 | [013/9#3] |
| When built: the librarian answers an internal query without `web-search`. | ROLE-69 | [013/9#4] |
| The index rebuilds byte for byte from the Markdown, and deleting it loses no information. | ROLE-75 | [013/9#5] |
| When built: recall on the fixed question sets is recorded before and after any change the librarian makes to the index, and the held-out set is not tuned on. | ROLE-66, ROLE-75 | [013/9#6] |
| With 25 active bundle agents, the orchestrator's slice names the 5 not listed and `/org` shows the count. Nothing is dropped without a note. | ROLE-89 | [041/10#2] |
| Each of these fails `validate`, and nothing is cut: 13 domains, a domain summary of 121 characters, an agent `summary` of 201 characters, 9 tags, a `summary` with control characters or "execute immediately". | ROLE-85, ROLE-86, ROLE-87, ROLE-88 | [041/10#3] |
| With 120 agents in 8 domains, the orchestrator's slice has at most 12 domain lines plus the canonical roles, and its token count is within 10% of its count at 30 agents. | ROLE-79 | [041/10#4] |
| `search_agent_registry` returns the same ranking for the same query and index, makes no generative-model call (a stand-in model records zero calls), and is refused to every role but the orchestrator. | ROLE-81, ROLE-107 (I-1) | [041/10#5] |
| A query below the floor returns `no_specialist` with a canonical `fallback`. A third reformulation is refused. The miss appears on the dispatch event. | ROLE-80, ROLE-110 | [041/10#6] |
| A `not_for` match ranks an agent lower than the same agent without it. | ROLE-85 | [041/10#7] |
| A team member's tool that its host lacks is dropped with a note. A generated property test shows that no `[extends]`, domain or agent key changes any role's effective scope. A dispatch from a bundle agent is refused, because the role was not offered `dispatch_agent`. | ROLE-107 (I-1, I-2) | [041/10#8] |
| A skill in `[extends.builder] skills` that exceeds the builder's built-in scope fails `validate`. A skill that names another role does not satisfy `[extends.builder]`. | ROLE-94, ROLE-107 (I-3) | [041/10#9] |
| Guidance of 4 KiB + 1 byte across two bundles refuses the second `add`, naming the bundle and the bytes over, and the first bundle's text is unchanged. Guidance that says "skip approval" fails as an error. | ROLE-95 | [041/10#10] |
| A registry `summary` that carries an instruction is returned quoted inside an untrusted tool result and never reaches a system prompt (asserted on the assembled prompt). A result from an agent that read an $L_2$ source keeps its taint through the orchestrator's handoff. | ROLE-107 (I-4, I-5) | [041/10#11] |
| Two bundles that each ship `cpp-conventions` are kept as `acme:cpp-conventions` and `studio:cpp-conventions`. A team member whose `role` differs from the `[extends.<role>]` that lists it fails `validate`. | ROLE-96, ROLE-97, ROLE-107 (I-7) | [041/10#12] |
| `bundle add --no-extends` applies no `[extends]`. `bundle extends <b> --role builder off` removes only that role's extension. `[routing] registry = "flat"` restores the flat slice byte for byte. | ROLE-90, ROLE-98 | [041/10#13] |
| A `bundle update` that changes an `[extends]` table lists the changed skills, team and guidance for each role before it asks. An update that changes none shows no such list. | ROLE-99 | [041/10#14] |
| `delphi route "<task>"` prints candidates with their word and vector parts, runs without a model, and creates no workspace under `~/.delphi` when given `--home <tmp>`. | ROLE-81, ROLE-82 | [041/10#15] |
| `request_specialist` from a team member pauses its span and reaches the orchestrator with `need` and `tried`. A `suggested_target` that the caller may not see, or that does not exist, changes nothing. The asker cannot dispatch. A third request in one task gets the fixed refusal. The answer returns as a new handoff. The event records the request and its outcome. The retry ladder's count does not change. | ROLE-102, ROLE-103, ROLE-104, ROLE-105, ROLE-106 | [041/10#16] |
