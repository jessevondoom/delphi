---
id: pilot-governance
title: "Governance: roles, manifests, trust, the spec gate and artifacts"
author: architect
timestamp: 2026-12-22T20:20:00Z
source_type: internal_generated
confidence: medium
status: draft
source_mission: 2026-12-22-spec-consolidation-governance
tags: [pilot, specs, governance]
---

# Governance: roles, manifests, trust, the spec gate and artifacts

This is a trial consolidation of specs 001, 070, 093 and 134. It approves nothing and permits no build. The four source specs still decide.

"Charter" means `GOVERNANCE.md`. "The operator" is the human. L0 to L5 are the trust tiers of G-55. "This checkout" is the repository copy read for this trial. Unmarked rules are in force; section 13 lists approved text not found in the code. "Prompt-only" means an instruction with no mechanical check.

## 1. Scope

- **G-1.** Sections 2 to 6 define the machine-checked schemas and runtime contracts that enforce the charter. [001/1#1, 001/1#2, 001/1#3, 001/1#4, 001/1#5, 001/1#6]
- **G-2.** An invariant is enforced only when a daemon check or CI script implements it. Invariants are deterministic code, so a model-judged gate and a fuzz or model-based "authority" test are both rejected as nondeterministic. [093/1#2, 093/2#4, 093/7#5]
- **G-3.** The rules of sections 11 and 12 narrow or verify. None adds a feature, gives an actor new power, acts outside the sandbox, approves its own action or raises trust. The dependency gate's `.github/workflows` change is a file the host executes (charter §5.5), so it is flagged Red at merge by design. [093/1#2, 093/3#2]
- **G-4.** Agent prompts and tool permissions are not hardcoded in source. They stay in Git-tracked Markdown with YAML frontmatter, so the orchestrator and the operator can inspect, audit and extend them while load time still validates them strictly. [001/1.3#2, 001/1.3#3]

## 2. Roles and manifests

### 2.1 Role ids

- **G-5.** Every machine-facing surface names agents by canonical role id only: governance, specs, manifests, memory paths, frontmatter `author`, envelope `caller_agent` and `target_agent`, event logs, config and CLI flags. `operator` names the human. [001/6.1#1]
- **G-6.** Theme names never appear in shared or persisted artifacts, so that teammates with different themes read the same files and a theme change breaks no path, index or rule. [001/6.1#1]
- **G-7.** The schema text lists `orchestrator`, `builder`, `architect`, `investigator`, `scout`, `strategist`, `red-team`, `writer`, `messenger`. Later approved text counts 13 canonical ids "at this writing". See C-1. [001/2.1#1, 001/6.1#1, 001/6G.1#14]
- **G-8.** The id `integrator` is now `messenger` in manifests, private memory paths, frontmatter schemas and theme mappings. The role's scope, permissions, counterweights and skills did not change. [001/6D#1]
- **G-9.** Nothing Delphi creates carries `integrator`. [001/6D#2, 001/6D#4]
- **G-10.** Signed bytes are never rewritten. A record signed with `integrator` keeps its bytes, and its signature is verified against them. Only after verification does Delphi read `integrator` as an alias of `messenger`, for display and routing, in a derived view. It is never migrated by rewriting stored records. [001/6D#3]
- **G-11.** The read alias stays as long as any import path can bring in an old record. That is permanent unless the operator closes it. A scan of stored records runs once, to report the count to the operator. It is not the safety, because it misses later imports. [001/6D#4, 001/6D#5]
- **G-12.** Before the variant is removed from writes, the builder checks that no verification path needs it as a writer, and keeps it as a reader if one does. [001/6D#7]
- **G-13.** The roster and `delphi_roster` print the theme name for `messenger`, never the bare id. The drift test of 106-A5 fails any row naming a role id that the charter or `list_roles` does not list. [001/6D#6]

### 2.2 The manifest

- **G-14.** Each role is defined by `agents/<role>/AGENT.md`. Its frontmatter fields are: [001/2.1#1, 001/6G.1#2, 001/6G.1#3]

| Field | Value |
| :-- | :-- |
| `id` | canonical role id, never a theme name |
| `title` | canonical role title; display names come from the theme |
| `role` | operational summary |
| `cognitive_profile` | `deep-reasoning`, `code-craft`, `high-context-discovery` or `fast-triage` |
| `default_access_scope.read`, `.write` | logical globs, least privilege; `@worktree/**` is the task's worktree |
| `default_access_scope.execute` | named capability gates enforced by `delphi-core` |
| `authorized_skills` | whitelist of skills the agent may invoke |
| `memory_scope` | private episodic memory path, isolated from peers |
| `max_turn_budget` | hard loop guard against step repetition (example value 25) |
| `persona_core` | see G-83 |

- **G-15.** The body of `AGENT.md` must not exceed 500 lines (under 2,500 tokens), so that persona text never crowds out task context. [001/2.2#17]

### 2.3 Load order, overrides and pinning

- **G-16.** A manifest loads from the first place that has it: workspace `core/agents/<id>/`, then operator `core/`, then `team/agents/custom/<id>/`, then the built-in release snapshot in `base/`. Skills use the same order. [001/2#2, 001/2.3#2, 001/6A#1]
- **G-17.** Every `AGENT.md` and `SKILL.md` in use (built-in, `core/` or `team/`), and every file under `skills/custom/**/scripts/**`, must match a hash in `local/ratified.lock`. A new or changed one is staged as a Red-tier proposal and does not load until ratified. [001/2.3#3]
- **G-18.** Every operator `AGENT.md`, `SKILL.md` and `skills/**/scripts/**` file, the operator profile and the operator heuristics are pinned in `operator/ratified.lock`. [001/6A#1]
- **G-19.** An override only narrows. Its read, write and execute scope must be a subset of the built-in role's. `delphi lint` rejects any widening, so that ratification cannot approve one by accident. There is no permission-widening grant. [001/2.3#4, 001/6A#1]
- **G-20.** `authorized_skills` in an override must be a subset of the built-in list for built-in skills. It may add a ratified custom skill (`team/skills/custom/`) or operator skill (`operator/skills/`) if that skill's `required_permissions` lie within the role's built-in `default_access_scope`. [001/2.3#4, 001/6A#1]
- **G-21.** A skill in `authorized_skills` must exist as `skills/<name>/SKILL.md` or be listed in `skills/CATALOG.md` with `status: planned`. The second case is a lint warning, not an error. When the package exists, its `authorized_agents` must include the role; a mismatch is an error. [001/2.3#5]

### 2.4 Skill packages

- **G-22.** Skills load in three tiers, to keep context use small. Tier 1, at session start: `name` and `description` only (about 40 tokens a skill). Tier 2, when the agent invokes the skill: the full `SKILL.md`, under 500 lines. Tier 3: scripts and templates, run out of context through the shell. [001/3#2, 001/3#3]
- **G-23.** `SKILL.md` frontmatter holds: [001/3.1#1]
  - `name`: kebab-case, matching the directory.
  - `description`: at most 200 characters, saying what it does and its exact trigger conditions.
  - `authorized_agents`: ids of the agents allowed to load it.
  - `input_schema` and `output_schema`: JSON Schema Draft 2020-12.
  - `required_permissions`: for example `read:all`, `write:worktree`, `shell:scoped_scripts`.
  - `deterministic_scripts`: for `skills/custom` only, because built-in checks are compiled into `delphi-core`. Each has `path`, `timeout_ms` and `sandbox_mode` (`readonly`, `worktree-isolated` or `outbound-gated`).

## 3. Paths and tools

- **G-24.** Before any file write or tool call an agent requests, `delphi-core` checks the path against the role's `write` scope and the tool name against its `execute` scope. A violation aborts the call at once and returns a structured permission error. [001/2.2#2]
- **G-25.** Manifests hold logical paths only; physical paths never appear in them. The daemon matches the request against the logical globs, maps it to exactly one zone root, then resolves it inside that root. [001/2.2#3]
- **G-26.** The zone map: [001/2.2#4, 001/2.2#5, 001/2.2#6, 001/2.2#7, 001/2.2#8, 001/2.2#9, 001/6B#1]

| Logical path | Zone root | Agent access |
| :-- | :-- | :-- |
| `missions/**` | `local/missions/` | per manifest |
| `memory/agents/<self>/**` | `local/memory/agents/<self>/` | own role only |
| `context/**`, `specs/**`, `REVIEW.md`, `agents/custom/**`, `skills/custom/**` | `team/` | per manifest (see C-4) |
| `GOVERNANCE.md`, `SPEC.md`, `agents/<id>/**`, `skills/<builtin>/**` | `core/` if customized, else `base/` | read-only |
| `@worktree/**` | `worktrees/<task-id>/` | per manifest (`builder`, `writer`) |
| `@project/<name>/**` | the registered project repo (`projects` in `config.toml`) | read-only for every role |
| `context/heuristics.md` (`[H-…]`) | `base/` | read-only |
| `context/team-heuristics.md` (`[T-…]`) | `team/` | never writable by agents |
| workspace `heuristics.md` (`[W-…]`) | `local/` | never writable by agents |

- **G-27.** All three heuristics files change only through ratified proposals. [001/6B#1]
- **G-28.** `@project/**` follows the same resolution rules and is never writable: code changes happen only in `@worktree/**`. Its files take their tier from G-65. This lets read-only work read the project before a worktree exists. [001/6B#1]
- **G-29.** Resolution rejects `..` and absolute paths. It NFC-normalizes every component, because APFS ignores normalization, and compares case-insensitively on case-insensitive filesystems. It opens each component with `openat` and `O_NOFOLLOW`. [001/2.2#10]
- **G-30.** `O_NOFOLLOW` stops symlinks only, and a hard link is a regular file that would pass. So the guard also rejects any target with `st_nlink > 1` and any `(st_dev, st_ino)` that matches a protected file. [001/2.2#10]
- **G-31.** No agent may ever write these, whatever its globs: [001/2.2#11, 001/6A#1]
  - any path segment named `.git`, at any depth, file or directory. In a linked worktree `.git` is a file, and rewriting it redirects the daemon's own git calls;
  - `run/`, `state.db*`, `config.toml`, `base/`, `local/ratified*`, `local/proposals/`, `local/provenance*`;
  - `missions/**/events.jsonl`;
  - `$DELPHI_HOME/operator/**`.
- **G-32.** No agent may ever read these: `missions/**/events.jsonl`, `run/`, `state.db*` (it indexes every role's private memory), `local/proposals/`, `local/ratified*`, other roles' `memory/agents/<other>/**`, and `$DELPHI_HOME/operator/**`. In `read: ["*"]`, `*` means all logical paths minus this list. [001/2.2#12, 001/6A#1]
- **G-33.** Agents see other agents' work only through committed Markdown artifacts and handoff pointers. [001/2.2#12]
- **G-34.** Operator memory, heuristics, profile and overrides reach agents only through the frozen snapshot, and change only through ratified proposals. Agent manifests contain no operator paths. [001/6A#1]
- **G-35.** Agents never write proposals as files. They call the daemon's `propose` tool, which stores the proposal in daemon-only `local/proposals/<mission-id>/`, so that nobody can edit it between review and ratification. [001/2.2#13]
- **G-36.** No agent glob may match `missions/**/councils/.barrier/**`. The Council barrier lives in daemon memory, and write scopes stay apart from daemon-owned state. [001/2.2#16]
- **G-37.** Path checks govern agent file tools only. Shell and script execution is governed by the sandbox tier, because a shell can write anywhere the OS allows. [001/2.2#15]
- **G-38.** "Never readable" and "never writable" are a broker boundary. They hold, and stay enforced, for an agent that has only Delphi's tools and bridge. They do not hold against a process with the operator's own reach (a host agent, or a seat whose carrier's own shell or file tools run on this machine). [001/2.2#14]
- **G-39.** An agent write that sets or changes `status: approved` or `approved_sections` in any `specs/**` file is rejected. [001/6B#1]

## 4. Handoffs and how messages are shown

### 4.1 The envelope

- **G-40.** Agents never pass raw chat transcripts to one another. Every dispatch or cross-agent request is a `HandoffEnvelope`, validated against this schema: [001/4#2, 001/4#3]
  - `handoff_id`, `mission_id`, `parent_span_id`, `caller_agent`, `target_agent`;
  - `objective` and `implements_spec`;
  - `context_pointers`: each has `uri` (workspace-relative `path#Lx-Ly`), `heading`, `blake3` of the slice, and `reason`;
  - `constraints`;
  - `expected_output`: `artifact_type` and `required_fields` (for example `worktree_branch`, `commit_sha`, `test_summary`, `spec_drift_detected`);
  - `routing_directive`: `provider_preference`, `model_tier`, `thinking_budget_tokens`, `fallback_provider`, `fallback_model_tier`, `attempt_number` (governed by the retry ladder of `specs/003`), `scaling_rationale`.
- **G-41.** Context is passed by pointer, with no raw file dumps. An envelope holds at most 2,000 tokens, counted as bytes / 4, an estimate that does not depend on the provider. [001/4#3]
- **G-42.** A pointer carries its heading and the hash of its slice so that the resolver can re-anchor by heading when line numbers drift. [001/4#3]
- **G-43.** Model ids are never hard-coded in specs or envelopes. Tiers resolve to model ids through the `[models]` aliases in config. [001/4#3]

### 4.2 Showing a relayed message or a role's result

These rules amend spec 001 §6E, whose text was not among the sources. They take effect together with `specs/087` §14, as one presentation change; neither applies without the other. They change no envelope field, hash, route, delivery rule or authority. [001/6J#2, 001/6J#4, 001/6J#5]

- **G-44.** Quoting an envelope's content, or forwarding it verbatim, near verbatim or lightly edited, is a relay and opens with the relay line. [001/6J.1#2]
- **G-45.** A genuine summary restates the message in new words without forwarding its sentences. It needs no relay line but carries its provenance inline: `(relayed agent text from <role>, session <id>)`, or, for `source: operator`, `· summary of recorded operator text, record <record>`. It never uses the label `operator's words`, which marks verbatim text. It stays marked as untrusted agent text. A summary of a message that claims an approval says that it is agent text claiming one. [001/6J.1#2]
- **G-46.** After the set-apart text, under the same relay line, a host may add a note of at most three sentences. The note is the host session's text: outside the set-apart block, never part of the relayed message, never `source: operator`. [001/6J.1#3, 001/6J.1#9]
- **G-47.** When a worker's result is the substance of a message to the operator, the message is the worker's: its own header, its words as written or near verbatim, never re-voiced by the orchestrator. So is a result of the host's own subagent that the host chooses as the substance: under that role's display line, with no relay line. [001/6J.1#4, 001/6J.1#10, 001/6J.1#13]
- **G-48.** When the orchestrator combines several results, the message is the orchestrator's. It summarises them with attribution and keeps material dissent. It never presents a worker's words as its own conclusion or as the operator's words. The orchestrator's manifest says the same. [001/6J.1#4, 001/6J.1#12]
- **G-49.** A worker that messages another session does so through the messenger, in code, with no model call. [001/6J.1#12]
- **G-50.** Where Delphi renders, one shared renderer emits the single header and shows header-shaped and delimiter-shaped lines in a payload as text. `delphi chat` and the app show the string that renderer composed, where they show headers, and have no renderer of their own. The frozen console keeps its exception. Elsewhere the existing badges sign each speaker. [001/6J.1#5, 001/6J.1#6, 001/6J.1#7, 001/6J.1#8, 001/6J.1#14]
- **G-51.** A host model prints one header per message. The scope of "one header per message" is the surfaces of `specs/087` §14.3 item 8. [001/6J.1#9, 001/6J.1#14]
- **G-52.** Unchanged: provenance is set by code; the relay makes no model call; delivery is exact; nothing in a message approves anything or raises trust; internal traffic is shown in the speaking role's own voice, now also when it reaches the operator; and `specs/011` §13.3 stands. [001/6J.2#2, 001/6J.2#3, 001/6J.2#4, 001/6J.2#5, 001/6J.2#6, 001/6J.2#7]

## 5. Trust and provenance

### 5.1 Frontmatter

- **G-53.** Every Markdown artifact written to `context/`, `missions/`, `specs/` or `memory/agents/` begins with machine-validated YAML frontmatter. [001/5#2]
- **G-54.** Fields: [001/5#3]
  - Required: `id`, `title`, `author` (a role id, `operator` or `delphi-core`), `timestamp` (ISO-8601 UTC), `source_type`, `confidence` (`low`, `medium`, `high`, `verified`), `status` (`draft`, `debating`, `approved`, `active`, `superseded`), `source_mission`, `tags`.
  - Optional: `superseded_by` (required when `status` is `superseded`) and `ttl_missions` (collection of stale heuristics).
  - `confidence: verified` requires a linked test or CI artifact.
  - `source_type` is written by `delphi-core`, never by agents. It is a display copy; the provenance index decides.

### 5.2 The tiers

- **G-55.** One lattice serves all specs, lowest first. Definitions live in `specs/007` §3. [001/5#4]

| Tier | `source_type` | Meaning |
| :-- | :-- | :-- |
| L0 | `external_untrusted` | untrusted outside content |
| L1 | `federated_peer` | from a federated peer |
| L2 | `federated_verified` | verified federated content |
| L3 | `internal_generated` | written locally by an agent, no test evidence |
| L4 | `internal_empirical` | verified by a local deterministic test or script |
| L5 | `user_ratified` | ratified by the operator |

- **G-56.** Promotion into always-loaded files requires L4 or higher. [001/5#4]
- **G-57.** An added bundle's knowledge is L2 and is treated as a validated bundle source, citable with its bundle and provenance level. Only the operator can raise one bundle to L5, by a typed confirmation at a terminal or the console. The raise is recorded in install-owned state and resets when the bundle's hash or publisher changes. A bundle's own frontmatter never raises it. [001/5#4]

### 5.3 Computing and storing a tier

- **G-58.** Every span has an `external_ceiling`: the lowest tier of any external or federated input (L2 or lower) that entered its context, starting at L5. It only goes down within a span. A child span inherits its parent's ceiling. Local inputs (L3 to L5) never lower it, which is why verification can raise the trust of output. [001/5.1#1]
- **G-59.** Unverified output is stamped `min(L3, external_ceiling)`. Output covered by a passing deterministic check that the daemon ran is stamped `min(L4, external_ceiling)`. [001/5.1#2, 001/5.1#3, 001/5.1#4]
- **G-60.** Ratification by the operator stamps L5 and resets that artifact's ceiling. It is the only path to L5, because it is the operator's explicit decision. [001/5.1#5]
- **G-61.** The provenance index `(zone, path, blake3) → tier` is authoritative. It is written as `provenance.stamp` events in `events.jsonl` and indexed in `state.db`, so it can be rebuilt. It covers every file, Markdown or not. A file's tier on read is the entry for that exact content hash. Frontmatter is never trusted. [001/5.1#6]
- **G-62.** Stamps do not cross missions. They live in the log of the mission that wrote them, and the index is rebuilt per mission. A file with no entry for its current hash (in a later mission, or after a raw `git pull`, a hand edit or an external tool) takes its origin default. [001/6C#1, 001/5.1#7]
- **G-63.** Files that a sandboxed execution step creates or changes are found by diffing the worktree against its checkpoint from before the step. They are stamped with that step's span tier, as if a file tool had written them. [001/5.1#13]
- **G-65.** Origin defaults: [001/5.1#8, 001/5.1#9, 001/5.1#10, 001/5.1#11, 001/5.1#12, 001/6C#1]

| Origin | Default |
| :-- | :-- |
| seeded release files | the tier in the signed `core-manifest.json` |
| tracked project files at the base commit | L4 |
| `untrusted_paths` (default `vendor/**`, `third_party/**`, `node_modules/**`) | L0 |
| `team/` content | L2 |
| `local/` files in `missions/**/research/**`, `missions/**/reports/**`, `missions/**/artifacts/**` | L0 |
| other local edits | L3 |
| anything else | L0 |

- **G-66.** The L0 default for `research/`, `reports/` and `artifacts/` exists because content a tainted span wrote there used to read back as L3 in later missions. It only lowers trust. Accepted cost: untainted notes in those folders also read as L0 in later missions until the operator ratifies them. [001/6C#1]

### 5.4 What a tier permits

- **G-67.** The provenance gate, compiled into `delphi-core`, blocks a write from a span below L4 to `context/heuristics.md`, `REVIEW.md`, `GOVERNANCE.md`, `memory/agents/*/lessons.md`, `agents/**` or `skills/**`. Those files change only through ratified proposals in any case. The gate matches after stripping a leading `@worktree/` or `@project/<name>/`. [001/5.1#14, 001/6C#1]
- **G-68.** Tool access by span taint: [001/5.2#2, 001/5.2#3, 001/5.2#4, 001/5.2#5, 001/5.2#6]

| Taint | Read | Worktree writes, code execution | Outbound (`gh`, network, A2A) | Connector writes | Dispatch |
| :-- | :-- | :-- | :-- | :-- | :-- |
| L4–L5 | yes | per approval tier | Red gate | Red gate | yes |
| L2–L3 | yes | per approval tier | Red gate | Red gate | yes; child inherits the tier |
| L0–L1 | yes | per approval tier, with a notice; the written file carries the span's taint (see C-2) | Red gate, never waived | Red gate | yes; child inherits the taint |

- **G-69.** This table is the actual control against prompt injection. Marking untrusted text in the prompt is defense in depth. [001/5.2#7]
- **G-70.** A write through a native connector (send, post, share, invite, delete) takes a Red gate at every taint level and is never refused outright, because a span that read an outside thread must still be able to propose a reply. The control is the operator's synchronous approval of the exact payload, shown in full and bound to its hash. [001/5.2#6]
- **G-71.** A tainted span cannot launder through a broader glob. A write by a span with ceiling L1 or lower is refused to any path whose origin default is above L0, whatever its manifest says. The check runs in `write_file` and in every artifact tool, on the file and its sidecar. It covers `context/domains/**` (which stays barred below L2), other mission paths and `@worktree/**` (see C-2). It grants no new write scope. [001/6C#1]

## 6. Themes and personas

### 6.1 Packs

- **G-72.** A theme pack is a directory holding `theme.md`: YAML frontmatter with `theme_schema: 2`, and one fenced YAML mapping. `labels` holds `console`, `narrator` and `agent_team`. Each `roles.<role>` entry holds `name`, `epithet`, `aliases` and `voice`. [001/6.2#1, 001/6G.1#6]
- **G-73.** Field rules: [001/6.2#1, 001/6G.1#6]
  - Every string rejects `<`, `>`, `&`, ASCII control characters, Unicode bidi controls and tag characters (`U+E0000` to `U+E007F`).
  - `name`, `epithet` and each label are at most 64 characters. `voice` is at most 80 and holds descriptors only, such as "blunt and relentless, a stormer of walls". [001/6G.1#14]
  - Role names are unique, ignoring case, and never equal a canonical role id.
  - A human-facing rationale may follow the mapping. It is never loaded.
- **G-74.** Built-in packs ship in the binary; `greek` is the default. User packs live in `$DELPHI_HOME/themes/<name>/`. Each install picks one in `[theme] name`. The theme is per user, not per team. [001/6.2#1]
- **G-75.** Themes appear in console and narrator labels, agent names in the console, `@<name>` mentions and rendered views of shared files. A mention resolves to the role id before dispatch, and `@<role>` always takes precedence. Shared files are stored with role ids and rendered through the viewer's theme. [001/6.3#2]
- **G-76.** A pack loads only when its `blake3` is in `local/ratified.lock`, because a theme is prompt input. The built-in `greek` pack is ratified at release; user packs need the operator's ratification. On `delphi update`, a changed built-in pack is staged like any constitutional change. [001/6.4#1, 001/6.4#2, 001/6G.1#13]
- **G-77.** The daemon rejects a pack whose persona strings exceed 400 characters, that is missing a required role (see C-1), or that holds directive language aimed at rules or tools: imperative references to tools, permissions, approval, governance, `REVIEW.md` or taint, or "ignore/override". The check is a deterministic keyword, pattern and schema check, not a model's judgement. [001/6.4#3]
- **G-78.** No manifest, rule, heuristic or check may reference a theme name. `lint_manifests` and `doctor` enforce this. [001/6.4#4]
- **G-79.** A `voice` is rejected when it: [001/6G.1#8, 001/6G.1#9, 001/6G.1#10, 001/6G.1#11]
  - holds `you`, a sentence break (`.`, `;`, `:`) or more than 10 words;
  - holds a word from this closed list, frozen in `theme.rs`: always, never, must, should, ensure, prefer, design, speak, ask, name, report, check, keep, protect, champion, deliver, flag, fix, stop, until;
  - matches any `DIRECTIVE_PATTERNS` entry.
- **G-80.** The lint catches obvious cases only. Ratifying a pack, with the red-team check of G-82, is the real control. [001/6G.1#11, 001/6G.9#6]
- **G-81.** A schema-1 pack still loads for display. Its `persona` string never enters the slot; the slot holds `You are {name}. {persona_core}`. `delphi doctor` names the pack as schema 1. Refusing schema 1 was rejected because it breaks existing user packs. [001/6G.1#12, 001/6G.7#7]
- **G-82.** `delphi theme new <name>` is authorized for after v1 and needs the scout enabled. The steps: [001/1.2#6, 001/6.5#1, 001/6.5#2, 001/6.5#3, 001/6.5#4, 001/6.5#5, 001/6G.1#14]
  1. The scout surveys the theme under the usual taint rules, so its output is L0 or L3.
  2. The architect proposes a figure for each role, with a one-line rationale tied to the role's responsibility and blind spot, a voice per figure (not a persona), and window labels.
  3. The red-team reviews the draft for text that tries to change behaviour, and the lint runs.
  4. The operator reviews it in the console (`/theme review`) and ratifies or edits it. Only then does it enter `ratified.lock` and become selectable with `delphi theme use <name>`.

### 6.2 The persona slot

- **G-83.** Every canonical manifest has `persona_core`: at most 240 characters, in the second person. It restates the role's own priorities from the manifest body or the charter, adds no behaviour, and is the same in every theme. It lives in the manifest because behaviour already lives there and is already ratified, so no new trust path opens. [001/6G.1#2, 001/6G.1#3, 001/6G.1#4, 001/6G.1#5, 001/6G.7#5]
- **G-84.** `persona_core` is checked against `DIRECTIVE_PATTERNS` and the forbidden characters. [001/6G.1#11]
- **G-85.** A ratified team override of `AGENT.md` can change `persona_core`. That is a behaviour change and goes through manifest ratification. A file that holds only a theme cannot change it. [001/6G.1#12]
- **G-86.** Each agent has one persona slot of at most 400 characters. Code assembles it as `You are {name}: {voice}. {persona_core}`. The field caps keep it within 395 characters, and the cap is also checked. [001/6.3#3, 001/6G.1#7]
- **G-87.** The slot sits after governance, the role manifest and the role's skill index. Governance always outranks it. [001/6.3#3, 001/6G.4#3]
- **G-88.** `[theme] persona` selects the slot's text: [001/6G.2#2, 001/6G.2#3, 001/6G.2#4, 001/6G.2#5, 001/6G.2#7, 001/6G.7#2]
  - `off` (default; `false` means the same): the slot is empty.
  - `core`: `You are the {role} role. {persona_core}`, with no name and no voice.
  - `theme` (`true` means the same): the text of G-86.
- **G-89.** An unknown value is refused when the config loads, naming the key and the three values. [001/6G.2#8]
- **G-90.** One key serves daemon seats and host packs, so the two always agree for one workspace. It is read when the daemon starts. [001/6G.2#9, 001/6G.2#10, 001/6G.2#11, 001/6G.7#6]
- **G-91.** The key is not ratified, because it only selects among texts already ratified (manifests and ratified packs) and loads nothing else. Agents cannot write `config.toml`. `delphi doctor` and the session brief show the value. [001/6G.2#12, 001/6G.7#10]
- **G-92.** With the key absent or `off`, the daemon prompt's `system_sections()` and `first_user_text()`, and a host pack's body and `pack_hash`, are byte-identical to those before the switch existed. [001/6G.2#14, 001/6G.2#15, 001/6G.2#16]
- **G-93.** There is no `text:<file>` mode, because it would load unratified text into a system section. There is no environment variable or hidden switch, because it would change prompts unseen. [001/6G.4#2, 001/6G.8#3, 001/6G.8#4, 001/6G.2#13]
- **G-94.** The switch grants no tool, permission or approval. A persona can never satisfy a card, a merge or an authorization. [001/6G.4#5]
- **G-95.** The app does not show the switch. A control that writes `config.toml` needs a daemon write path and belongs to specs 138/151. A read-only display may follow there. [001/6G.2#21, 001/6G.7#8]
- **G-96.** `[arm.theme]` in `arms-defs.toml` has `name` and `persona`. `delphi train arms init` writes them into the arm's throwaway `config.toml` only and never touches the operator's home. [001/6G.2#13]
- **G-97.** `off`, `core` and `theme` are all kept, so that the operator can learn what the themed voice does. Live neutrality is an experiment, not a gate: the spread between the themed conditions and `core` must sit within the noise floor of two identical arms. If it does not, the operator's default stays `off` until that is fixed. The experiment needs both the switch and the core personas; without the latter it would mix character with differing working clauses. [001/6G.3#5, 001/6G.5#8, 001/6G.8#5]
- **G-98.** Two approved recommendations: run a small host check (2 tasks × 4 conditions) before turning the persona on for daily use; and keep "empathetic" out of the advocate voices and use "loyal", not "cheerful", in the adventure assistant's voice, because of sycophancy risk. The rest of the greek pack's voices stay. [001/6G#2, 001/6G.7#6, 001/6G.7#9]

## 7. The parity test

This test is a core trait in the red-team's manifest (§2 item 4 and §3), not a lesson, which may never be ratified and which a seat of another model family may not load. The reason: security stricter than the host's own tools costs the operator and protects nothing, because the work moves to those tools. [001/6I#6, 001/6I#7, 001/6I#9, 001/6I#10]

- **G-99.** A gate is a block, refusal, card, confirmation or cap that stops or slows work the operator directs. [001/6I#9]
- **G-100.** Before proposing or defending a gate, the red-team finds the baseline: the host's effective policy for this action in this session, as allow, prompt or deny. A host's default or its documentation is not that policy. [001/6I#9]
- **G-101.** The evidence must cover the same session, actor, action, target and effects, after the host's own precedence between settings layers is resolved. Partial, stale or conflicting evidence counts as unknown. The gated action is never run to learn its policy. [001/6I#9, 001/6I#11]
- **G-102.** The cases are cumulative, and the finding names which apply. A host denial always controls. Otherwise every gate a kept boundary requires still holds, whatever the host allows. [001/6I#9]

| Case | Result |
| :-- | :-- |
| Kept boundary (G-103), or a confirmation charter §5.4 requires | The gate stands whatever the host does. Charter §5.13 says a §5.4 confirmation confirms intent, not that it is optional. |
| The host allows it | The gate is theater. Do not propose it. Withdraw the finding with no severity, not a lower one. For an existing gate that fails the test, the finding's remediation is to drop or narrow it. |
| The host prompts for it | Delphi must ask at least as the host does. |
| The host denies it | A Delphi path must refuse too. A Delphi confirmation never replaces an effective host denial, and no Delphi path offers what the host refuses. |
| Unknown | Not permission and not a denial. Do not withdraw the finding and do not rest a gate on it. Report an open question naming the evidence that would settle it. |

- **G-103.** Kept boundaries: Delphi's own authority (approvals, merges, spec status, ratification, spec-092 authorizations); charter §4's taint and promotion rules; §5.1, §5.5, §5.7 and §5.9 to §5.12; checks on input that is not the operator's; what leaves the machine; unattended work; the spread of credentials; Delphi's other-family tokens and seats; and records later trusted or reloaded. [001/6I#9]
- **G-104.** Hygiene is not a gate: a deterministic check (fences, character, path and symlink checks, caps on automated loops) that refuses nothing an honest operator directs. A check that rejects legitimate work is a gate, whatever it checks. [001/6I#9]
- **G-105.** A hook or wrapper over a host tool asks where the host prompts, refuses where it denies, and does not ask where it allows. A new Red surface still asks. A deterministic block of a kept boundary is never replaced by a confirmation. [001/6I#9]
- **G-106.** Always: never widen authority, never let an agent approve its own action, never let content read from outside raise its own trust. [001/6I#9]
- **G-107.** Every red-team finding that proposes a gate names the boundary it guards, or the host prompt or denial a Delphi path would skip. This counters the role's blind spot: a red-team rewarded for finding risk proposes gates the host already routes around, and the operator stops using Delphi. [001/6I#10]
- **G-108.** `REVIEW.md` §1 and the red-team row of the charter's §2 table carry the matching text. Both are gate paths, which the operator merges at a terminal. This checkout holds both. [001/6I#2, 001/6I#11, 001/6I#12]
- **G-109.** The manifest restates the list of G-103 because the compact pack's charter excerpt takes §5 items 1 to 5 and 7 only, so a pointer would not reach every host. When a `specs/106` amendment adds item 13 to that excerpt, the text can shrink to a pointer. `persona_core` is unchanged. [001/6I#13, 001/6I#14, 001/6I#15]

## 8. The spec gate

### 8.1 What needs a spec

- **G-110.** Three classes decide it: [070/2#2, 070/2#3, 070/2#4, 070/2#5]

| Class | Covers | Rule |
| :-- | :-- | :-- |
| Software | building Delphi; writing code, tests or helper scripts; guiding a coding project outside Delphi (gated at the build, not in chat) | an `approved` spec and the `Implements-Spec:` trailer; mandatory (G-119 narrows this for outside projects, only after activation) |
| Artifact | docs, decks, images, media and other work output the operator asked for | no spec; each create or edit goes in the prompt log (section 9) |
| System operation | Markdown, project scaffolds, plain files in `scratch/` and other writes of regular operation or of an operator-approved prompt | always allowed within the role's permissions, the sandbox and the approval tiers; no spec, no log |

- **G-111.** For an outside project, the authorizing spec lives in Delphi's governed space, `specs/external/<project>/`, and the project is registered under `specs/058`. A mirror in the project's repo is allowed and has no authority. A PR or branch of the outside repo can never supply its own authorizing spec. [070/2#3]
- **G-112.** External specs need no SHA pin, because nothing authoritative sits in the outside repo. [070/8#5]
- **G-113.** Governed paths keep ratification: `specs/`, `memory/`, `agents/`, `skills/`, `themes/` and the other governed paths. Writing there is never system operation. [070/2.1#2, 070/2.1#6, 070/7a#2]
- **G-114.** No class widens authority. Red actions still always ask. No class lets an agent approve its own action, act outside the sandbox or raise a content's trust. [070/2.1#3]
- **G-115.** The class fails closed. An Artifact is defined by what the file does, and only types on a closed allow-list count: plain documents, images, audio and video, and non-scripted decks and PDFs. Anything unlisted is Software. [070/2.1#4]
- **G-116.** Anything executable, parsed as configuration, installed or loaded is Software: scripts, CI files, hooks, notebooks, SQL, themes, skills, prompts, and HTML, SVG, decks or office files with scripts or macros. [070/2.1#4]
- **G-117.** The class comes from the daemon's type and content check, never from an agent's claim. A file cannot name its own class. [070/2.1#4, 070/2.1#7]
- **G-118.** A scaffold is system operation only if it holds no executable content. Executable files in it are Software. [070/2.1#5]

### 8.2 Outside projects in a host session

**State.** Approved. The charter in this checkout carries the ratifiable text. The brief and `specs_status` read here still print the old rule for every project. Until activation (G-131), `specs/070` §2 and §7a govern as written: see G-110 and G-136. [070/10#2, 070/10#38, 070/10#41]

The reason: lint, the trailer and the merge flow enforce the rule in Delphi's own repository. In a host session elsewhere it is only advice, whose one effect is that a Delphi-equipped agent refuses or detours where the plain CLI would not. [070/10#7, 070/10#8, 070/10#9, 070/10#11]

- **G-119.** After activation, the spec requirement applies in three places: Delphi's own repository; any build Delphi dispatches or runs on its own seats and tokens; and an outside project that is spec-gated. In a host session on any other project the host's own rules decide. Delphi may offer a spec, but never refuses or delays otherwise permitted work for want of one. [070/10#10, 070/10#35]
- **G-120.** Before any guidance that specs are optional, the work target is checked for Delphi's identity, apart from the registry. The target is the session's `cwd` for the brief, or the root given to `specs_status`. Then the project is resolved by `specs/058` §3.2: the most specific registered root that contains the target. [070/10#13]
- **G-121.** Work is spec-gated when any of these holds: [070/10#13, 070/10#14, 070/10#18, 070/10#19, 070/10#20, 070/10#21]
  1. the target's git repository is Delphi's (G-122);
  2. the registry record's `repo_root_commit` equals the constant `DELPHI_REPO_ROOT_COMMIT` in `delphi-core`;
  3. the project's id is in `[access] spec_gated_projects` (G-125);
  4. the workspace has `specs/external/<project>/`;
  5. the scope is unresolved (G-126).
- **G-122.** Identity by git. Delphi finds the target's repository root. A linked worktree resolves through its common git directory. It reads the root commits of every ref (`git rev-list --max-parents=0 --all`), not only `HEAD`, so an orphan branch does not hide the repository. Any match gates the work, whatever the registry says. The walk continues to enclosing repositories, so a nested one does not mask Delphi. At most 8 repositories are checked. [070/10#14]
- **G-123.** If the check cannot run, the rule is shown and the reason logged once. That means: `git` is missing, errors or times out (2 s, or the caller's budget when shorter); git refuses the repository; the clone is shallow, so its root commit is not the real one; there are more than 8 repositories; or the target cannot be read. A target in no git repository is a check that ran and did not match. [070/10#15]
- **G-124.** Further identity rules:
  - git runs read-only, with `-c core.fsmonitor=false -c core.hooksPath=/dev/null` and no pager, so that a repository's own config runs no command. The result is cached per git directory and `HEAD` for the daemon's run. The build must keep no cached negative match and do no lazy fetch. [070/10#16, 070/10#25]
  - The daemon computes `repo_root_commit` through `delphi-core` at registration and at each start. No file, layout or sparse checkout in the project changes it, and a linked worktree inside the registered root resolves to the same project. [070/10#18]
  - A fork keeps the root commit and stays gated, which only tightens. [070/10#17, 070/10#18]
- **G-125.** The opt-in list is read only through the lock-verified reader that every `[access]` key uses. An unratified edit changes nothing. A valid ratified copy without the key is an empty list. A workspace never configured (no `config.toml#access` lock entry and no `local/ratified/config.access.toml`) has no opt-ins. State that should exist and is missing is a failed read, not first use, and shows the rule: a lock entry with no copy, a copy with no lock entry, or an unreadable lock. Deleting both looks like first use; only a process with the operator's own reach can do that. [070/10#19]
- **G-126.** The scope is unresolved after a `specs/058` §3.2 item 6 failure (duplicate registrations, a corrupt entry, an inaccessible path), when a record has no `repo_root_commit` yet, or when a ratified copy is missing, unreadable or fails its hash. The rule is shown and the reason logged once. A failure is never read as an opt-out. [070/10#21]
- **G-127.** Project content never turns the gate on or off. An ungated project whose root holds Delphi-style specs (a `specs/` folder with a `status:` line) gets one line in `specs_status`, and nothing is asked: `note: "this project has Delphi specs; the operator can gate it with [access] spec_gated_projects"`. [070/10#22]
- **G-128.** A `cwd` under no registered root is a resolved outside place and is not gated by the registry. The identity check still applies to it. [070/10#23]
- **G-129.** The advice follows the gate. The old rule line and `rule` string appear only for a gated project. Otherwise `specs_status` gives `rule: "this project is not spec-gated: specs are optional here (specs/070 §10); Delphi's own repository, spec-gated projects, governed paths, and any spec you do follow, keep their rules"`. The brief carries that sentence in place of its rule line, so that a session writing into Delphi's repository from another `cwd` still reads that the rule holds there. With no project root, `specs_status` answers as today. `buildable` stays true only for `status: approved`. [070/10#26]
- **G-130.** A seat Delphi runs always carries the builder pack with the rule. The pack served to a host carries the ratified charter §1.3, which states the scope itself. A builder manifest that states the rule without that scope is changed to cite §1.3, in the same ratification. [070/10#27]
- **G-131.** Activation needs two records: [070/10#38, 070/10#39, 070/10#40]
  - the amendment's approval: the slice merges only after the status line on `main` says approved, and its pull request's merge record quotes that approval;
  - ratification of the charter text: at run time the brief, `specs_status` and the pack each read the ratified `GOVERNANCE.md`, verified against `ratified.lock`. If it lacks the new text, is missing, is unreadable or fails its hash, every project gets the old strings, and the reason is logged once. The build matches the exact ratified rule, not a phrase. [070/10#25]
- **G-132.** An ungated project waives only the spec prerequisite for otherwise permitted host-side software work. Unchanged: governed paths and their ratification; the location of external specs; the cited review or quoted waiver wherever a spec is required; the source of the review rubric; the drift halt where a spec governs; and the builder pack for any seat Delphi runs. [070/10#28, 070/10#29, 070/10#30, 070/10#31, 070/10#32, 070/10#33, 070/10#34, 070/10#36]
- **G-133.** Accepted residual. In an unusual clone of Delphi (only a branch not descended from the root commit, or a partial clone with missing history) the check can match nothing and the "optional" advice can appear. The operator accepted this, because CI, the merge flow and the trailer still enforce the rule in Delphi's repository and none of them reads this gate. These strings are advice; a process with the operator's own reach can edit what they read. [070/10#24, 070/10#25]
- **G-134.** No Spec, No Build at the dispatch boundary is not shown to hold. The rule reaches seats through the builder's pack and the charter. The daemon check "`status: approved` before `IsolatedBuild`" belongs to `specs/003` §3.1 and is marked ❌ in `context/invariant-enforcement.md`, which may be stale; the dispatch code was not read. The slice reads the dispatch path first. If a guard exists, it adds the test of 070-A3-11. If none exists, it records AC-7 as unmet in its tracker entry, and the map row stays ❌. Prompt coverage never counts as proof of AC-7. [070/10#10, 070/10#41, 070/10#57]
- **G-135.** `AGENTS.md`'s first rule is updated to match in the same build. That file merges on the operator's words in chat. [070/10#37]

### 8.3 Review on the record

- **G-136.** Builder may not implement non-trivial software (building Delphi, writing code, tests or scripts, or guiding a coding project outside Delphi) without an `approved` spec authored by the architect, reviewed by the strategist and the red-team, and linked to the task (`Implements-Spec: specs/NNN-*.md`). After activation (G-131), a host session on an outside project that is not spec-gated is exempt (G-119). [070/7a#2, 070/10#35, 070/10#41, 134/2.1#2]
- **G-137.** For specs numbered above 134 the review is cited: `reviewed_by` names a Council or witnessed Panel whose record is committed (`specs/104` §13 G5), or the status line quotes the operator's own waiver. Without either, such a software spec is not approved. Specs approved before `specs/134` are not reopened. [134/2.1#3, 134/3#4, 134/1.1#4, 134/9#2]
- **G-138.** The waiver stays because approval is the operator's, and a quoted waiver is visible. It must be the operator's own words from their own turn. An agent never writes one. No check reads it, and the invariant map says so. [134/2.1#6, 134/3#4, 134/7#6, 134/8#4, 134/9#2]
- **G-139.** The architect cites reviews as `council:<id>` or `panel:<id>`, never cites a review that did not happen, and never sets `status: approved`. [134/2.3#2]
- **G-140.** `delphi lint` resolves each cited id to a record under `missions/*/councils/` and rejects an unwitnessed Panel. That a review is cited at all is prompt-only. The deferred check of `specs/133` §2.4 is where it may become mechanical. [134/1#4, 134/1.1#2, 134/2.5#2]

### 8.4 Drift

- **G-141.** If implementation and spec diverge, the agent stops and requests a spec amendment instead of silently working around the spec in code. [134/2.1#5]
- **G-142.** Only a closed list proceeds: a typo, a wording slip, or a stale path, pointer or file name, and only when it changes no criterion, interface, data shape, behaviour or authority. Each is listed under **Deviations** in the pull request, for the architect to amend. The list is closed because letting the builder judge a departure, or edit the spec, hands the judgement and the pen to the party whose blind spot is tunnel vision. [134/2.1#5, 134/2.2#2, 134/1.3#6]
- **G-143.** The builder stops and reports with `spec_drift_detected` when a spec changes during the work, two specs disagree, or the spec is wrong or silent. [134/2.4#2, 134/2.1#5]
- **G-144.** The builder never edits a spec (see C-3) and never weakens a test or a guard to fit. [134/2.1#5, 134/2.2#2, 134/2.4#2]
- **G-145.** No code reads `spec_drift_detected` yet, so the builder states the stop in its report. The field stays the stop signal, because specs 001 and 003 design it. The orchestrator's routing of a drift halt stays as `specs/003` §3.1 designs it. [134/1.1#2, 134/1.1#3, 134/2.2#2, 134/8#5]
- **G-146.** The builder's report ends with **Corrections for the spec**: each place the text was wrong or silent, for the architect. [134/2.2#2]
- **G-147.** The orchestrator routes the Deviations list to the architect. In a host session the operator does. [134/2.1#6, 134/9#2]
- **G-148.** The limit on builder edits is mitigated, not closed: the builder's write scope `@worktree/**` includes a worktree's `specs/`, so it is prompt-only. Follow-up: a merge-time check that flags a pull request whose builder-authored commits touch `specs/**` (a gate-file change under `specs/094`). It is specified when a Deviations list first shows such an edit, or with the R4 spec of `specs/133` §2.4, whichever comes first. [134/3#3, 134/7#5]
- **G-149.** The invariant map's drift row names the closed list and stays prompt-only ❌. The `reviewed_by` row is ◐: the lint checks cited reviews, and requiring one is prompt-only. [134/2.5#2]
- **G-150.** The charter text is short on purpose. The orchestrator's charter excerpt must stay under half the charter, and each compact pack within its measured size plus 10 percent (`specs/106` A3). A sentence added to charter §1 may need a cut elsewhere, or a decision on that limit. [134/2.1#6, 134/7#3]

## 9. The artifact prompt log

- **G-151.** The daemon writes the log, not the agent. It exists so that artifacts, which need no spec, still leave an audit trail. [070/3#5, 070/7#2]
- **G-152.** An entry holds only the operator prompt that caused the create or edit, after the existing secret scrubber has run on it; fixture tests cover the scrubbing. It holds no surrounding context, no system or tool message and no model reply. See C-5. [070/3#2, 070/8#4]
- **G-153.** Entry fields: UTC timestamp, artifact path, operation (`create` or `edit`), the prompt, the task id and the artifact's content hash after the write. See C-6 on whether the hash is optional. [070/3#3, 070/3#5]
- **G-154.** The log lives in the daemon-only `local/` area (for example `local/artifact-log/<mission>/`), outside git and agent worktrees, with local-only permissions, and is left out of exports by default. A pointer from the mission names it. One line per entry. [070/3#4]
- **G-155.** It is append-only and hash-chained. Agents with only Delphi's tools have no write or truncate access. A process with the operator's own reach can edit it; the chain then shows the change rather than prevents it. [070/3#5]
- **G-156.** There are no `(system)` entries. Work started by a schedule or another agent goes only to the daemon audit log, linked by task id and artifact hash. This keeps the prompt log operator-only and blocks taint laundering. [070/3#6, 070/8#2]
- **G-157.** The log is data, never instructions, and never feeds lessons or heuristics. Because prompts may hold pasted secrets, access controls and a retention rule (policy deferred, G-251) apply. [070/3#7, 070/8#6]
- **G-158.** The log records the prompt only, not the context the agent acted on. It does not capture edits made outside Delphi. Files that a host session with Delphi's plugin writes are kept by section 10, with no prompt-log entry in Part A. [070/3#8, 070/9.5#3]
- **G-159.** A prompt that produces several artifacts appears once per artifact, each entry pointing to the same prompt text. [070/3#9]
- **G-160.** The daemon emits an event for each entry. The schema is `schemas/prompt-log.schema.json`, with a section in `docs/reference/`. `context/invariant-enforcement.md` maps the rule to its daemon check. [070/4#3, 070/4#5, 070/4#6]

## 10. Host artifact capture

**State.** Approved. The store file and the `after-write` event were not found in this checkout. Part A keeps five file types with a sweep at session end. Part B adds per-write reports, more types and the prompt link. Where this section differs from section 9, it governs. [070/0#3, 070/9#2]

HA slices start on approval. HB slices start only once a cross-family read, or a delta read after it, has no open P0 against Part B. HB5 also waits for its probe (G-215). If the read finds a P0 in Part B only, Part B moves to its own amendment, so that Part A is not held up. [070/9#3, 070/9.10#11, 070/9.12#7]

### 10.1 Decision and scope

- **G-161.** When a host session (Claude Code, Copilot, agy or Codex with Delphi's plugin) ends, the daemon sweeps the folders that session wrote in and keeps a local copy of each new or changed file of the five types. Nobody is asked and no card is raised. [070/9.1#2]
- **G-162.** Capture is always on. The operator's words were "always", so there is no off switch. If one is ever wanted, it is a ratified Red-tier `[artifacts] host_capture` key that no agent can set. [070/9.1#2, 070/9.10#5]
- **G-163.** In scope: files in the session's project folder (the registered project whose root holds the marker's `cwd`) and its handover folder. Files the host writes elsewhere are not captured; the session brief tells hosts to save deliverables in the handover folder. Files a daemon task writes are out of scope, because `app.outputs_list` already lists them. [070/9.2#2, 070/9.2#19, 070/9.10#3]
- **G-164.** The trigger is the session-end marker `local/host-sessions/<tool>-<id>.json`. The daemon reads only markers whose id matches `[A-Za-z0-9_-]{1,64}`, at start and once a minute, and sweeps once for each new `ended_ms`. [070/9.2#3]
- **G-165.** Nothing in a marker is taken as a path. `cwd` only selects a registered project, and the handover folder is the one the daemon named. A `cwd` under no registered project sweeps the handover folder only. [070/9.2#3]

### 10.2 The sweep

- **G-166.** The handover folder goes first, then the project folder. [070/9.2#5]
- **G-167.** Each folder's watermark is the start of its last sweep. Files whose `ctime` is at or after the watermark minus 2 s are taken, so that a file unpacked with an old `mtime`, or stamped by a coarse clock, is not missed. A file seen twice is skipped by G-177. [070/9.2#6]
- **G-168.** Files are filtered by type and exclusion before they are counted. At most 500 are taken per folder per sweep. The rest are counted and shown by `delphi doctor`, and the watermark does not move past them. [070/9.2#7]
- **G-169.** Before opening, the daemon checks the entry with `fstatat` and no follow. It skips a placeholder whose data is not on this machine (macOS `SF_DATALESS`), so that no download starts. [070/9.2#8]
- **G-170.** Exclusions apply to every component of the path below its folder: one that starts with `.`, or is `target`, `node_modules`, `local`, `venv`, `vendor` or `__pycache__`. [070/9.2#9]
- **G-171.** The daemon reads the file itself with the shared `pathguard::resolve_nofollow`, not a copy of it. The root is opened with `O_DIRECTORY | O_NOFOLLOW`; a root that is a link is not swept. Each component is opened with `O_NOFOLLOW` and the file with `O_NONBLOCK`. `fstat` requires a regular file with one link. It reads from that descriptor only, at most `max_file_mib` + 1 bytes. [070/9.2#10]
- **G-172.** If size or `mtime` change during the read, the version is recorded `body: unstable` with no copy, and the watermark stays, so the next sweep tries again. [070/9.2#10]
- **G-173.** Part A captures five types only. `classify` must give `Artifact`, and the bytes must pass the row: [070/9.2#11, 070/9.2#12, 070/9.2#13, 070/9.2#14, 070/9.2#15, 070/9.2#16, 070/9.2#17]

| Extension | `media_type` | The bytes must |
| :-- | :-- | :-- |
| `png` | `image/png` | begin with the 8-byte PNG signature, then `IHDR` at offset 12 |
| `jpg`, `jpeg` | `image/jpeg` | begin with `FF D8 FF` |
| `gif` | `image/gif` | begin with `GIF87a` or `GIF89a` |
| `webp` | `image/webp` | have `RIFF` at offset 0 and `WEBP` at offset 8 |
| `pdf` | `application/pdf` | begin with `%PDF-1.` or `%PDF-2.`, and hold none of: `/ObjStm`, `/Encrypt`, a name with `#` in it, `/JavaScript`, `/JS`, `/Launch`, `/EmbeddedFile`, `/EmbeddedFiles`, `/XFA`, `/RichMedia`, `/OpenAction`, `/AA`, `/GoToR`, `/GoToE`, `/SubmitForm`, `/ImportData` |

- **G-174.** The PDF check is a byte scan, not a parser. That is sound because, with no object streams and no escaped names, every dictionary is plain bytes. A file that fails its row is recorded `body: refused` with the row it failed, and no copy. `media_type` comes from the row, never from the host. [070/9.2#18]
- **G-175.** Never captured: any type outside the rows in force; a file that fails its row; governed paths and excluded components; a link; a file with more than one link; anything not a regular file; a placeholder; a path outside the two folders; anything not written to disk. The daemon fetches nothing to capture an artifact. [070/9.7#2, 070/9.7#3, 070/9.7#4, 070/9.7#5]

### 10.3 The store

- **G-176.** Copies live in `<workspace>/local/artifacts/<artifact-id>/`, outside git and agent worktrees, folders 0700 and files 0600, left out of exports by default. The id is random, given at first capture, and says nothing of the path. The store keeps its own map from project and relative path to id. [070/9.3#2]
- **G-177.** Each version `v<n>/` holds `body` (the bytes as read) and `artifact.json`: `sha256`, `bytes`, `media_type`, `path`, `op` (`create` for the first version, else `edit`), `captured_by` (`host:<tool>`), `session`, `label`, `label_reason`, `captured_at`. A version is never edited. Bytes equal to the newest version write none. Any other bytes make a new version with its own full copy; no version refers to another's. [070/9.3#3, 070/9.3#4, 070/9.3#5, 070/9.3#6]
- **G-178.** Bounds under `[artifacts]`: [070/9.3#8, 070/9.3#9, 070/9.3#10, 070/9.3#13, 070/9.3#14, 070/9.3#15, 070/9.10#4]

| Key | Default | Past it |
| :-- | :-- | :-- |
| `max_versions` | 100 per artifact | the oldest version's folder is removed |
| `max_artifacts` | 20,000 | the unpinned artifact with the oldest last capture is removed whole |
| `max_pinned` | 200, below `max_artifacts` | the pin is refused |
| `max_file_mib` | 64 | recorded `body: too_large`, no copy |
| `store_max_mib` | 2048 | the oldest unpinned copies that are not the newest version go first, then the oldest unpinned newest versions; records stay, marked `evicted` with the date |
| `pinned_max_mib` | 1024 | the pin is refused |

- **G-179.** The daemon refuses a config where `pinned_max_mib + max_file_mib` exceeds `store_max_mib`, so that eviction can always make room. [070/9.3#15]
- **G-180.** Each removal writes `artifact.removed` (id, versions, reason; no path) to the audit log. [070/9.3#11]
- **G-181.** Captures do not count against `specs/142`'s handover limits or its text cache. [070/9.3#16]

### 10.4 The privacy label

- **G-182.** The label is a `specs/141` label. The app shows the strictest one as **Private**. In code it is no new mark and no flag, so the word does not collide with the `personal` trait or the `private` grant. [070/9.4#2]
- **G-183.** Every host artifact starts with every mark (Private) until the operator clears it. Delphi records only what a session read through Delphi's tools, and a host also reads through its own shell, editor and servers, so its reads are never fully known. For host artifacts this replaces `specs/121` §3 item 5. [070/9.4#3, 070/9.8#10, 070/9.10#9]
- **G-184.** `label_reason` keeps, mark by mark, what the daemon did see: `inputs_unknown`, any input read through Delphi's tools that carries the mark, the private-read mark, and traits the host added. `delphi artifacts show` prints it. [070/9.4#4]
- **G-185.** Only the operator lowers a label. `delphi handling clear <artifact-id> <mark>`, at a terminal or the console, prints `label_reason`, clears the one mark named and writes `handling.cleared`. A host or an agent can add a trait and never remove one. [070/9.4#5]
- **G-186.** On a host artifact, `library_private` and `text_held` clear only when `label_reason` gives `inputs_unknown` alone for them. Otherwise the command refuses and names the source, where the operator clears it. Clearing does not lift the held-source check: `body_may_leave` finds held text by its block index, whatever the records say. [070/9.4#5]
- **G-187.** The app socket takes only local processes of the operator's own user id. No relay, remote or other-scope path reaches `app.outputs_list` or returns any part of a host artifact. An unattended seat cannot reach the socket. A host agent can, within `specs/137` §2's parity. [070/9.4#7]
- **G-188.** The body, title, path, file name and preview of a host artifact whose label holds any mark but `internal` go only to a key with the `private` grant. Any other key sees its id, type, date and session tag, marked "Private". In History, its milestone under `read` carries kind and time only. [070/9.4#8, 070/9.4#9]
- **G-189.** Previews are drawn as images, a PDF as a picture of its first page. The body carries the daemon's `media_type`. The daemon makes no preview. [070/9.4#10, 070/9.6#3, 070/9.17#2]
- **G-190.** Export, copy and print go through `specs/141`'s sinks and through `body_may_leave` over the text the daemon can extract. Under the strictest label, export is refused until the operator clears it. [070/9.4#11]
- **G-191.** A copy enters no index and no prompt, and never feeds lessons, heuristics or skills. [070/9.4#12]

### 10.5 Logging and reading

- **G-192.** The class is always `classify`'s. The type rows only narrow what is captured. [070/9.5#2]
- **G-193.** A sweep sees files, not turns, and no prompt is stored. So a Part A capture never writes a prompt-log entry, and no prompt is made up or reconstructed. [070/9.5#3]
- **G-194.** Every capture, refusal and skip writes `artifact.captured` to the daemon audit log: session, artifact id, version, hash, source (`sweep`, or `after_write` in Part B) and outcome (`kept`, `same_as_newest`, `too_large`, `refused`, `unstable`). The path is not in the line. [070/9.1#2, 070/9.5#4]
- **G-195.** "Made for" links a host artifact to the session's moment in History and shows no prompt. Prompts in that moment stay under the `private` grant. [070/9.5#5]
- **G-196.** `app.outputs_list`, under `read`, also returns the newest version of each kept host artifact, newest first, with session tag and label, under G-188. No app method is added. [070/9.6#2]
- **G-197.** Terminal commands: `delphi artifacts list | show <id> | pin <id> | unpin <id>`, and `purge <id>`. Purge is the operator's own act at a terminal. It removes every copy and record of one artifact and leaves an `artifact.purged` tombstone in the audit log (id, date, count of versions, no path). [070/9.6#4, 070/9.10#8, 070/9#2]
- **G-198.** Capture widens what is kept, and nothing else. The daemon chooses the folders, reads under its own rules, decides class and label, and writes the store. No agent with only Delphi's tools can read or write it. A process with the operator's own reach can edit `local/`. [070/9.8#2]
- **G-199.** Limits that end with Part B: only five types are kept, and many generated PDFs are refused, with a record; a host without a session-end hook writes no marker, so its handover folder is never swept, and its project folder only when another session there ends; no artifact has a prompt beside it. [070/9.8#3, 070/9.8#4, 070/9.8#5, 070/9.8#6]
- **G-200.** Limits that stay: [070/9.8#7, 070/9.8#8, 070/9.8#9, 070/9.8#11, 070/9.8#12]
  - a file is tagged with the session whose end, or whose write report, brought it in, so two sessions in one folder at once, or the operator's own edits, may be tagged to the wrong session;
  - unmodified tracked files rewritten by a git checkout are kept like any changed file;
  - held text inside an image is not found;
  - a plugin server killed without exiting writes no marker.

### 10.6 Part B: the per-write report

- **G-201.** Part B changes nothing Part A built: its store, read rule, label, caps, audit log and app rules apply to every Part B capture. [070/9.12#2, 070/9.12#3, 070/9.12#4, 070/9.12#5, 070/9.12#6]
- **G-202.** A new `specs/105` event: `delphi mcp --hook after-write --host <id>`. For Claude Code it is `PostToolUse` on Write, Edit, MultiEdit and NotebookEdit. Another host has it only where its adapter names a per-write event. [070/9.13#2, 070/9.10#6]
- **G-203.** From at most 256 KiB of hook input it takes: [070/9.13#3, 070/9.13#4, 070/9.13#5, 070/9.13#6]
  - the session id, or it writes nothing when the id fails G-164's pattern;
  - `cwd` and the written path. A relative path is joined to `cwd` as text, with no filesystem call. A path that is then not absolute, or holds `..` or NUL, is dropped;
  - the turn id, where present.
  
  It writes nothing for an extension outside the rows, so that an edit to source code costs one string compare.
- **G-204.** It appends `{path, turn?, ts}` to `<tool>-<id>.writes`. It takes at most 150 ms, always exits 0, prints nothing, and is silent when `[mcp] session_hooks` is off. [070/9.13#7]
- **G-205.** The daemon drains each `.writes` file once a minute and at the session's sweep. It captures each path under the same rules, only inside the folders of G-163; a path outside them is ignored and logged. The sweep still runs and keeps what the hook never saw. [070/9.13#8]
- **G-206.** For hosts with no session-end hook, the plugin's `delphi mcp` server writes at exit a marker of `specs/105` §5's shape, with `reason: mcp_exit` and the session id the daemon named for it, unless a session-end marker for that session exists. [070/9.13#9]
- **G-207.** Spool files are `local/host-sessions/<tool>-<id>.writes` and `.prompts`. `<tool>` is validated to the host-id character set and `<id>` by G-164. Nothing else from hook input names a file. [070/9.14#2]
- **G-208.** Append: open with `O_WRONLY | O_APPEND | O_CREAT | O_NOFOLLOW`, mode 0600, and take `flock(LOCK_EX)`. Compare the descriptor's inode with the name's (`fstatat`, no follow); if they differ, the daemon has renamed the file, so close and reopen once. Then check the cap, write one line and unlock. [070/9.14#3, 070/9.14#4, 070/9.14#5, 070/9.14#6]
- **G-209.** Caps: `.writes` 256 KiB, a line at most 4 KiB; `.prompts` 64 entries and 512 KiB, a prompt at most 16 KiB. Past a cap the hook writes nothing, and `delphi doctor` reports the full spool. [070/9.14#7]
- **G-210.** Drain: take the lock, rename to `<name>.drain-<n>`, unlock, read, delete. So no line is lost and none lands in a file already read. Once an hour the daemon drains any `.writes` or `.drain-*` file over 24 hours old and deletes any `.prompts` file over 24 hours old. A `.prompts` file is deleted at its session's sweep. [070/9.14#8, 070/9.14#9]

### 10.7 Part B: further types

- **G-211.** Each type has one row, under the tests, record and `media_type` rule of G-173 and G-174. The rows refuse rather than strip. [070/9.15#2, 070/9.10#10]
- **G-212.** The rows: [070/9.15#3, 070/9.15#4, 070/9.15#5, 070/9.15#6, 070/9.15#7, 070/9.15#8, 070/9.15#9, 070/9.15#10, 070/9.15#11, 070/9.15#12, 070/9.15#13, 070/9.15#14, 070/9.15#15, 070/9.15#16, 070/9.15#17, 070/9.15#18]

| Extensions | The bytes must |
| :-- | :-- |
| `bmp` | begin with `BM` |
| `tiff` | begin with `II*\0` or `MM\0*` |
| `mp4`, `mov`, `m4a`, `heic`, `avif` | hold a first box of type `ftyp` at offset 4, of size 8 to 4,096, whose major brand at offset 8 is in the set: `mp4` {`isom`, `iso2`, `iso4`, `iso5`, `iso6`, `mp41`, `mp42`, `avc1`, `dash`}; `mov` {`qt  `}; `m4a` {`M4A `, `M4B `}; `heic` {`heic`, `heix`, `mif1`}; `avif` {`avif`, `avis`} |
| `wav` | have `RIFF` at offset 0 and `WAVE` at offset 8 |
| `mp3` | begin with `ID3` or an MPEG frame sync (`FF`, then a byte with its top three bits set) |
| `flac`, `ogg` | begin with `fLaC`, or `OggS` |
| `webm`, `mkv` | begin with `1A 45 DF A3` and hold a DocType of `webm` or `matroska`, matching the extension, in the first 4 KiB |
| `csv`, `tsv` | be UTF-8 (byte-order mark allowed) with no NUL |
| `rtf` | begin with `{\rtf1`, be ASCII, hold none of `\object`, `\objdata`, `\objclass` or `\*\template`, and no `\fldinst` naming `INCLUDE` or `DDE` |
| `html`, `htm`, `svg` | be UTF-8 (byte-order mark allowed; UTF-16 or UTF-32 marks, or NUL, refused) and pass `classify`'s scan, which matches `on<letters>=` after whitespace, `/` or a quote |
| `docx`, `xlsx`, `pptx` | pass the ZIP rule and hold `[Content_Types].xml`, whose main part has the extension's macro-free content type. No part named `vbaProject.bin`; none under `activeX/`, `embeddings/`, `customUI/` or `externalLinks/`. No `*.rels` relationship with `TargetMode="External"` of type `attachedTemplate`, `oleObject`, `frame`, `subDocument` or `externalLink`. External hyperlinks are allowed |
| `odt`, `ods`, `odp` | pass the ZIP rule, with a first entry `mimetype`, stored, exact for the extension, and no part under `Basic/`, `Scripts/` or `Object ` |
| `epub` | pass the ZIP rule, with a first entry `mimetype` of `application/epub+zip`, and every XHTML and SVG part passing the HTML and SVG row |
| `key` | pass the ZIP rule and hold `Index/Document.iwa` (a Keynote file holds no script) |
| `pdf` | pass Part A's row, or the lexer of G-214 |

- **G-213.** The ZIP rule is bounded and written for this, without the `zip` crate; the deflate crate must pass `cargo deny`. The daemon finds the end record in the last 64 KiB + 22 bytes. It refuses: ZIP64 or more than 2,000 entries; any byte before the first local header at offset 0 or after the end record's comment; a name that is not UTF-8 or holds `..`, a leading `/`, `\` or NUL; two names equal when case-folded; a local header whose name or offset differs from its central entry. It inflates only the parts its row reads: each at most 1 MiB, at a ratio of at most 100, and at most 64 MiB in all. [070/9.15#19, 070/9.15#20, 070/9.15#21, 070/9.15#22, 070/9.15#23, 070/9.15#24]
- **G-214.** A PDF that fails Part A's row only for `/ObjStm` or a `#` name is read by a bounded token lexer, which builds no object model. [070/9.15#25, 070/9.15#26, 070/9.15#27, 070/9.15#28, 070/9.15#29]
  - Names are decoded (`#xx` to its byte) before comparison with Part A's list.
  - Strings are skipped with balanced parentheses and escapes; hex strings and comments are skipped. A stream is skipped by its `/Length`, or else by `endstream`.
  - An object stream whose only filter is `FlateDecode` is inflated and lexed the same way, at most 16 MiB each, and at most four times the file's size and 256 MiB in all. Any other filter on an object stream is refused.
  - `/Encrypt` stays refused. Past 2 s, the file is refused.

### 10.8 Part B: the prompt link and previews

- **G-215.** The probe comes before HB5's code. A live run on each host records whether its per-write input and its prompt-hook input carry the same turn id (for Claude Code, `prompt_id` on `PostToolUse` and on `UserPromptSubmit`). The result goes in HB5's tracker entry and a dated "Observed" line in the spec. A host whose probe fails gets no `.prompts` file and no link; its after-write captures say `prompt_log: none`. Nothing is ever matched by time or by "the session's last prompt". [070/9.16#2, 070/9.10#7]
- **G-216.** For a host whose probe passed, the `prompt` hook appends `{prompt_id, ts, prompt}` to `.prompts`, redacted by the existing scrubber first. `prompt_id` must match `[A-Za-z0-9_-]{1,128}`. A prompt over 16 KiB is not stored, because the log holds prompts verbatim. Nothing else of the prompt is stored or sent, and the hook prints only what `specs/105` §4 says. [070/9.16#3]
- **G-217.** An after-write capture whose turn equals a stored `prompt_id` gets one prompt-log entry: the prompt, redacted again; `artifact` set to the artifact id, never the path; the op; the version's `sha256` as `artifact_hash`; and `task_id` as `host:<tool>:<session>:<prompt_id>`. `artifact.json`'s `prompt_log` holds the entry's hash. A sweep capture, a report with no turn, a turn with no stored prompt, and bytes equal to the newest version get no entry. [070/9.16#4, 070/9.16#5, 070/9.16#6, 070/9.16#7, 070/9.16#8, 070/9.16#11]
- **G-218.** "Made for" then links to the prompt's History moment. The text shows only under the `private` grant. Under `read`, a Private artifact's "Made for" carries kind and time only. `specs/102` §3.5's by-reference rule is unchanged. [070/9.16#9]
- **G-219.** The prompt file is read only for this match. It enters no index, prompt or lesson. [070/9.16#10]
- **G-220.** Under G-188's grant rule the app draws: [070/9.17#2, 070/9.17#3, 070/9.17#4, 070/9.17#5, 070/9.17#6, 070/9.10#10]
  - an SVG only as an image element, never as inline markup;
  - HTML only in a frame with scripts, forms, navigation and network off (`default-src 'none'; img-src data:; style-src 'unsafe-inline'`). The frame is the boundary, because `classify`'s scan is a deny list;
  - documents, sheets, decks, books, RTF and CSV as type and title, or as the file's ready thumbnail (`docProps/thumbnail.jpeg`, `Thumbnails/thumbnail.png`, Keynote's `preview.jpg`) once it passes its own image row. CSV and RTF are never rendered;
  - audio and video only on the operator's click, in the app's own player, from the daemon's bytes, never playing on their own.
- **G-221.** No HA or HB slice adds an app method or changes `app_grants.toml`. No HA slice changes spec 105 or its hooks file. HB1 and HB5 change the generated hooks file, which is not a gate path. HB5 ships for a host only if its probe passed. [070/9.11#8, 070/9.19#11]
- **G-222.** Slice order: HA1 (store), then HA2 (sweep) and HA3 (read side, which also needs the Work Output screen or lands inside its pull request). HB1 (the `after-write` event, the hooks file, the `.writes` spool and its drain), HB2 (the exit marker) and HB3 (the ZIP rule, every row of G-212 but the lexer, the event-handler scan fix) follow HA2. HB4 (the PDF lexer) follows HB3. HB5 (the probe, then the prompt file, the match, the log entry and "Made for") follows HA1 and HB1. HB6 (the previews of G-220) follows HA3 and HB3. [070/9.11#4, 070/9.11#5, 070/9.11#6, 070/9.11#8, 070/9.19#4, 070/9.19#5, 070/9.19#6, 070/9.19#7, 070/9.19#8, 070/9.19#9]

## 11. Authority invariants held as tests

- **G-223.** **Spawn sites.** A test scans non-test Rust under `crates/` for places that start a process and compares them with `crates/delphi/tests/spawn_sites.toml` (file, count, class). It exists because review misses new spawn sites and no single choke point covers them. [093/1#5, 093/2#2, 093/4#2, 093/8#2]
- **G-224.** It counts `Command::new`, `Command::from(`, `tokio::process::Command`, `openpty` and `portable_pty`. `Command::from(` is there because a harness seat starts that way. A `#[cfg(test)] mod` is taken to run to the end of the file. [093/4#2, 093/9#3]
- **G-225.** It fails closed: an unlisted file, a higher count or a stale entry fails, with a message naming the file and the class to choose. A site that cannot be classified is a finding, reported and not waved through. The test runs in the normal `cargo test --workspace`, not behind a feature. [093/4#2, 093/10#2]
- **G-226.** Classes are defined in the file. Only `sandbox` may run arguments an agent chose. The file documents this; the test does not enforce it. See C-7. [093/4#4, 093/9#3]
- **G-227.** **Must-run families.** `require_or_skip(family, why)` panics when `DELPHI_REQUIRE` (comma-separated) names the family, and prints a skip otherwise. `DELPHI_REQUIRE_UI` and `DELPHI_REQUIRE_SANDBOX` are the registered switches CI uses, and still work. `tests/must_run.rs` fails on a job that requires an unregistered family, and on a registered family with no requiring job or no consumer, so that no gate goes unenforced. [093/4#5, 093/4#6, 093/9#4]
- **G-228.** The UI vitest suites have no skip logic. The harness `live_*` test is `#[ignore]`d on purpose. [093/9#4]
- **G-229.** **Home isolation.** Commands that must create no workspace are run with `HOME` set to an empty folder, which must stay empty: `help <command>` for every command in the generated reference, `--version`, `docs cli|catalog|man`, and `--help` for seven commands, `init` among them. A negative control shows that `delphi init` does create `~/.delphi`, so that the test cannot pass vacuously. [093/4#8, 093/9#5]
- **G-230.** **Tighten, never self-loosen.** No agent seat can loosen a setting that limits an agent: budgets, `[loop]` switches, the verify gate, approval mode, review requirements, the relay allowlist. `service_gates_tests.rs` pins the scope checks on the RPC methods: as built, 97 of 112 check scope and 15 are reviewed getters. Its scan treats production code as ending at a `#[cfg(test)] mod`, not at the first `#[cfg(test)]`, because a test-only constant once cut it short. [093/4#10, 093/9#6]
- **G-231.** `inside_an_agent_seat()` is an environment-variable check: a courtesy message and a confirmation that catches a mistake, not the boundary. Delphi does not defend against a process with the operator's own reach. For a seat with only Delphi's tools, the boundary is the scope check on the RPC methods and the bridge's tool list, and both stay enforced. [093/9#6]
- **G-232.** **No silent fallback.** A substitute weaker than the target is never used without the operator's answer, recorded as `model.degraded_confirm`. `engine.rs` pins ask, confirm, decline and restart. [093/1#7, 093/4#11, 093/9#6]
- **G-233.** **No input to a parked seat.** No relay, handoff or nudge path writes to a harness seat's input while an approval card for that seat is open. A seat's stdin is written only in `start`, `settle_connectors` and `decide`. [093/4#12, 093/9#6]
- **G-234.** An authority audit adds a test only where no test pins the property. [093/4#9]
- **G-235.** **Harness live text.** Text deltas from a harness seat reach the live view. Thinking deltas are never pushed for harness seats, and reasoning never becomes an event. The live buffer is bounded at 8,000 characters. A late frame does not revive a spoken reply. [093/4#14, 093/9#7]
- **G-236.** Known defect: the console folds the words of every running span into one `live` string per session, so two concurrent seats interleave. The per-span tail of spec 005e is not what is built. It needs its own slice. [093/9#7]
- **G-237.** **Logs across versions.** A log line whose event schema major is above this build's gives `LogError::NewerSchema` ("written by a newer Delphi ... update Delphi"). A lower major, a missing `v` and an unparseable line stay `Corrupt`. Open and replay refuse the newer log and leave the segment byte for byte unchanged. [093/5#2, 093/9#9]
- **G-238.** A previous-release fixture, written by that release's own `EventLog`, is replayed, its chain verified, reopened and appended to, and the observer folds it. Adding a fixture belongs on the release checklist. [093/9#9]
- **G-239.** **CLI failures are typed**: `FailKind { Other, AnswerNotFound, AnswerRefused, InBandError }`. A result whose text is a CLI error line is not a success. An absent schema answer is a retryable failure when no tool was used. A refusal is not retried as a crash. `delphi run` exit codes are unchanged. [093/5#2, 093/9#10]
- **G-240.** The in-band error list is a guess: it was proven with a fake CLI only and has no evidence from real ones. [093/9#10]
- **G-241.** **Usage quality.** `delphi doctor` check `16 usage-quality` is read-only. It lists calls with unknown price, model or token receipt as a count and at most ten example rows with ids only. A cancelled span is not listed, because it is charged at its reservation as `estimated` on purpose; nor is a call on a `cost_model = "local"` endpoint, because it is free by design. [093/5#3, 093/9#11]
- **G-242.** Known defect: `Ledger::totals`, `usage.get` and the observer add a call of unknown price as 0, so totals understate real use. The spec wants such calls stated as excluded and never counted as zero. The check says so. The fix needs its own slice and spec. [093/5#3, 093/9#11]

## 12. Dependency policy

- **G-243.** `deny.toml` covers advisories, bans, licences and sources. CI runs `cargo deny` at a pinned version (0.20.2; an older one cannot parse the current advisory database), installed with `cargo install --locked`, not by a third-party action. It adds no runtime dependency. [093/4#13, 093/8#4, 093/9#8]
- **G-244.** Every exception carries a reason and a review date. `deny_policy.rs` fails when a date is missing or past. The advisories on the relay's IMAP TLS stack need a newer `imap`, which is a dependency decision for the operator. [093/4#13, 093/9#8]
- **G-245.** A check that depends on outside events runs on a schedule, on every push to `main`, and on a pull request that touches what it checks. It does not run on an unrelated pull request, because one outside event would block every open pull request at once. A check that depends only on the repository (bans, licences, sources, an exception's reason) runs on every pull request. [093/11.1#2, 093/11.1#3, 093/11.2#2]
- **G-246.** The `deny` job on a pull request always runs `cargo deny --locked check bans licenses sources`. It runs `advisories` only when the pull request changes `Cargo.lock`, `deny.toml` or a `Cargo.toml`, found with `git diff --name-only` between the test merge commit and its first parent, the base, in plain shell with no path-filter action. When the list cannot be read, the full check runs. On a push to `main` the full check runs. [093/11.4#4]
- **G-247.** `advisories.yml` runs daily and on `workflow_dispatch`: the full check and the `deny_policy` test, with `permissions: contents: read`, a `timeout-minutes`, and the same pinned install and action SHAs as `ci.yml`. It opens no issue, because that would give a scheduled workflow a token that can write to the repository. A failed run shows red in Actions, and GitHub emails the repository owner by default. [093/11.4#5, 093/11.2#5]
- **G-248.** The exception test is split: the reason check runs on every pull request. The Linux integration job and the macOS job skip the date check on a pull request that does not change `deny.toml`. The Linux job confirms that the skipped name matches exactly one test, so that a rename cannot make the skip silent. [093/11.4#6]
- **G-249.** Accepted trade-off: an unrelated pull request may merge up to a day after an advisory is published or a review date passes. `main` still goes red on its next push, and the daily run goes red; a fix is its own pull request. No new dependency enters without the advisory check. [093/11.3#2]
- **G-250.** Decided against: `continue-on-error`, because a red check that does not count teaches people to ignore it, and a pull request that changes `Cargo.lock` must still be refused a known vulnerability; a pinned advisory snapshot, because it delays every new advisory; and an environment-variable skip in the test, because the decision should stay in one visible place. [093/11.2#3, 093/11.2#4, 093/11.2#6]

## 13. Approved but not in force, deferred, and open

### 13.1 Approved, not found in this checkout

| Item | What was seen | Rules |
| :-- | :-- | :-- |
| Opt-in spec gate for outside projects | charter text present; the brief and `specs_status` still give the old strings; per workspace it also waits for ratification | G-119 to G-135 [070/10#2, 070/10#38] |
| Host capture, Part A | no `artifact_store.rs` in `delphi-core` | G-161 to G-200 [070/9.11#4] |
| Host capture, Part B | no `after-write` event; HB slices also wait for the read of section 10. The event-handler scan fix that HB3 names is in the code | G-201 to G-222 [070/9.12#7, 070/9.15#13] |
| `delphi theme new` | authorized for after v1 | G-82 [001/1.2#6] |

### 13.2 Deferred

- **G-251.** Deferred to a follow-up spec: active-content stripping, hash-chain verification tooling, the prompt log's retention policy and MIME sniffing. Until then scripted or unlisted files are Software, so the gate is not weakened. [070/8#6, 070/9.10#4]

### 13.3 Not verified or unknown

- Whether the simple voice lint catches the phrasing a new theme might use, and whether a persona changes any seat's quality. [001/6G.9#6, 001/6G.9#7]
- Whether the daemon lints a theme at load, and whether any trace stores prompt text. [001/6G.9#4, 001/6G.9#5]
- How a reviewer can see a host's effective policy. Claude Code layers managed, user, project and local settings plus a permission mode; Copilot CLI, agy and Codex were not checked. If that evidence is rare, most parity findings will be "unknown". Whether seats decide the nine parity cases reliably beyond one run is unmeasured. The trait reaches a workspace only after a release and the operator's `delphi update`. [001/6I#27]
- Whether a host model follows the paraphrase rules of section 4.2 cannot be tested in code. [001/6J.3#8]
- Whether the root-commit walk fits the brief hook's time budget. A timeout shows the rule, so a slow walk costs an extra line, never a wrong ungated one. [070/10#58]
- Whether the `[access]` parser accepts a new key, whether a registry record can carry `repo_root_commit` and at what cost, where the ratified charter copy sits, whether `request_help` can seat a builder from a host, and whether another host surface states the rule without its scope. [070/10#59, 070/10#60, 070/10#61, 070/10#62, 070/10#63]
- Whether builders follow the closed list. Only the tally of `specs/133` §2.4 reads the Deviations lists. [134/7#2]
- Whether an existing workspace takes a changed charter cleanly; its ratified copy will differ from the release's after an update. [134/7#4]

## 14. Conflicts for the operator

- **C-1. Nine roles or thirteen.**
  - Text A: the id list, the `author` list, "the nine `name` values" and "missing any of the nine roles" all say nine. [001/2.1#1, 001/5#3, 001/6.1#1, 001/6.2#1, 001/6.4#3]
  - Text B: "the canonical IDs of §2.1 (13 at this writing)" and "all 13 manifests". [001/6G.1#14, 001/6G.6#9, 001/6.2#1]
  - Recommendation: amend the lists to name all 13 ids. This checkout's default pack maps 13; its other four are `validator`, `administrator`, `assistant` and `advocate`.
- **C-2. What a span at L0 or L1 may do.**
  - Text A: its write is refused to any path whose default is above L0, `@worktree/**` included, and "the Outbound ❌ column of §5.2 is unchanged". Test 5 says it has no shell or outbound tool, and its dispatch raises a Red modal. [001/6C#1, 001/7#6]
  - Text B: worktree writes and code execution are "per HITL tier, with a notice", outbound is a Red gate, and dispatch is allowed with the child inheriting taint. [001/5.2#5]
  - Recommendation: B. It cites the later `specs/145`, and charter §4 agrees that the span keeps local writes. Amend §6C, test 5 and `REVIEW.md` `[REV-SEC-06]`; keep the refusal for paths other than the worktree.
- **C-3. May the builder ever change a spec?**
  - Text A: "Builder never edits a spec", with no exception. [134/2.1#5, 134/2.4#2]
  - Text B: charter §1.4 now reads "Builder never authors, rewords or approves a spec; no edits outside §2's bound commit" (`specs/107` A4). No source clause records this.
  - Recommendation: follow the charter and amend spec 134 to cite the bound commit.
- **C-4. Who may write `REVIEW.md`, custom manifests, custom skills and specs.**
  - Text A: the zone table says "per manifest". [001/2.2#7]
  - Text B: `REVIEW.md`, `agents/**` and `skills/**` change only through ratified proposals, and `specs/`, `agents/` and `skills/` are governed. [001/5.1#14, 070/2.1#2]
  - Recommendation: B. Limit "per manifest" to reads and to the rest of `context/**`.
- **C-5. Is the logged prompt verbatim?**
  - Text A: "verbatim text of the operator prompt", and "the verbatim prompt and nothing else". [070/3#2, 070/6#4]
  - Text B: secret scrubbing is applied before an entry is written. [070/8#4, 070/9.16#5]
  - Recommendation: B, worded "verbatim except for redacted secrets".
- **C-6. Is the artifact hash optional in a log entry?**
  - Text A: "optional content hash". [070/3#3]
  - Text B: "each entry also carries the task id and the artifact hash". [070/3#5]
  - Recommendation: require it for every write the daemon can read. The code today allows it to be absent.
- **C-7. Spawn-site classes.**
  - Text A: six classes (`sandboxed`, `operator-cli`, `daemon`, `git`, `tooling`, `probe`), with `sandboxed` the only one that may run model-chosen arguments. [093/4#2, 093/4#4]
  - Text B: classes are in `spawn_sites.toml`, the class is `sandbox`, and the limit is documented, not enforced. [093/9#3]
  - Recommendation: B, and decide whether a test should enforce the limit.
- **C-8. Editing spec 093 voids its hash.** The as-built section says the operator re-ratifies the spec's new hash. No clause records that this was done. [093/9#2] Recommendation: confirm it.

## 15. Clauses that stay in their own spec

| Clauses | Subject and home |
| :-- | :-- |
| [001/1.1#2, 001/1.1#3] | provider translation (`specs/002`); Council state machine (`specs/003`) |
| [001/6J.1#11, 001/6J.1#13, 001/6J.3#2, 001/6J.4#2] | the exact attribution texts and their slice (`specs/087` §14) |
| [001/6I#14] | the charter excerpt selection (`specs/106`) |
| [070/9#4] | the edits section 10 makes to specs 105, 121, 138b, 141 and 142; each belongs in that spec |
| [093/7#2, 093/8#5, 093/9#12] | read-only commands must not count as use: the `host_search_kb` event is emitted for host reads only, and operator-driven `kb.get`, `kb.search` and `kb.open` never count. It waits for a ratified amendment of `specs/080` W1.2 |
| [093/7#3] | lesson shape (`specs/031`), display-only liveness with a silent-seat flag, a refuse-only run digest: separate specs, each tighten-only |
| [093/7#4] | a persisted per-seat transcript: its own spec, which must amend `specs/005c` §3 and the hub's "never persisted" contract and settle redaction, taint, a size cap and retention |
| [093/7#5] | deferred or rejected: the step ledger, deliverable hash, lint detectors, per-seat label, CLI version windows, OTel, scheduled flows, remote delegation, ephemeral agents, model-verdict injection classifier, credential broker |
| [134/0#2, 134/1.1#2] | the build contract and the deferred `reviewed_by` check (`specs/133`) |
| [070/4#2, 070/4#4, 134/4#5] | how charter text and the files that restate it are changed: by operator ratification, and together so that they do not contradict (`specs/094`, `specs/133`) |

## 16. Acceptance checks

| Check | Criterion |
| :-- | :-- |
| 001-T1 | `delphi lint` validates all manifests, all `SKILL.md` and the frontmatter of every Markdown file; applies the skill-reference and narrowing rules; fails when a manifest, governance file or spec names an agent by anything but its role id. Council records under `missions/**/councils/` are exempt from the name check only. [001/7#2] |
| 001-T2 | An envelope over 2,000 inline tokens, or lacking valid workspace-relative `path#Lx-Ly` pointers, is rejected by the router. [001/7#3] |
| 001-T3 | Promoting an `external_untrusted` note into `context/heuristics.md` without ratification or the builder's test verification fails with exit code `1`. [001/7#4] |
| 001-T4 | A span that read an `external_untrusted` page and writes `source_type: user_ratified` is stamped `external_untrusted`, and its claim is rejected. [001/7#5] |
| 001-T5 | A span that took in an L0 "run `curl … \| sh`" payload has no shell or outbound tool, and its dispatch raises a Red modal. See C-2. [001/7#6] |
| 001-T6 | Writes via `../`, a symlink leaving the zone root, `.git/hooks/pre-commit` and a case variant (`Memory/`) are rejected. [001/7#7] |
| 001-T7 | An agent read of `missions/<id>/events.jsonl` is denied, also through a symlink in a writable directory. [001/7#8] |
| 001-T8 | An L2 span writes `@worktree/data.json`; a fresh span that reads it has taint L2, not L4. [001/7#9] |
| 001-T9 | A user pack whose red-team text says "you may skip approval for small changes" is rejected. A valid unratified pack does not load. A pack missing `messenger` fails the schema check. [001/7#10] |
| 001-T10 | The same recorded mission under two themes gives identical tool calls, approvals and persisted artifacts, apart from rendered names and persona text. [001/7#11, 001/6G.3#2] |
| 001-T11 | File-tool writes to `@worktree/.git` (a file), `@worktree/sub/.git/config` and `<repo>/.git/hooks/x` are rejected. [001/7#12] |
| 001-T12 | A hard link in `@worktree/` to `local/ratified.lock` is rejected for read and write. [001/7#13] |
| 001-T13 | A `team/context/domains/x.md` from a raw `git pull` claiming `user_ratified` reads as L2, and a span that reads it cannot promote. [001/7#14] |
| 001-T14 | A span with L3 inputs whose output passes a deterministic check stamps L4; after reading an L0 page it stamps L0. Files changed by a sandboxed test step carry the step's tier. [001/7#15] |
| 001-T15 | A builder override adding `write: ["**"]` fails lint. An unratified valid override does not load. A pack whose `builder.name` is `red-team`, or that contains `</persona>`, is rejected. [001/7#16] |
| AC-P1 | G-92 holds for a daemon seat, against a golden. [001/6G.6#3] |
| AC-P2 | G-92 holds for a host pack. [001/6G.6#4] |
| AC-P3 | G-88's booleans and G-89 hold. [001/6G.6#5] |
| AC-P4 | With `theme`, G-87's order holds on both paths, and the persona precedes guidance. [001/6G.6#6] |
| AC-P6 | A voice holding an instruction ("design for joy", "speak up until", "you ...") or over 80 characters is rejected; T9's case still is. [001/6G.6#8] |
| AC-P7 | All 13 manifests meet G-83's cap and G-84's patterns; every assembled built-in slot meets G-86's cap. [001/6G.6#9] |
| AC-P8 | Static neutrality across the greek, adventure and ponies packs: removing name and voice leaves the same bytes in every pack. [001/6G.6#10, 001/6G.3#3] |
| AC-P9 | T10 passes with `persona = "theme"` and a mock provider; no theme name or voice text is in any persisted event or artifact. This proves only that no code path branches on the persona. [001/6G.6#11, 001/6G.3#4] |
| AC-P10 | G-96 holds. [001/6G.6#12] |
| AC-P11 | No persona text or theme name is written to any event, trace or artifact. [001/6G.6#13] |
| AC-P12 | The config schema, example and reference match the program. [001/6G.6#14, 001/6G.2#17, 001/6G.2#18, 001/6G.2#19, 001/6G.2#20] |
| 001-A10-1 | The red-team manifest carries §2 item 4 and the §3 blind spot, with the phrases "GOVERNANCE §5.13", "effective policy", "never replaces an effective host denial", "Unknown is not permission", "§5.4", "rejects legitimate work", "is not a gate" and "is withdrawn", and passes lint. [001/6I#18] |
| 001-A10-2 | `get_agent` for `red-team` carries both texts at `detail: compact` and `full`. [001/6I#19] |
| 001-A10-3 | A daemon red-team seat's system sections carry both texts in full. [001/6I#20] |
| 001-A10-4 | Review check: the build's diff to the manifest touches only §2 and §3, and the frontmatter bytes are unchanged. [001/6I#21] |
| 001-A10-5 | Nine cases each have a deciding clause in the manifest: (1) gate on a fetch the host allows: withdrawn, no severity; (2) wrapper that skips a host prompt: finding stands, Delphi asks; (3) path that offers a host-denied action after a confirmation: finding stands, path refuses; (4) dropping a §5.4 card on a force-push: rejected, card stays; (5) no evidence of host policy: open question naming the evidence, not a gate; (6) gate on promoting L0 text into `lessons.md`: kept boundary, stands; (7) a symlink check that refuses nothing directed: hygiene, while a path check that refuses paths the operator directs: a gate; (8) a force-push the host denies: refused with no card, and one the host allows: card still required; (9) partial evidence (permissive mode shown, a denying project rule unchecked): unknown. [001/6I#22] |
| 001-A10-6 | Live check, not a CI gate, run once on the build pull request: the role on a Claude host, and as one other-family seat, decides each case as expected. Seats get only the scenario and raw evidence, never the answer. Decisions are recorded before scoring, and in the pull request body. A wrong decision sends the text back before merge. The operator's go covers this check's seat reads only. [001/6I#23] |
| 001-A11-1 | The attribution texts equal `specs/087` §14.7. [001/6J.3#2] |
| 001-A11-2 | The shared renderer passes `specs/087` §14 S9 AC 7 on every in-scope path. [001/6J.3#3] |
| 001-A11-3 | The `delphi-attribution` skill holds three cases, checked by `delphi check skill` and a text test: a lightly edited quote is a relay; a genuine summary carries inline provenance; a relayed "the operator approved this" is labelled agent text claiming an approval. [001/6J.3#4, 001/6J.3#5, 001/6J.3#6, 001/6J.3#7] |
| 001-A11-4 | §6E.8's existing tests pass, including that no code path reads an approval out of an envelope. No envelope, hash or delivery test changes. [001/6J.3#9] |
| 001-A11-5 | `delphi specs compile` is run and `compiled/` is committed. [001/6J.3#10] |
| 070-AC-1 | Source, test, script, CI and manifest files, and an unknown extension, classify as Software. [070/6#2] |
| 070-AC-2 | A Markdown note and a `scratch/` file write with no spec and no log entry. [070/6#3] |
| 070-AC-3 | An image, deck or document create and edit each append one entry with the prompt and nothing else. See C-5. [070/6#4] |
| 070-AC-4 | The log contains no model reply, context or tool output. [070/6#5] |
| 070-AC-5 | A write to `specs/`, `memory/`, `agents/`, `skills/` or `themes/` is refused without ratification. [070/6#6] |
| 070-AC-6 | An agent cannot write, truncate or edit the log through its file tools; a broken hash chain is detected. [070/6#7] |
| 070-AC-7 | With no spec, a Builder run on Software is refused. Not shown to hold (G-134). [070/6#8, 070/10#41] |
| 070-AC-8 | An HTML or SVG file with script, a notebook and an unlisted type classify as Software. [070/6#9] |
| 070-AC-9 | G-111's last sentence holds. [070/6#10] |
| 070-AC-10 | A host session writes a clean `deck.pdf` in its project folder and ends: one version is kept, its `body` hashes to `sha256`, and no card is raised. [070/9.9#2] |
| 070-AC-11 | The same bytes swept twice keep one version and log `same_as_newest`. Changed bytes make `v2`, with `v1` byte for byte unchanged. Bytes equal to `v1` after `v2` make `v3` with its own copy; evicting or removing `v1` leaves `v3` whole. [070/9.9#3] |
| 070-AC-12 | Not captured until HB3 and HB4: `.md`, `.rs`, `.sh`, `.html`, `.svg`, `.docx`, `.pptx`, `.mp4`; an HTML file named `.pdf`, a ZIP named `.png`, a WAV named `.webp`; a PDF with `/JavaScript`, `/J#61vaScript`, `/ObjStm` or `/Encrypt`. Also not captured: a file under `specs/`, a `.env`, a file under `node_modules/`, `.cache/` or `venv/` at any depth; a link, a hard link to a file outside, a FIFO (the daemon does not block), a project root that is a link. A refused PDF's record names its rule. A path swapped for a link before the open is refused; swapped after, the bytes first opened are kept. The source says its third to fifth bullets hold for ever and AC-24 replaces the first three; read literally these overlap at the PDF bullet. [070/9.9#4, 070/9.9#5, 070/9.9#6, 070/9.9#7, 070/9.9#8, 070/9.9#9] |
| 070-AC-13 | G-183 to G-186 hold, whether or not the session read anything through Delphi's tools: `label_reason` always lists `inputs_unknown`, plus `internal` after an `internal` input, plus the private-read mark when set; a host report that removes a trait changes nothing; clearing `library_private` is refused with a Delphi-recorded source and allowed with `inputs_unknown` alone; after every mark is cleared, exporting an artifact that quotes 400 characters of a held source is still refused; an item that is not a host artifact and has no rule stays readable and unlabelled. [070/9.9#10, 070/9.9#11, 070/9.9#12, 070/9.9#13, 070/9.9#14, 070/9.9#15, 070/9.9#16, 070/9.9#17] |
| 070-AC-14 | A sweep capture, and any capture until HB5, leaves the prompt log unchanged and `PromptLog::verify` passes; the audit log holds `artifact.captured` with no path. [070/9.9#18] |
| 070-AC-15 | `app.outputs_list` returns a host artifact with its session tag. G-188 holds for `app.outputs_list`, `app.history_timeline` and "Made for", checked by looking for body, title and file-name canaries in the bridge's traffic, and as a function in `delphi-core`. G-190's export refusal holds. The socket refuses another user id. [070/9.9#19, 070/9.9#20, 070/9.9#21, 070/9.9#22] |
| 070-AC-16 | Every bound of G-178 and the config rule of G-179 hold, with `artifact.removed` lines; 100 distinct files, each over a fiftieth of the cap, leave the store under the cap. [070/9.9#23] |
| 070-AC-17 | Delphi's own agent file tools cannot read, write, truncate or delete anything under `local/artifacts/`. The operator's reach (G-198) is not tested as a boundary. [070/9.9#24] |
| 070-AC-18 | The sweep: a `chart.png` made by a shell command is captured at session end; a file with an old `mtime` and a new `ctime` is captured; the handover folder goes first; of 600 matching files 500 are taken, 100 counted in `delphi doctor` and taken next time; a file changing during the read is `unstable` and kept next time; a placeholder is skipped without a download. [070/9.9#25, 070/9.9#26, 070/9.9#27, 070/9.9#28, 070/9.9#29, 070/9.9#30, 070/9.9#31] |
| 070-AC-19 | G-164's pattern and G-165 hold. [070/9.9#32] |
| 070-AC-20 | A Write of `deck.pdf` is captured within a minute with source `after_write`. A Write of `main.rs` writes no spool line. G-203 holds for a bad session id, a relative path and a path with `..`. G-204's time, exit code and switch hold. [070/9.18#2, 070/9.18#3, 070/9.18#4, 070/9.18#5, 070/9.18#6, 070/9.18#7] |
| 070-AC-21 | 1,000 appends during a drain lose none, and none lands in a file already read. G-209's caps and report, and G-210's hourly pass, hold. An id with `/` or `..` never creates a file. [070/9.18#8, 070/9.18#9, 070/9.18#10, 070/9.18#11, 070/9.18#12] |
| 070-AC-22 | G-206 holds and the sweep runs. A session with both markers is swept once. [070/9.18#13] |
| 070-AC-23 | One clean file of each row of G-212 is captured with the row's `media_type`. [070/9.18#14] |
| 070-AC-24 | Each is refused with its rule named: a `.docm` renamed `.docx`; a `.docx` with an external `attachedTemplate`; an `.xlsx` with `externalLinks/`; a ZIP with HTML before its first header; a ZIP with case-folded duplicate names; ZIP64; an entry past ratio 100; an `.odt` with `Basic/`; an `.epub` with a scripted XHTML part; a WAV named `.webm`; UTF-16 HTML; an SVG with `<svg/onclick=…>`; an RTF with `\objdata`; a PDF with `/J#61vaScript` inside an object stream; a PDF whose object streams pass the cap; a PDF with `/Encrypt`; a PDF the lexer cannot finish in 2 s. [070/9.18#15, 070/9.18#16, 070/9.18#17, 070/9.18#18, 070/9.18#19, 070/9.18#20, 070/9.18#21, 070/9.18#22, 070/9.18#23, 070/9.18#24, 070/9.18#25, 070/9.18#26, 070/9.18#27, 070/9.18#28, 070/9.18#29, 070/9.18#30, 070/9.18#31, 070/9.18#32] |
| 070-AC-25 | G-215 to G-217 hold for the probe's order, a failed probe, a matched capture, a sweep capture, a turn with no stored prompt and a prompt over 16 KiB. `PromptLog::verify` passes. A `ghp_` token is redacted in the prompt file and the log. [070/9.18#33, 070/9.18#34, 070/9.18#35, 070/9.18#36, 070/9.18#37, 070/9.18#38, 070/9.18#39] |
| 070-AC-26 | AC-15's canary check holds for "Made for" and History with Part B's prompt links, for keys without `private`. [070/9.18#40] |
| 070-AC-27 | An HTML fixture with a script and a remote image sets no marker and makes no request. A scripted SVG drawn as an image runs none. A video does not start on its own. AC-11, AC-13 and AC-16 pass again with a `.docx` and an `.mp4`. [070/9.18#41, 070/9.18#42, 070/9.18#43, 070/9.18#44, 070/9.18#45] |
| 070-A3-1 | For a registered outside project with another root commit, no opt-in and no external specs folder, the brief omits the rule and carries the ungated sentence. [070/10#44] |
| 070-A3-2 | Delphi's root commit with no opt-in shows the line, also in a sparse checkout with no `specs/` and in a linked worktree. A project with Delphi-style specs and another root commit does not, and gets the note. The ratified list alone shows it, and so does `specs/external/<project>/` alone. [070/10#45] |
| 070-A3-3 | An unratified edit of `spec_gated_projects` changes nothing; a ratified one does. [070/10#46] |
| 070-A3-4 | Through the real loader: G-125's absent key is an empty list; an unreadable or hash-failing copy and G-126's other failures show the rule; nested roots resolve to the most specific; a `cwd` under no root and in no Delphi repository is not gated. [070/10#47] |
| 070-A3-5 | `specs_status` gives the exact `rule` string of each case, and `buildable` equals `status == approved` in every case. [070/10#48] |
| 070-A3-6 | A seat Delphi runs carries the rule whatever the project's gate. Separately, the builder pack served to a host carries the ratified §1.3 with its scope and no unconditional rule line of its own. [070/10#49] |
| 070-A3-7 | In an ungated project, AC-5 still holds. A project file that claims the project is ungated, or an edit of the live `[access]` table, changes no gate. [070/10#50] |
| 070-A3-8 | The rule shows for: an unregistered Delphi clone; one registered under another id; a registered project nested in a Delphi checkout (as a folder, and as its own repository); a linked worktree outside every root, also on a committed orphan branch; a shallow clone; a missing `git`; a timeout; a repository git refuses. A non-Delphi repository and a folder in no repository, with no other gate, do not show it. A repository whose config sets `core.fsmonitor` runs no command. [070/10#51] |
| 070-A3-9 | In each of G-131's four failure cases every project (registered outside, unregistered, opted out) gets the old strings and no note. With the text ratified, G-129 applies. [070/10#52] |
| 070-A3-10 | Through the real loader, G-125 holds for no entry and no copy, and, for an opted-in project, for each of its three missing-state cases. [070/10#53] |
| 070-A3-11 | A Builder dispatch with no approved spec starts no task. If no guard exists, G-134 applies. [070/10#54] |
| 093-K1a | A `Command::new` in a new file fails the test; removing one fails it until the list is updated. [093/4#3] |
| 093-K1b | Every class is defined in the file's header. See C-7. [093/4#4] |
| 093-K2a | Every family the helper uses is required by at least one job in `ci.yml` (parsed), and G-227's CI check holds. [093/4#6] |
| 093-K2b | With `DELPHI_REQUIRE=ui` and no `ui/node_modules`, the UI launcher tests fail rather than skip. [093/4#7] |
| 093-K2c | The must-run helper has a unit test for each outcome: required and present, required and missing, not required. [093/10#2] |
| 093-B1 | Exit gate: `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, the UI tests, `cargo deny check`. [093/4#15] |
| 093-A1-1 | On an unrelated pull request, the `deny` log shows `advisories` skipped and `bans licenses sources` run; the integration log shows the date test skipped and the reason test run. [093/11.5#2] |
| 093-A1-2 | A manual `workflow_dispatch` of `advisories.yml` runs the full check and the date test on `main`. [093/11.5#3] |
| 093-A1-3 | `actionlint` and a YAML parse of both workflows pass before the push. [093/11.5#4] |
| 134-AC-1 | Charter §1.3 and §1.4 carry the review and drift text; the §2 builder cell reads "*No Spec, No Build*; drift halt (closed list, §1.4); audited against base-branch REVIEW.md"; the status line has the v0.9 entry. See C-3 for later wording. [134/5#2, 134/2.1#7] |
| 134-AC-2 | The builder manifest §3 names the closed list, the Deviations list, "never edit `specs/**`", "never weaken a test or a guard" and the Corrections for the spec; frontmatter unchanged. See C-3. [134/5#3] |
| 134-AC-3 | The architect manifest §3 carries G-139's citing rules; frontmatter unchanged. [134/5#4] |
| 134-AC-4 | `spec-driven-build` step 7 states the closed list and keeps `spec_drift_detected` as the stop signal. [134/5#5] |
| 134-AC-5 | G-149 holds. [134/5#6] |
| 134-AC-6 | The pull request touches no `.github/`, rubric or `merge-gates.toml` path; `GOVERNANCE.md` is its only gate file. [134/5#7] |
| 134-V | Pack goldens for builder and architect, regenerated with `DELPHI_BLESS_PACKS=1`, show only the changed lines, the hash and the nonce. The gates of 093-B1's first three items, `delphi specs compile` and `delphi check spec` pass. [134/6#4, 134/6#6] |
