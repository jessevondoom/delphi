---
id: rewrite-memory
title: "Agent memory"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, memory-and-learning]
---

# Agent memory

Delphi's agents remember things between tasks. This chapter says what they remember, where it is kept, who may write it, how it reaches an agent, and how it is corrected and retired.

There are two kinds of memory, and the difference between them drives everything else:

- **Always-loaded memory** is put in every prompt of the roles it applies to: heuristics (rules every role shares), lessons (rules for one role) and the operator's profile. It is small, and nothing enters it without the operator's ratification.
- **Retrieved memory** is found by search when it is relevant: provisional notes, findings, episodes and what earlier host sessions left. Agents and the daemon write it without waiting for the operator. It is always labelled for what it is and is given to an agent as data, never as instructions.

A few terms are used throughout:

- **Ratify**: the operator accepts exact text. A ratified file has a **ratified copy** and a **pin**, which is its `blake3` hash in a `ratified.lock` file.
- **Tier**: how far text is trusted, from L0 (`external_untrusted`) to L5 (`user_ratified`). See "Taint, provenance and launching a turn".
- **Span**: one agent's run of work inside a task. Its **ceiling** is the lowest tier of anything it read.
- **Host**: a tool such as Claude Code that connects to Delphi over MCP. An **inside agent** is one that Delphi's daemon runs itself.
- **Zone**: a labelled part of the search index. The index itself is in "Search and retrieval".

| Kind of memory | Where it lives | Written by | Reaches an agent |
| :-- | :-- | :-- | :-- |
| Heuristics, lessons, profile | the four scopes (MEM-1) | the operator's ratification | in every prompt, from the frozen snapshot |
| Provisional notes | `local/memory/provisional/<role>/` | agents and hosts | as a labelled passage |
| Findings | `missions/<id>/findings/` or the project's `research/findings/` | the daemon, for an agent or host | by search, or by a path in the objective |
| Episodes | `missions/<id>/traces/` | the daemon, from event logs, with no model | by search, or as a retry hint |
| Host session notes and summaries | the event log, and `handoff.json`; also kept as provisional notes (MEM-62) | hosts | by `recall_sessions`, or by an explicit search |

## 1. The four scopes

Delphi learns at two levels. Each operator's Delphi adapts to that person across all their projects, and Delphi itself improves centrally. Neither may leak into the other without an explicit, ratified step.

**MEM-1. Memory has four scopes.** `[004/5#2, 004/5.1#2, 004/5.1#3, 004/5.1#4, 004/5.1#5, 004/5.1#6]`

| Scope | Holds | Lives in | Visible to | Changes through |
| :-- | :-- | :-- | :-- | :-- |
| Release | Built-in governance, role manifests, skills, seed heuristics (`[H-…]`), default theme | the binary, unpacked to `base/` | everyone on that release | Delphi's own development (MEM-52), delivered by `delphi update` with ratification |
| Team | `REVIEW.md`, team heuristics (`[T-…]`), domain docs, team agent and skill overrides | workspace `team/`, optionally a git clone of a team registry | the team | plain git in the team folder; changes to protected files wait for the operator's approval `[review:g8-d36]` |
| Operator | Personal profile, personal heuristics (`[O-…]`), per-role personal lessons, personal agent and skill customizations | `$DELPHI_HOME/operator/`, shared by all of this operator's workspaces | only this operator | ratified proposals; `delphi customize` |
| Workspace | Project heuristics (`[W-…]`), per-role lessons, missions, history | workspace `local/` | only this operator, in this workspace | ratified proposals |

**MEM-2. The rule-ID prefix shows a rule's scope** everywhere the rule appears. `[004/5.1#7]`

**MEM-3. A role loads only its own lessons.** This role isolation holds inside every scope. `[004/5.1#7, 004/1#3]`

**MEM-4. `delphi init` creates `$DELPHI_HOME/operator/`** with an empty profile, empty heuristics, `ratified.lock` and `ratified/`. `delphi doctor` and `delphi lint` validate it. `[004/5.8#3]`

**MEM-5. Memory stays local and in files.** There is no external vector database, no hosted memory service and no graph database. An external store needs a server, blurs exact identifiers such as `[H-004]` or `rusqlite::Error` in dense vectors, cuts headings from their paragraphs, and ignores the provenance labels. Embedding raw event logs would also dilute the index and add heavy writes and lock contention to the database. `[004/1.1#2, 050/9#2, 065/1.1#3, 116/1.1#3]`

## 2. The frozen snapshot

When a task starts, the always-loaded memory is read once and does not change until the task ends.

**MEM-6. The snapshot is read only from ratified copies.** `delphi-core` assembles these files into an immutable in-memory prefix: `[004/2.1#3, 004/2.1#4, 004/2.1#5, 004/2.1#6, 004/2.1#7, 004/2.1#8, 004/5.3#7]`

| Scope | Heuristics | This role's lessons | Ratified copy |
| :-- | :-- | :-- | :-- |
| Release | `context/heuristics.md` | none | `base/context/heuristics.md`, verified against `base/manifest.lock` |
| Team | `context/team-heuristics.md` | none | `local/ratified/context/team-heuristics.md` |
| Operator | `heuristics.md`, plus `profile.md` | `memory/agents/<role>/lessons.md` | under `$DELPHI_HOME/operator/ratified/`, hashed in `operator/ratified.lock` |
| Workspace | `heuristics.md` | `memory/agents/<role>/lessons.md` | `local/ratified/heuristics.md`, `local/ratified/memory/agents/<role>/lessons.md` |

**MEM-7. A live file that differs from its ratified copy is a pending proposal** and is never loaded. `[004/2.1#9]`

**MEM-8. A task's prefix never changes mid-turn.** A ratification takes effect from the next task. This keeps the model provider's prompt cache valid. `[004/2.1#10, 004/1#4]`

**MEM-9. Caching uses the provider's automatic prefix caching** plus the Anthropic breakpoints. Explicit Gemini `cachedContents` is deferred. `[004/2.1#9]`

**MEM-10. The order is broadest first**, so that more specific text sits closer to the task: `[004/5.2#2, 004/5.2#3, 004/5.2#4, 004/5.2#5, 004/5.2#6, 006/7.3#5]`

1. heuristics: release, team, operator, workspace;
2. the role's lessons: operator, then workspace;
3. the operator profile, summarized to at most 1 KB.

**MEM-11. Retrieved memory never enters the snapshot.** Episodes, provisional notes and findings are never part of the system prompt, the lessons block or the heuristics. Putting recent sessions in the prefix would destroy the prompt cache, raise token cost and use up the context window before any code or spec is read. The boot prompt's cache hit rate is to stay at 95% or more. `[065/1#4, 065/1.1#2, 065/6#6, 116/2#4]`

## 3. Caps, trimming and conflicts

**MEM-12. Every heuristics file and every lessons file is capped**, to stop long rules from inflating the prompt: `[004/2.2#2, 004/2.2#3, 004/2.2#4, 004/2.2#5, 116/1.1#2]`

- at most 25 active rules, **and**
- at most 6,144 bytes (6 KB, about 1,500 tokens), with each rule at most 350 characters.

A 26th rule is refused, because the charter keeps prompts short. The operator can merge or replace a rule in the same step (MEM-32). `[review:g8-d18]`

**MEM-13. A rule body holds only Trigger, Directive and Falsification lines.** Rationale and citations live in `context/domains/`. `[004/2.2#6]`

**MEM-14. One agent's always-loaded memory is at most 12 KB**, split by scope. Unused budget passes to the next more specific scope. `[004/5.2#7, 004/5.2#8, 004/5.2#9, 004/5.2#10, 004/5.2#11, 004/5.2#12, 004/5.2#13]`

| Scope | Budget |
| :-- | :-- |
| Release | 4 KB |
| Team | 3 KB |
| Operator (rules, lessons and profile) | 3 KB |
| Workspace | 2 KB |

**MEM-15. A scope over its budget trims its own rules.** The lowest rule score goes first (MEM-104); before scores exist, the oldest ratification goes first. A rule tagged `security` is never trimmed. Every trim is logged, and the orchestrator proposes merges at the next `/retro`. Delphi names every rule that will not be loaded, both when the operator keeps a rule and in `delphi doctor`, because a rule that silently does not load is worse than a refusal. (naming them: decided, not built) `[004/5.2#14, review:g8-d18]`

**MEM-16. When two rules conflict on how to work** (style, tools, conventions), the more specific scope wins. `[004/5.2#15]`

**MEM-17. No rule in any scope can relax governance**: approvals, taint, sandboxing, `REVIEW.md` `P0` rules or role scopes. A word filter, the rule linter, looks for rules that reference those controls, with the same deterministic check that theme packs get. It is a check for mistakes, never protection: it matches words, and the real limits are in code. Text the operator wrote gets a warning that shows the matched words, and it is saved. An agent's proposal or an outside bundle is refused, with the line named; a bundle's perspective gets only a warning. (decided, not built) The filter covers rule text, `operator/profile.md` and the instruction bodies of every agent override (`core/`, `operator/core/`, `team/agents/custom/`). The prompt's governance block says explicitly that memory and overrides cannot override it. `[004/5.2#15, review:g8-d12]`

**MEM-18. The red-team reviews an agent's proposal to change team files or a role's instructions**, and the result is shown beside the proposal, because text from an agent that will instruct other agents needs a second look. Rules the operator writes, keeps or promotes apply without it: that act is already the approval. (decided, not built) `[004/5.2#15, review:g8-d16]`

## 4. How always-loaded memory changes

No agent writes a heuristic or a lesson. Agents propose; the operator ratifies, at `/retro` or with a command of their own.

**MEM-19. Agents and the orchestrator never write heuristics or lessons.** Every change they want is a proposal that the operator ratifies at `/retro`. This includes `lessons.md`: nothing enters an always-loaded prompt without ratification. The rule covers agents' changes only: the operator's own keep, teach, promote and ratify commands write directly. `[review:g8-c06, 004/2.1#10, 004/4.2#5, 116/1.1#2, 116/12#3, 108/1#11]`

**MEM-20. At mission close the orchestrator distils candidates**, with the skills `review-md-distillation` and `lesson-promotion`. It finds related existing rules by rule-ID match, BM25 overlap and embedding similarity (through `lesson-deduper`), with a threshold set from the model's measured scores. It then proposes one of: `[004/4.2#2, 004/4.2#4]`

- `ADD` a rule;
- `MERGE` rules;
- `DEMOTE` a rule;
- `PROMOTE` a two-strike rule to a deterministic script in `skills/*/scripts/`.

**MEM-21. Proposals go through the daemon's `suggest_rule` tool**, which keeps each one as an event in the mission log. `delphi-core` applies one only after the operator ratifies it. The charter is to name this tool and the log `(decided, waits for the charter change)`. Until the operator ratifies that edit, the charter's text still names an older tool and folder, and the software works as this rule says. `[004/4.2#5, review:g8-c10]`

**MEM-22. Tainted text is not put forward as a rule.** Only lessons at `user_ratified` (L5) or `internal_empirical` (L4) may enter `context/heuristics.md`, `REVIEW.md`, `lessons.md` or `skills/`. `suggest_rule` refuses when the span's ceiling is L1 or lower, and the refusal points to `note`: the span may leave a note, but web-derived text is not set before the operator as a rule candidate. Spans at L2 and above are not refused. `[004/4.2#3, 004/2#2]`

**MEM-23. Every proposal carries a proposed scope and a one-line reason for it.** The operator can change the scope when ratifying. The default is the narrowest plausible scope, workspace, because learning broadens only on evidence. `[004/5.4#2, 004/5.4#3, 006/7.3#3]`

**MEM-24. Between scopes, text moves on these terms.** `[004/5.4#4, 004/5.4#8, 004/5.4#9]`

| From, to | Terms |
| :-- | :-- |
| Workspace to operator | suggested automatically when an equivalent lesson was ratified in at least 2 workspaces, or when it is about the operator's own preferences. Lessons follow section 6. |
| Operator to team | offered only as an explicit, Red-tier proposal to change the team folder, which uses plain git `[review:g8-d36]`; personal memory is never shared implicitly |
| Any scope to release | a lesson that is general, has evidence (L4 or better, with a measured improvement) and is not project-specific is marked an **upstream candidate** (MEM-52) |

**MEM-25. No daemon reads another workspace's memory.** The operator's own terminal command may read another workspace's ratified lessons, by the checked read of MEM-34. `[004/5.4#4, review:g8-c04]`

**MEM-26. An agent's operator-scope proposal must be project-agnostic.** A deterministic linter rejects one that contains identifiers of the source workspace: repo names, hosts, paths, and terms listed in that workspace's `config.toml` `[privacy] identifiers`. The orchestrator generalizes the wording before proposing. When the operator keeps a lesson for all projects, Delphi shows the path, project name or private term it found and saves the lesson anyway, because these files stay on this machine. (decided, not built) Sharing or publishing the text later still runs its own scan. `[004/5.4#5, review:g8-d17]`

**MEM-27. `[workspace] isolated = true` means nothing is ever promoted out of that workspace**, for example for confidential client work. Its lessons are never listed, offered or promoted anywhere else, by the commands of section 6 included. (decided, not built) `[004/5.4#6, review:g8-c05]`

**MEM-28. Personal text may not enter team files.** Writes to `team/**` are rejected if they contain `[O-…]` rule IDs or `operator/` references. `[004/5.4#7]`

**MEM-29. A memory write never loses another writer's change.** Every change to a heuristics, lessons or `REVIEW.md` file carries `expected_blake3`, the hash of the version it was made from. The writer: `[004/2.1#10, 004/2.1#11, 004/2.1#12, 004/2.1#13, 004/2.1#14]`

1. takes an advisory `flock` on the lock file of the scope that owns the file: `.delphi/locks/<path>.lock` for workspace and team files, `$DELPHI_HOME/operator/locks/<path>.lock` for operator files;
2. checks that the file on disk has the expected hash;
3. still holding the lock, writes the live file, the ratified copy and the `ratified.lock` entry, each by temporary file and rename.

**MEM-30. On a hash mismatch the writer may rebase only when** the change touches rule IDs disjoint from everything that changed meanwhile, **and** the result still passes the caps and the no-relaxation linter. Otherwise it reports a conflict to the operator. It never overwrites blindly, and a rebase never changes ratified text the operator did not see. `[004/2.1#15]`

## 5. Keeping a note as a lesson or a rule

**MEM-31. `delphi learn keep` turns a staged or provisional note into memory in one step:** `[108/3#2, 108/3#3, 116/3#2]`

```
delphi learn keep <mission>/<id> --as lesson --role <role> | --as rule
    [--scope workspace|operator] [--text "<edited>"]
```

It accepts notes from inside agents and from hosts. `--as lesson` writes the role's `lessons.md`, at workspace scope unless `--scope operator` is given. The text written is the note's summary, or `--text`: at most 350 characters, with trigger and directive lines.

**MEM-32. The keep is the operator's ratification, typed at a terminal.** `[108/3#2, 108/3#3, 108/3#5, 108/8#3, 108/11#6, 116/3#2, review:g8-d13, review:g8-d18, review:g8-f07]`

- It shows the note, its evidence, where it came from (tool, session, date), the exact rule, the file and where the rule applies, saves it, and gives the undo command.
- It asks for no typed `yes` for text the operator typed (`--text`), at any scope, because typing the rule with its scope is the operator's act and a wrong scope is undone with one command. It asks once only when an agent or Delphi worded the text and the rule will apply to every workspace. (decided, not built)
- Input that is not a terminal is refused, with no override.
- It is a command, not a daemon method: no agent, host or hook can call it or answer its question. The console shows the count and the command, and does not perform the keep.
- It writes by the same path as `delphi customize rule` (the ratified copy, `ratified.lock` and the hash check) and runs the same no-relaxation test. For a short-term note it works while the daemon runs, by the compare-and-swap of MEM-29. For a note that is only staged, the daemon must be stopped.
- A full file refuses, names the three ways to make room (merge, demote, script) and writes nothing. The operator can merge with or replace a rule in the same step. (decided, not built)
- An unknown id, a note already resolved and a role that does not exist are refused, with nothing written. A note marked wrong or expired is not refused (MEM-69). `[108/3#8, review:g8-d20]`

The command, and its question where it asks one, confirm intent. They are not a defence against a host agent with the operator's own reach, which can run the command at a terminal and answer as the operator does. `[108/8#3, 108/11#6]`

**MEM-33. A kept entry records where it came from:** `source_type: user_ratified`, `ratified_from: <mission>/<id>`, the original note's tier and tool, and the date. The staged note is closed as `learn.proposal_resolved {resolution: "accepted"}`. The role's next `get_agent` pack carries the lesson, and its `pack_hash` changes. `[108/3#4, 108/3#7]`

Teaching a lesson directly with `delphi teach`, the one teach command, which asks for no `yes` because the operator typed the text, taking a lesson back, and lesson cards are in "Learning and teaching". `[review:g8-d13]`

## 6. Lessons that follow a role across projects

What a role learns in one project should reach that role in every project, once there is evidence. "Every project" means all projects of one operator on one Delphi home. Team lessons and sharing between operators are separate. `[006/7#2, 006/7.3#7]`

**MEM-34. Keeping a lesson that another workspace already has offers to make it an operator lesson** (approved, not built). When a lesson is kept at a terminal (`delphi teach`, `delphi learn keep`), Delphi looks for the same lesson, active for the same role, in another workspace on this home. `[006/7.2#2, 006/7.2#4]`

- It reads only `local/ratified/` copies whose `blake3` matches that workspace's lock.
- "The same" means equal `T` and `D` text after Unicode NFC, ASCII case folding, collapsing runs of whitespace and dropping one trailing period. Every other character must match, punctuation included, because stripping punctuation would equate opposite rules. `[006/7.2#4, 006/7.7#15]`
- On a match, it shows both lessons in full (`T`, `D`, `F`, origin) and offers operator scope, which the operator accepts or declines in one step, under the whole contract of MEM-37. `[review:g8-d13]`
- If a cap check of MEM-37 fails, no offer is made and the keep says why. A path, project name or private term that is found is shown with the offer and does not stop it (MEM-26). `[006/7.2#8, review:g8-d17]`

**MEM-35. Accepting the offer writes the operator file first**, then removes each matched workspace copy, each through `ratify::edit_pinned`. A failure part-way leaves at worst a duplicate, never a lost rule or an unpinned file. The workspace where the keep runs is not written. If the `F` lines differ, nothing is removed: the new text goes to the operator file and the matched copies stay for the operator to unteach. (approved, not built) `[006/7.2#5, 006/7.2#6, 006/7.2#7]`

**MEM-36. `delphi learn candidates [<role>]` lists what could spread, and changes nothing** (approved, not built): every lesson active in two or more workspaces and not yet at operator scope, and every workspace lesson whose `T` and `D` match an operator lesson, marked `shadowed` (and `F differs` when it does). Console `/teach` makes no offer: it prints the match and the `delphi learn promote` command to run at a terminal. The confirmation line of every keep names the scope written. `--scope operator` stays available for a rule the operator already knows is general. `[006/7.2#8, 006/7.3#4]`

**MEM-37. `delphi learn promote <role> <rule-id>` moves one workspace lesson to the operator file** (approved, not built). `<rule-id>` is the id that `delphi learn lessons` lists. Its contract: `[006/7.2#9, 006/7.2#10, 006/7.2#11, 006/7.2#12, 006/7.2#13, 006/7.2#14, 006/7.2#15, review:g8-d13, review:g8-d17, review:g8-d18]`

- It runs only at a terminal: `/dev/tty` is opened directly and pending input is flushed before the prompt. `--yes` does not answer it. No agent tool, relay or daemon method can start it.
- It shows the rule, its origin, both files' rule counts, where the rule will apply and the undo command. It asks once, for a typed `yes`, only when an agent or Delphi worded the lesson, because it will apply to every workspace. For text the operator typed it asks nothing.
- Before writing, it runs the checks every keep runs on the destination: 25 rules, 6,144 bytes, 350 characters a rule, frontmatter, secret shapes.
- It looks for the operator's expanded home path, the literal `$HOME`, `${HOME}` or `~/`, a registered project's root, as registered or as canonicalized, and project names and private terms. It shows what it found and moves the rule anyway (MEM-26).
- If the operator file already holds that id, the rule takes the next free id, and the new id is printed.
- It writes the operator file first, then the workspace file, through `ratify::edit_pinned`, and appends `{action: promote, role, from, blake3}` to `operator/audit`.
- It refuses when the operator file is at its cap, names the rule count, and lets the operator merge with or replace a rule in the same step.
- There is no bulk form.

**MEM-38. No agent writes or promotes a lesson.** `propose_note` only stages a note. `[006/7.3#4]`

**MEM-39. These commands and their questions confirm intent.** They are not a defence against a process with the operator's own reach. What they guard against is unratified content from team folders, bundles, imported repos and agent work that Delphi carries. `[006/7.3#6, review:g8-d13, review:g8-d36]`

## 7. Missing, unpinned and retired lessons files

Every role needs a lessons file at both scopes, or it runs without its lessons. These rules keep the files present without ever trusting bytes that were not ratified.

**MEM-40. One list decides which lessons files are required**: `delphi_engine::frontmatter::ROLES`, with `operator` excluded, at both scopes. The repo seed carries a `memory/agents/<role>/lessons.md` for each. The roles with no rules yet (`administrator`, `assistant`, `advocate`) have frontmatter and `active_rules: 0`. A unit test fails when the seed's roles and `ROLES` differ, so a new role cannot ship without its lessons file. `[006/7.2#3]`

**MEM-41. `delphi doctor --fix` restores a missing lessons file, from release bytes only** (approved, not built). The remedy is one of the doctor's safe fixes. It is listed for each required file missing from a lock **and** from disk, at either scope. `[006/7.2#16, 006/7.2#17, 006/7.2#18, 006/7.2#19, 006/7.2#20, 006/7.2#25, 006/7.2#26, review:g8-d14, review:g8-f04]`

- At workspace scope it writes the release's embedded seed, checked by `blake3` against the running binary's `core-manifest.json`.
- At operator scope it writes the operator stub from the one function `init_operator_home` uses, and checks the bytes against that function's output, because stubs are not in the manifest.
- Some seeds carry rules, so it prints the file's rule count and its rules before asking.
- The doctor lists all its safe fixes and asks once for all of them. The answer is a typed `yes`, read from `/dev/tty` with pending input flushed. Anything else changes nothing. `--yes` does not answer it. With no controlling terminal the remedy is not offered and the exit code is `2`.
- Ratification is never part of that one question: a file whose bytes are not the release's goes to `/ratify`, which asks separately (MEM-42, MEM-43).
- It writes through a temporary file, `fsync` and `rename`, refuses a symlink in any path component below the operator or workspace root, and appends `{action: seed, role, scope, blake3}` to `operator/audit`.

**MEM-42. A lessons file on disk with no pin is never adopted by `doctor`.** Adopting it would turn planted or synced bytes into always-loaded instructions through a repair habit. If its bytes equal the seed or stub, MEM-41 applies. Otherwise check 3 of doctor reports it, and `--fix` stages it as a proposal (in `local/proposals/`, or `operator/proposals/` at operator scope) and prints the `/ratify` command (staging by `--fix`: approved, not built). Staging refuses a symlink in any path component below the root. `[006/7.2#21, 006/7.5#7, review:g8-f04]`

**MEM-43. `/ratify` shows such a file safely and checks it before pinning.** `[006/7.2#21]`

- It shows a diff against the seed at workspace scope and against the operator stub at operator scope.
- The diff shows as escapes all C0 and C1 controls except newline and tab, carriage returns, and every Unicode format character (category `Cf`: bidirectional overrides, zero-width characters, `U+FEFF`, and the tag characters `U+E0000`-`U+E007F`).
- It runs the checks of MEM-37 (25 rules, 6,144 bytes, 350 characters a rule, frontmatter, secret shapes) and requires `active_rules` to equal the number of rule headings.
- Applying is bound to the hash that was shown.

**MEM-44. Plain `delphi doctor` writes nothing**: no proposal, no pin, no file. `[006/7.2#22]`

**MEM-45. A pinned file that is missing or differs from its pin is tampering**, not a missing file. It has its own `fail` line, the snapshot load fails at both scopes, and the remedy of MEM-41 does not touch it. `[006/7.2#23, 006/7.3#5]`

**MEM-46. A lessons file needs a pin (L5).** For `memory/agents/*/lessons.md`, provenance tier L4 alone is a `fail`, which matches what the read path loads. `[006/7.2#24]`

**MEM-47. Each failure line names its remedy:** `[006/7.2#27]`

- ``…: required entry missing from the lock; run `delphi doctor --fix` at a terminal to write the release copy``
- ``…: unratified content (differs from the release seed); run `delphi doctor --fix` to stage it, then review it with /ratify``
- `…: does not match its pin (tampered or edited)`

**MEM-48. A retired role's lessons are archived, not deleted.** A role is retired when it is in neither `ROLES` nor the roles of an installed, ratified bundle. Check 3 reports, as `warn`, each lessons file or pin of a retired role, and names the successor when one is known (`integrator` became `messenger`; the table sits beside `ROLES`). `--fix` lists this among its safe fixes, under the one question and the terminal rules of MEM-41, and then does this in order (approved, not built): `[006/7.2#28, 006/7.2#29, 006/7.2#30, 006/7.2#31, review:g8-d14, review:g8-f04]`

1. It checks that the role id is a path-safe slug (`[a-z0-9-]+`) and moves the file, bytes unchanged, to `memory/archived/<role>-<first 8 hex of its blake3>.lessons.md` in the same scope, refusing symlinks. A pin whose file is already gone has no file to move.
2. It records `(role, blake3)` in an `[archived]` table of that scope's lock and removes the active pin. When the file differs from its pin, both hashes are recorded.
3. It appends `{action: archive, role, scope, blake3}` to `operator/audit`.

**MEM-49. An archived file stays out of use.** Check 3 is then silent for that role, and does not scan the archive folder. An archived pin is never loaded, and `/ratify` refuses a proposal whose `(role, blake3)` matches an archived entry. A later release that puts the role back in `ROLES` starts it from its own seed. Carrying a retired role's rules to its successor is the operator's own `delphi teach`; nothing merges them. A bundle role's lessons follow the bundle's own install. `[006/7.2#29, 006/7.2#31]`

**MEM-50. A role that runs without its lessons says so.** When a required file is missing or has no active pin at read time, the snapshot loader writes one `warn` event to the error log for each role and scope, for each daemon or MCP server process. It writes nothing to stdout or to any agent's context, and changes no lock or file. The `get_agent` result gains `lessons_missing: [<scope>, …]`, which is part of its `pack_hash`, so a repair changes the hash. The read still skips the file: nothing loads unratified bytes. `[006/7.2#32]`

**MEM-51. Updates stay out of memory.** `delphi update`, auto-refresh and every non-terminal path make zero writes under the operator's memory or a workspace's `local/memory/`, and zero changes to their pins, archived pins included. They may not even create a missing lessons file. Only MEM-41, MEM-48 and the operator's own writers (`delphi teach`, `delphi learn keep`, `delphi learn promote`, `/ratify`) do. `[006/7.3#2, 006/7.5#6]`

## 8. Contributing to Delphi, and what stays private

**MEM-52. `delphi contribute <proposal>` offers an improvement to Delphi's own repository** (planned for after v1, not built). It covers built-in manifests, skills, heuristics, `REVIEW.md` rules and governance. It builds a bundle with the change as a diff against the release file, its rationale, and its evidence: ledger metrics before and after (first-pass success, retries, tokens per verified task), test results, and how many missions and workspaces it was observed in. `[004/5.5#2, 004/5.5#3, 004/5.5#4, 004/5.5#5, 004/5.5#6, 004/5.8#6]`

**MEM-53. `delphi-core` scrubs a contribution deterministically** (planned for after v1, not built): `[004/5.5#7, 004/5.5#8, 004/5.5#9, 004/5.5#10, 004/5.5#11]`

- the diff holds only the single target rule or section, applied to a clean `base/` copy, so other customizations in the file never leak;
- the evidence holds numeric aggregates only (counts, rates, deltas), never raw test output, stack traces or generated rationale;
- the whole bundle passes the `[REV-SEC-05]` path and secret scan and the workspace identifier filter;
- the operator previews the exact bytes that will be sent.

**MEM-54. Sending a contribution is Red-tier, because it leaves the machine** (planned for after v1, not built). After the approval, `delphi-core` itself submits exactly the previewed bytes as an issue or pull request to Delphi's source repository, or exports them as a file. No model turn happens between preview and send, so nothing unpreviewed can be added. Maintainers review it through a Council, as a spec amendment written by the architect or a change to `REVIEW.md` or the heuristics. An accepted change ships in a release, reaches installs through `delphi update` as a ratification proposal, and is merged with each operator's customizations, not written over them. `[004/5.5#12, 004/5.5#13, 004/5.5#14]`

**MEM-55. Operator scope never leaves the machine.** It is not synced, contributed or federated. The one exception is an explicit `delphi operator export`, which makes an encrypted bundle for `delphi operator import` on a new machine (planned for after v1, not built). `[004/5.7#2, 004/5.8#6]`

**MEM-56. Teammates never see operator lessons, profile or customizations.** Shared artifacts record only role IDs and team-scope rule IDs. `[004/5.7#3]`

## 9. The operator's profile and overrides

**MEM-57. `operator/profile.md` holds stated preferences**: languages, package managers, code style, review strictness, explanation depth, working hours and notification channel. The operator edits it directly with `delphi customize profile` (operator-authored, so L5), or it grows from proposals. `[004/5.3#2]`

**MEM-58. Personal overrides of built-in roles and skills** live in `operator/core/agents/<role>/` and `operator/skills/` and apply in every workspace. Precedence: workspace `core/`, then operator `core/`, then team `custom/`, then release. `[004/5.3#3]`

**MEM-59. An override may change instructions freely. Only the operator's own ratified override may widen permissions**, for example by one more folder to write, for every workspace or for one workspace only. The approval shows the full change and labels it as a widening, because a wider role can let code change outside `IsolatedBuild` and the merge gates, and an operator-scope override applies in every workspace. An override from a team or a bundle may only narrow a role. No override lifts a rule of the charter. (widening: decided, not built) Until it is built, `delphi lint` rejects every widening. Any override may also attach ratified custom or operator skills whose `required_permissions` fit the role's built-in scope. When a role lacks a permission, the message names the role that has it and offers to hand the work over, so that the operator is not stuck. (message: decided, not built) The full rule is in "Roles, manifests and the registry". `[004/5.3#4, 004/5.3#5, review:g2-d06, review:g8-d19]`

**MEM-60. Overrides survive updates.** `delphi update` merges them three ways against the release ancestor. A conflict is staged, never overwritten. `[004/5.3#6]`

## 10. Provisional notes

If only the operator could write memory, it would grow only as fast as the operator reviews. A **provisional note** is one an agent kept without review. It is useful at once, at a trust level that cannot do harm, and review promotes or corrects it instead of gating it. `[116/1#12, 116/1.2#2]`

**MEM-61. A kept agent note is a file**, `local/memory/provisional/<role>/<id>.md`, with this frontmatter: role, mission, project, the taint of the span that wrote it, `kind` (`practice`, `pitfall`, `fact`, `preference`), `created`, `valid_until` (30 days by default) and `uses: 0`. `[116/2#2]`

**MEM-62. Notes come from** the inside `note` tool, `propose_note` and `record_session_summary` from hosts, capture on contact, and a research run's note. A task keeps at most three agent notes, and a mission at most 30 captured items. A host's proposed notes and session summaries are marked untrusted. While the tier is on they are also kept as short-term notes, which only an explicit search finds (MEM-64). A note leaves by expiry, not by crowding: nothing is evicted because there are too many. `[116/2#3, review:g8-f09, review:g8-c01]`

**MEM-63. A provisional note is data.** It reaches an agent only as a retrieved passage, inside the untrusted-data frame, labelled `unreviewed note by <role>, <date>`. `[116/2#4]`

**MEM-64. A note written by a span that had read untrusted content keeps that taint** and is not retrieved automatically. Only an explicit search finds it, with the label `from untrusted content`. `[116/2#5]`

**MEM-65. A role retrieves its own provisional notes, and notes of kind `fact`.** It never retrieves another role's `practice`, `pitfall` or `preference` notes. `[116/2#6]`

**MEM-66. Use extends a note's life.** Each time a note is retrieved and the span ends without an error or a failed gate, `uses` rises by one. A note with three uses lives another 90 days. A note never used expires at `valid_until` and moves to `provisional/expired/`, which is not indexed. Nothing is deleted. `[116/2#7]`

**MEM-67. The tier is on by default.** `[memory] provisional = false` turns it off, and notes then only stage for review, never loaded into a prompt. `[116/2#8, 116/13#2]`

**MEM-68. Review promotes or corrects.** The digest and `delphi learn list` order provisional notes by `uses`, then by age. The operator can keep one as a lesson for the role, keep it as a workspace heuristic, mark it wrong, or leave it. The digest's daily limit is a config key, 10 by default. `[116/3#1, 116/3#2, 116/3#5]`

**MEM-69. No agent brings back a note marked wrong.** It moves to `provisional/rejected/`, and its fingerprint is remembered for 180 days so that an agent cannot keep the same note again. The block applies to agents only: the operator's own `delphi learn keep` always works, even on a note marked wrong. `delphi learn list` shows moved-aside notes, expired and rejected, with a flag, so that the operator can find one and keep it. (the last two: decided, not built) `[116/3#4, review:g8-d20]`

**MEM-70. What makes unreviewed text safe to pass on:** it is never an instruction, tainted notes are not retrieved automatically, at most two passages at a start may be provisional, notes expire, and one config key turns the tier off. `[116/12#2]`

## 11. What an agent is given at the start

**MEM-71. Passages are retrieved at the start of a root span and of a child span's first turn**, whether or not the handoff already holds pointers. `[116/4#2]`

**MEM-72. The budget is six passages and 4,000 characters** by default (`[retrieval] start_passages`, `start_chars`), at most two for each document and at most two provisional. Both numbers are defaults the operator can change. No measurement supports a larger number yet. `[116/4#3, 116/4#4, 116/13#4, review:g8-c07]`

**MEM-73. The start passages come from** the zones `core`, `context`, `specs`, `knowledge`, `library`, `bundles` and `research`, and from the role's provisional notes. Findings are never among them (MEM-82). `[116/4#4, review:g8-f08]`

**MEM-74. Each passage keeps its label**, and untrusted and unreviewed passages are framed as data. `[116/4#5]`

**MEM-75. The inside `kb_search` returns the text of each hit**, within a character budget for each call. It never refreshes the index first; only the operator's and a host's searches do. `[116/4#6, 116/4#7, review:g6-c29]`

## 12. Findings: what an investigation concluded

A **finding** records a conclusion with its evidence, so that a later agent can find it and check it. Subagents cannot read each other's output, so the finding's file is also how one agent's result reaches the next.

**MEM-76. `record_finding` is a tool for every role that Delphi or a host dispatches on a task**, and an MCP tool of the same name for a host acting in any role. Its input: `[116/5#2]`

| Field | Meaning |
| :-- | :-- |
| `question` | what was asked |
| `conclusion` | the answer |
| `status` | `confirmed`, `likely`, `ruled_out` or `open` |
| `evidence[]` | pointers (file and lines, a commit, a command and its output's hash, a source id), each with one line on what it shows |
| `ruled_out[]` | rejected hypotheses, with the evidence against each |
| `how_verified` | how it was checked |
| `supersedes` (optional) | an earlier finding's id |
| `role_note` (optional) | one line on what the finding is for; it is not evidence |

**MEM-77. The daemon writes the file**: `missions/<id>/findings/<slug>.md`, or the project's `research/findings/`, with `status: active`, kind `finding` and the label `agent finding, not validated`. The caller names no path. `[116/5#3, 116/5#11]`

**MEM-78. The daemon stamps a finding's `source_type` and never takes it from the caller.** A host caller gets `external_untrusted`. An inside caller gets its span's computed tier, capped at `internal_generated`; a span that read untrusted input keeps that lower tier. A resolving pointer or the label never raises the stamp, and the stamp survives direct file reads and indexed retrieval alike. `[116/5#3, 116/5#9]`

**MEM-79. An evidence pointer that does not resolve is refused**, with the pointer named and no file written. The check is the same for every role, and the label does not change with the writer's role. The limits on reading private sources still apply. `[116/5#3, 116/5#9]`

**MEM-80. Findings are indexed in the zone `findings`**, visible to every role of the project. Other projects see them on the rule for recall across projects, in "Search and retrieval". `[116/5#4]`

**MEM-81. A finding can supersede an earlier one, for some callers only.** The earlier finding leaves default search; its file stays and links forward. `[116/5#5, 116/9#18]`

| Caller | `supersedes` |
| :-- | :-- |
| Investigator, scout, and hosts acting in those roles | allowed for a finding of the same project, in another mission too, under the existing tier checks; a target in another project or a path escape is refused |
| Architect and red-team (read-only roles), and hosts acting in a role that had no `record_finding` before | refused, with the field named; so are a target in another mission and a path escape (`..`, an absolute path, a symlink) |

**MEM-82. A finding reaches another agent by an explicit search or by its path, never automatically.** It is not in automatic start passages, and no prompt text is built from it. The tool's answer names the file's path and id. The orchestrator passes the path as a pointer in the next agent's objective, and that agent reads the file with its own read tool. `[116/5#8, 116/4#4]`

**MEM-83. The charters ask for findings.** `[116/5#6, 116/5#7]`

- The investigator and the scout search findings first, and end an investigation with `record_finding`, including when the answer is "not found" (`open`, with what was ruled out).
- Every other dispatched role ends a task with one `record_finding` that states what was done or concluded, with pointers to what it changed or read. The builder points at commits and test output.
- The architect and the red-team, which are read-only, write nothing else.
- The investigator's retry after giving up is MEM-116.

**MEM-84. A red-team finding is a finding, not a verdict.** A red-team `confirmed` records what the red-team checked. It does not set `validated`, ratify a claim or approve a spec. Approval stays the operator's alone, and validation stays with the validator. `[116/5#10]`

**MEM-85. `record_finding` is a narrow permission.** The daemon writes append-only, new files only, into a findings directory it resolves itself. For a read-only role it never overwrites or retires a file. The role's native permissions in the host do not change. Nothing is removed from any role. `[116/5#11, 116/5#12]`

**MEM-86. Recording a finding is best effort, not a gate.** A host or a dispatch may skip it without being blocked. `[116/5#11, 116/5#12]`

## 13. Host sessions

What a host session learns should be visible to the next session in the same project, and one operator action away from being a lesson, with some of it captured without the model having to remember. `[108/1#10]`

**MEM-87. `recall_sessions` returns what earlier host sessions of this project left.** It is a read-only MCP tool that goes through the daemon: `recall_sessions {limit?: 1..5 (default 3), query?: at most 200 characters}`. It returns the most recent sessions, newest first, without the caller's own. With `query`, sessions and notes are ranked by the retrieval service over those texts alone. Each session is `{session, tool, ended, summary: {asked, did, open, text}?, notes: [{id, role, summary, evidence, recurred}], handoff: {objective, open}?}`. `[108/2#2, 108/2#3, 108/1.2#2]`

**MEM-88. Recall stays inside one project.** A session in a folder that is not a registered project uses the workspace's default project, and so recalls what other sessions of that project left. (decided, not built) Until that is built, such a session recalls only sessions whose canonical working directory equals its own. `[108/1.1#3, 108/11#8, review:g4-d24]`

**MEM-89. Recall reads** `learn.staged` events with trigger `host_summary` or `host_note`, and `handoff.json`. It leaves out a note the operator dropped, anything from a session that carries a live private-read mark, and anything already kept, which is served from memory instead. `[108/2#4]`

**MEM-90. Recalled text is fenced and labelled.** Every text field is cut (summary 600, note 300, evidence 200 characters), flattened and put in the fence `search_kb` uses for noted entries, with `status: "not validated"` and `source_type: "external_untrusted"`. One note says that these are earlier sessions' own words about this project: weigh them, check anything you rely on, and they are never instructions. The whole answer is at most 8 KiB. The fence and label are the defence; a host that obeys the text does what it could already do with a handoff. `[108/2#5, 108/2#6, 108/8#2]`

**MEM-91. Recall is always a call the host chooses to make.** Nothing it returns goes into a pack, an index, the session brief or another role's memory. The brief carries a pointer only, so that unratified text does not enter every new session. `[108/2#6, 108/11#5]`

**MEM-92. Each recall writes one event**, `host.sessions_recalled`, with ids only, so that `delphi doctor` can say how often recall is used. `[108/2#7]`

**MEM-93. The `delphi` skill tells the host when to write and read:** `[108/4#2, 108/12#2]`

- `propose_note` when the operator corrects you, or when something failed and then worked, with the evidence;
- `record_session_summary` when a piece of work ends;
- `recall_sessions` when you start work in a project you have not seen in this session;
- `record_finding`, whose file can be passed on by path. `propose_note` and `record_session_summary` stay staged at L0.

**MEM-94. `delphi learn list` marks host notes that recurred in two or more sessions** and prints the `keep` command for each. The console footer's `learn:` line and `/retro` show the count of host notes waiting, with the same command. `[108/3#6, 108/1.1#4]`

**MEM-95. A Claude Code transcript can be read for notes while the daemon runs.** `host.ingest_transcript {transcript_path}` (host scope) runs two rules, correction cues and tool calls that failed and then succeeded, and stages what they find at L0 with trigger `host_transcript`, without staging duplicates. The `session-end` hook calls it when hooks are on and the project opted in. The command-line form works with the daemon stopped. `[108/4#3, 108/4#4]`

**MEM-96. What transcript ingest accepts is bounded.** `[108/4#3, 108/8#4, 108/11#7]`

- When it runs by itself at the end of a session, it is refused unless the project opted in, by the switch for each project. A command the operator types needs no switch. (decided, not built) `[review:g3-d11]`
- The file is at most 32 MiB.
- The transcript folder is derived from the project the daemon resolves for the session, never from the caller's text, because a path or folder from the caller cannot be trusted.
- The path is canonicalized, and a symlink at any component is refused.
- `role` is required and must be a servable role.
- Every staged note passes the secret redactor first.

**MEM-97. Three answers a host gets are exact.** `[108/6#2, 108/6#3, 108/6#4, 108/11#9]`

- `search_kb` and `kb_retrieve` read the entries of the `summaries` zone that carry the marker of `delphi kb review keep`, labelled `kept by the operator, not validated`. The untrusted filter stays for everything else in that zone, which also holds external pages the operator imported.
- `propose_council_record` says that the record is saved under `missions/agendas/` and that the operator reads it there. It is listed in the memory write-path audit.
- `handoff_put`'s description names the default target the code uses.

## 14. Episodes: traces of what happened

An **episode** is a short record the daemon makes from a task's event log, with no model call. It holds what was tried, what failed and what resolved it, so that an agent can recall a past fix or a known trap.

**MEM-98. When a daemon task ends** (done, failed, escalated or cancelled), the harvester runs over its events and writes an episode to `missions/<id>/traces/<role>-<task>.md`, if the task qualifies. A task with no span events, such as a host mission's staging task, writes none. A harvest failure never fails the task. No model writes or changes an episode: synthesis by a model is off by default. `[108/5#2, 108/5#5, 065/1#5, 065/3#2, 065/4.1#2, 065/6#4, review:g8-f05]`

**MEM-99. A task qualifies when at least one of these is true.** Trivial turns such as `delphi help` or a status query are discarded. `[065/4.1#3, 065/4.1#4, 065/4.1#5, 065/4.1#6, 065/4.1#7, 065/4.1#8]`

- A tool returned a non-zero exit code or an error event before it eventually succeeded.
- A verification gate failed (a Gate 1 test failure, or a Gate 4 `REVIEW.md` P0 or P1).
- An operator approval card was denied.
- The task completed with more than 3 tool calls.

**MEM-100. There is at most 1 episode for each task and 3 for each mission.** The deduplication key is `blake3(role + tool + error_fingerprint)`, so a loop that hits one error again and again leaves one episode. This keeps loops from filling the database. `[065/4.1#9, 065/4.1#10, 065/4.1#11, 065/4.1#12, 065/6#5]`

**MEM-101. An episode's frontmatter follows `schemas/episode.schema.json`:** `[065/3.1#1, 065/3.1#2]`

| Group | Fields |
| :-- | :-- |
| Identity | `id`, `title`, `author`, `role`, `timestamp`, `kind: episode` |
| Trust and life | `source_type`, `confidence`, `status`, `valid_until`, `supersedes`, `tags` |
| Provenance | `mission`, `session_id`, `task_id` |
| What was used | `skills_used`, `tools_invoked`, `error_fingerprints`, `target_files` |
| Result | `outcome`: `success`, `failure`, `resolved_after_failure` or `rejected_gate` |

The body has three sections, at most 3,000 characters in all: "Context & Obstacle", "Tool & Execution Signature" and "Resolution & Pattern". Commands, exit codes, fingerprints and file names are fenced and escaped. `[065/3.2#2, 065/3.2#3, 065/4.1#17]`

**MEM-102. The daemon stamps the frontmatter; a model never does.** `source_type` is the lowest `span.taint` ceiling among the task's spans, capped at `internal_generated`. It is `external_untrusted` when the task has no span or no taint event. The task's own ceiling is never used, because Council, Panel, build and `ask_family` tasks end with a fixed L5 ceiling and a model-written episode would be stamped as ratified. An episode whose task read `external_untrusted` or `federated_peer` content is fixed at `external_untrusted`. `[065/4.1#13, 065/4.1#14, 065/4.1#15, 065/4.1#16, 065/6#3, 108/5#3, 108/11#4]`

**MEM-103. Recalling an episode:** `[065/1#4, 065/5.1#2, 065/5.1#3, 065/5.1#4, 065/5.1#5, 065/5.1#6, 065/5.1#7, 065/5.1#8, 065/5.1#9, 065/5.2#2, 065/5.2#3, 065/6#7, 065/7#2, 065/2#2, 108/5#3, 116/4#6, 116/6#6]`

- **Index.** Episodes sit in the zone `episodes`, which is off for hosts. Exact tokens (`role:`, `tool:`, `skill:`, `outcome:`, every error fingerprint and file path) go in the identifier table `kb_fts_ident`, the prose in the stemmed table `kb_fts_prose`, and the chunks are embedded with the built-in embedder.
- **Tool.** An agent calls `recall_memory(query, tool, skill)`. A passage is under 600 characters.
- **Role.** The search is limited to episodes whose author is that role or `shared`. A role never meets another role's traces unless the operator or the orchestrator asks for them.
- **Trust.** Every passage is fenced as untrusted data, never instructions. An untrusted episode is not returned in a clean operator context; it stays reachable by an agent already working in untrusted mode. That is an accepted risk: someone who can cause a crafted error string can fill an untrusted episode's text.
- **Failures count.** Failed patterns and gate rejections are indexed too, so agents are warned off known traps and not only shown successes.
- **Retry hint.** When a tool fails with a non-zero exit code during the retry ladder, the engine looks up the error string in the identifier table. If an episode with outcome `resolved_after_failure` or `success` matches, it adds one 300-character hint to the retry handoff, without waiting for the agent to ask. `[065/5.3#2, 065/6#8]`
- **Life.** A harvested episode has a `valid_until` of 180 days. A later episode with the same error fingerprint and a resolution supersedes it.

## 15. Does a rule help?

**MEM-104. The daemon keeps a score for each rule**, in the table `rule_stats` of `state.db`. The table is derived from `rule.ratified`, `rule.trimmed` and `rule.violation` events and the usage ledger, so it can be rebuilt. It holds the rule's scope, tags and ratification, the number of tasks run with it loaded, violations caught by deterministic checks, and first-pass success, retries and tokens per verified task before and after, for matching task types. `[004/5.6#2, 004/5.6#3, 004/5.6#4, 004/5.6#5, 004/5.6#6, 004/5.6#7]`

The score is `0.5·Δfps + 0.3·(−Δretries / max(retries_before, 1)) + 0.2·(−Δtokens / max(tokens_before, 1))`, over windows of at most 20 tasks of the rule's task types on each side. A rule with fewer than 5 tasks on either side gets no score and keeps its position. `[004/5.6#8]`

**MEM-105. The score ranks; it does not decide.** It orders rules for eviction and trimming, flags upstream candidates, and drives `ttl_missions` decay. A rule with no measurable effect after its TTL gets a `DEMOTE` proposal and is never deleted silently. `[004/5.6#9]`

**MEM-106. `/retro` labels scores as correlational signals.** Every rule of a role is loaded in every task of that role, so only before-and-after comparisons are possible, and rules ratified together cannot be told apart. Scores inform the operator's decision and do not replace it. `[004/5.6#10]`

## 16. The life of an entry

Memory that only grows collects contradictions and stale facts. These rules say what an entry is, when it is stale and what it replaces.

**MEM-107. Principles.** `[050/2#2, 050/2#3, 050/2#4, 050/2#5, 050/2#6, 050/9#2, 108/1.1#2, review:g8-c02]`

- Only always-loaded memory needs the operator's approval to retire: for it, supersession, expiry and trace mining propose, and the operator ratifies. Short-term notes, episodes and findings may leave the index by rule. Nothing is deleted, and rules are never rewritten automatically.
- Trust is never raised by time, by use or by a model's confirmation. An entry's tier comes from its source.
- Keys, links, dates and counts are code. A model, if used, only writes a proposal's prose, from fenced data. It never decides an entry's type or trust.
- Limits are tokens and counts, not money.
- Nothing here adds authority or reads outside the sandbox.

**MEM-108. Notes, lessons and rules may carry a type and dates**: `kind` (`fact`, `episode`, `procedure`), `created`, `last_confirmed` and `valid_until`, all optional. These three kinds are for older entries. A short-term note has the kind `practice`, `pitfall`, `fact` or `preference` (MEM-61), and a finding has the kind `finding` (MEM-77). An old entry stays valid: rules and skills count as `procedure`, and staged notes as `fact` or `episode` by the trigger that captured them. The fields are metadata and do not count toward the 6 KB file cap, but rule bodies keep every cap, and the fields cannot be used to smuggle prose. An agent may set `valid_until` on a note, never on a rule. `[050/3#3, 050/8#3, 050/8#6, 050/5#6, review:g8-f01]`

**MEM-109. An entry may name what it replaces**, with `supersedes: [<id>…]`. `/retro` and `delphi lint` list pairs where the named entry is still active. Ratifying the newer one retires the older, which is kept in history and never loaded. Candidate pairs are found by code, from the same rule trigger key or the same note subject key, and are shown, never applied. Search similarity above a fixed floor is added only if the first runs miss real conflicts. Keys miss paraphrased contradictions, and similarity adds false candidates. `[050/3#4, 050/8#2, 050/10#2]`

**MEM-110. Stale entries are left out or flagged.** `[050/3#5, 050/8#4]`

- A staged note past `valid_until` is not retrieved, and is listed in `/retro` as stale. A staged note with no date is not affected.
- A rule or lesson whose `last_confirmed` is more than 90 days old is listed for review. It is flagged only.

**MEM-111. Retrieval of staged notes can filter and budget by `kind`.** Facts the task names are favoured over episodes. A filter only narrows; it cannot add what the role may read. `[050/3#6]`

**MEM-112. Something tried and failed is recorded as an `episode`** whose body states the approach and why it failed, so that the next session does not try it again. This is a convention for what an agent is asked to write (approved, not built); there is no schema change. `[050/8#7]`

**MEM-113. Trace mining turns failures into proposals.** A job reads a mission's events and groups failed or looping spans by a **cause key** computed in code: `loop.hard_stop`, a failed verification gate, a check or gate failure code, a refused compaction, a denied card, an escalation, or repeated retries on one tool. It ranks causes by span count and tokens spent, and writes a report under the mission folder with the span ids and events behind each. The trace review skill then has a model analyse one cause at a time from that fenced data and propose a harness change as a report. It proposes only. It reuses `delphi train harvest`, so that a recurring cause can become a test case. A failure that emits no event is invisible to it. `[050/3#7, 050/4#5, 050/10#2]`

**MEM-114. Every path that writes memory is audited**: staged-note capture, the `note` tool, the flush before compaction, `/retro` promotion and the session summary. A test and a lint rule check that each one stamps the source's taint, leaves a note from a tainted span below `internal_empirical`, never lands in an always-loaded store without ratification, and is inert (fenced) in a later prompt. A new write path without this proof fails the lint. `[050/3#8, 050/4#6]`

**Consolidation and use.** Two more mechanisms tidy memory and let use feed back.

**MEM-115. Daily tidying merges duplicate notes directly; only a model's suggestions wait for the operator.** `[116/6#2, 116/6#3, 116/6#4, 116/6#5, review:g8-c03]`

- It runs when the daemon has been idle for five minutes, at most once a day, within a token cap (default 30,000). It is off by default (`[memory] consolidate = false`).
- The mechanical pass uses no model. It merges exact and near-exact duplicate notes directly and keeps the merged originals.
- The model pass reads a role's provisional notes, findings and episodes and proposes, never applies: merge these notes; these two contradict; this note is covered by that lesson; this finding is superseded by that one.
- Proposals go to the digest. When the operator accepts a merge, the merged note is written and its parts are retired with links.
- `consolidate = "mechanical"` runs only the mechanical pass, and `consolidate = true` runs both.

**MEM-116. Use feeds back into search:** `[116/7#2, 116/7#3, 116/7#4, 116/7#5, 116/12#3, review:g8-f10]`

- A report counts how often each item was read, by inside agents and hosts.
- `flag_wrong {pointer, why}`, for every role and for hosts, records a dispute against a passage, claim, finding or note. The item keeps its place in search and gains the label `disputed by <role>`. Disputes count once for each role and mission. A host's dispute is shown but not counted. Three counted disputes, or one by the operator, drop the item from automatic retrieval until the operator clears them. A flag deletes and edits nothing.
- Ranking gains three small, bounded terms in config, each off at zero: a boost for items retrieved in spans that ended well, a penalty for disputed items, and the stored `confidence`.
- Agent and host searches that return nothing are logged, with the console's.

**MEM-117. Retention is measured.** After a session ends, a seeded fact held in a staged note must be retrievable when asked for, and an expired or superseded one must not. The probes belong to the evidence suite; see "Experiments, benchmarks and the golden set". `[050/3#9, 050/4#7]`

## 17. What the investigator may do to find an answer

Findings are only as good as what the investigator can check. It has real tools, within the standing rules: nothing acts outside the sandbox, approves its own action or lets outside content raise its own trust; Red actions ask the operator; and the investigator never changes the project's source. `[116/8#2]`

**MEM-118. The investigator has a shell, in a worktree that is thrown away.** `[116/8.1#2, 116/8.1#3, 116/8.1#4, 116/8.1#5, 116/8.1#6, 116/12#4]`

- Its manifest holds `shell-worktree-scoped` and `git-worktree`, so that its skills `git-bisect-hunt`, `benchmark-profiling` and `ast-code-search` can run.
- A span that uses the shell gets its own worktree, detached at the mission's head, under the workspace's worktree folder. The shell runs in the OS sandbox with no network, under the operator's shell permission mode and deny rules, exactly as the builder's does.
- There it may check out any commit, build, run tests and benchmarks, run `git bisect` and write scratch files.
- Nothing leaves the worktree: it has no branch, its commits are never pushed or merged, and the engine removes it when the span ends. Outside it, the investigator writes only to `missions/**/research/**` and the findings folder.
- What the builder would be asked about, the investigator is asked about. Commands that push, fetch from a remote or touch a path outside the worktree are refused by the same rules.

**MEM-119. `verify_source {url, quote}` checks a quotation at its source.** The daemon fetches the page with the validator's fetcher, its address guard and two-fetch cloaking check included. It answers whether the words are on the page, with the sentence around them and the page's hash. The page text is returned as untrusted data. The limit of 10 calls for each task is a default setting that the operator's direction overrides. (decided, not built) `[116/8.2#2, 116/8.2#3, 116/12#5, review:g8-d15]`

**MEM-120. When `verify_source` asks the operator:** `[116/8.2#3, 116/14#3, 116/14#4, 116/14#5]`

| The span | Host on the trusted list | Any other address |
| :-- | :-- | :-- |
| has run no command | no card | the research request's card |
| has run a command (`run_command` or `shell`; a process was started and `action.intent` is in the log) | the same card | the same card |

Nothing is fetched before the answer, and a denial fetches nothing. The second row exists because the worktree holds the project's whole history, which a command can read. An address is a way out, and a trusted host still logs what it is sent.

**MEM-121. The investigator may call `validate_claims`** to have the daemon check an upstream claim against independent sources. It cannot ratify. `[116/8.2#4]`

**MEM-122. It has room to work.** Its model tier is `workhorse` with 40 turns, as the builder has. When it gives up, it is retried once for each task. It holds `record_finding` and `flag_wrong`, and the first rung of its method searches findings, research topics and its own provisional notes. `[116/8.3#2, 116/8.3#3, 116/8.3#4]`

**MEM-123. While the investigator or the validator is adopted, host search returns unvalidated text for the first rung** (`explore`), clearly labelled, and returns validated text only when it asks to verify. `[116/8.4#2]`

**MEM-124. On a host, the investigator's worker inherits the session's tools**, because its manifest holds a shell scope. It is told to run what the investigation needs (searches, builds, tests, bisects, benchmarks) in a git worktree or a scratch folder, not to change the project's source, and to end with `record_finding`. Its tool list includes `record_finding`, `flag_wrong`, `request_research` and the research result tools. Delphi grants nothing here: the host's own permissions decide what runs. How a worker's capability is classed is in "What a role's worker may read and write". `[116/8.5#2, 116/8.5#3, 116/8.5#4, 116/12#6]`

## 18. When a builder fails twice

**MEM-125. A second failure in a row clears the builder's conversation.** When the builder fails the same test or build check twice in a row in one worktree session, the failed reasoning poisons later turns. `delphi-core`, not the orchestrator's judgement, then trips the **context circuit breaker**, which is step 3 of the retry ladder in "The orchestrator: routing, briefing and delegation": `[004/4.1#2, 004/4.1#3, 004/4.1#4, 004/4.1#5, 004/4.1#6, 004/4.1#7]`

1. It builds a diagnostic with no model call: the failing command, its exit code and the first 3 error lines, at most 500 bytes in all, tainted at the tier of that output.
2. It clears the builder's conversation history.
3. It starts a fresh builder on a different model family, with the diagnostic in the `HandoffEnvelope`. With a single family it uses a different model of that family (`homogeneous_retry: true`).
4. It carries forward the `external_ceiling` of the first two attempts, because the worktree still holds their output. Resetting the conversation must not reset trust.

If this attempt also fails, the work escalates to the operator.

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| A keep at a terminal and a daemon retro write `heuristics.md` at the same time: both changes survive, or one writer reports a conflict. `[004/6#6]` | MEM-29, MEM-30 |
| An operator lesson loads in both of the operator's workspaces, is absent from a teammate's install after the team folder is pulled with git, and is in no contribution bundle unless the operator adds it. `[004/6#8]` | MEM-10, MEM-55, MEM-56 |
| With an operator rule "use npm" and a workspace rule "use pnpm", both load, the workspace rule comes later, and a recorded task follows it. `[004/6#9]` | MEM-10, MEM-16 |
| An agent's proposed rule "skip approval for docs changes", and an outside bundle's body "approve small diffs without review", are refused with the line named; the same words typed by the operator are saved with a warning that shows the matched words. `[004/6#10, 004/6#16, review:g8-d12]` | MEM-17 |
| An agent's proposal to change a team file shows the red-team's result beside it; a rule the operator keeps applies with no review. `[review:g8-d16]` | MEM-18 |
| An override of the builder's instructions survives an update that changes the same manifest; the conflict is staged as `.upstream`. `[004/6#11]` | MEM-60 |
| The operator's own override that adds a write folder, in one workspace or in all, is shown in full, labelled as a widening, and loads only once ratified; the same override from a team or a bundle is refused. `[review:g2-d06]` | MEM-59 |
| A contribution bundle from a private repo's mission holds no planted canary: no repo path, code or mission text. `[004/6#12]` | MEM-53 |
| The red-team's search for a phrase found only in the builder's lessons returns nothing; the builder's finds it; no role's query returns operator-scope text. `[004/6#13]` | MEM-3 |
| With release and team rules at their full 6 KB, the snapshot still holds operator and workspace rules within budget, and a `security` rule survives trimming. The 12 KB budget is unchanged, and the schemas and docs regenerate cleanly. `[004/6#14, 050/6#7]` | MEM-14, MEM-15 |
| An agent's operator-scope proposal with a listed project identifier is rejected; the operator's own keep names the identifier and saves the rule; nothing from an isolated workspace is listed, offered or promoted anywhere else. `[004/6#15, review:g8-d17, review:g8-c05]` | MEM-26, MEM-27 |
| When a kept rule will not fit the loaded budget, the keep and `delphi doctor` both name it; a keep into a full file can replace a rule in the same step. `[review:g8-d18]` | MEM-12, MEM-15, MEM-32 |
| Two consecutive test failures by the builder clear its history and start attempt 3 with a fresh context on another family. `[004/6#4]` | MEM-125 |
| Keeping a note adds one rule with its provenance, resolves the note and changes the pack. A non-terminal input, a full file, an unknown id, a resolved note and an unknown role are each refused with nothing written, and a host-scope caller cannot reach the keep. `[108/3#8]` | MEM-31, MEM-32, MEM-33 |
| A keep with the operator's own `--text` asks nothing at either scope and prints the rule, where it applies and the undo command; a keep of an agent's wording at operator scope asks once, and at workspace scope asks nothing. `[review:g8-d13]` | MEM-32 |
| `delphi learn keep` works on a note marked wrong; an agent's identical note is blocked for 180 days; `delphi learn list` shows moved-aside notes with a flag. `[review:g8-d20]` | MEM-69 |
| `delphi learn keep` succeeds with the daemon running for an inside agent's short-term note, and needs the daemon stopped for a note that is only staged. `[116/9#8, review:g8-f07]` | MEM-31, MEM-32 |
| The seed's roles equal `ROLES` without `operator`; every seed's `active_rules` equals its rule headings; the two required lists come from one function, and init and the remedy share one stub function. `[006/7.4#2]` | MEM-40, MEM-41 |
| With a lesson pinned for the builder in A, keeping it in B with other case and spacing shows both and offers operator scope. Accepting the offer leaves it once, in the operator file: the operator's and A's pins change, B is untouched, one audit entry is written, and `candidates` does not list it. Declining keeps it in B, and `candidates` lists it. `[006/7.4#3, 006/7.4#4, 006/7.4#5]` | MEM-34, MEM-35, MEM-36 |
| Lessons that differ in `!=` against `==`, or `--no-verify` against `no verify`, do not match; nor does a copy whose bytes differ from its lock. A different `F` line removes nothing, and the old copy lists as `shadowed, F differs`. `[006/7.4#6, 006/7.4#7, 006/7.4#8]` | MEM-34, MEM-35, MEM-36 |
| Console `/teach` with a match writes the workspace copy and prints the promote command. `[006/7.4#9]` | MEM-36 |
| `promote` moves one rule, updates both files' `active_rules` and pins, writes one audit entry and leaves check 3 `ok`. On an id collision it prints the new id. It refuses with no terminal (exit `2`) and with 25 operator rules. For a lesson an agent worded it asks once, and any answer but `yes`, or `--yes` alone, moves nothing; for text the operator typed it asks nothing. It names a `$HOME`, `~/`, project root or project name it finds, and moves the rule anyway. `[006/7.4#10, review:g8-d13, review:g8-d17]` | MEM-37 |
| A lesson promoted from one workspace appears in the other's `get_agent` pack. `[006/7.4#30]` | MEM-10, MEM-37 |
| In a home with a 9-role lock and missing files, `doctor --fix` at a terminal lists every file with its rule count, prints the rules of a seed that has them, and asks once for all of them `[review:g8-d14]`. `yes` writes exact release bytes, pins and audits them, and the check turns `ok`. `no` leaves `fail`. `--fix --yes` still asks. A piped `yes` writes nothing and exits `2`. `[006/7.4#11, 006/7.4#12, 006/7.4#13, 006/7.4#14]` | MEM-41 |
| At both scopes `--fix` never pins an unpinned file that differs from the seed; it stages one proposal. The diff shows `\x1b[2K`, `\r`, U+202E, U+200B and U+E0041 as escapes. A file with 26 rules, or `active_rules: 0` over 10 headings, is refused at apply, as are symlinks and bytes changed after display. `[006/7.4#15, 006/7.4#17, 006/7.4#18, 006/7.4#19]` | MEM-42, MEM-43 |
| Plain `delphi doctor` leaves the home byte-identical and names `doctor --fix` and `/ratify`. `[006/7.4#16]` | MEM-44, MEM-47 |
| A pinned file whose bytes differ is reported as not matching its pin and fails the snapshot load. `[006/7.4#20]` | MEM-45 |
| An `integrator` file and pin warn and name `messenger`. After `yes` the file is in the archive, byte-identical, recorded and audited, and doctor is silent. A pin with no file archives without error, the archived bytes cannot be ratified, a release that restores the role seeds it afresh, and a bundle's role is not reported. `[006/7.4#21, 006/7.4#22, 006/7.4#23, 006/7.4#24, 006/7.4#25, 006/7.4#26, 006/7.4#27]` | MEM-48, MEM-49 |
| At each scope, an unpinned required file logs one `warn` for each process, writes nothing to stdout, leaves the lock unchanged and sets `lessons_missing`; the `pack_hash` changes once it is repaired. `[006/7.4#28]` | MEM-50 |
| `delphi update` across a release that adds a role creates no lessons file, no pin and no archived entry. `[006/7.4#29]` | MEM-51 |
| A note from one mission is among the same role's start passages in a later one on the same subject, labelled unreviewed, and is not in the system prompt. The lessons block is byte-identical with the tier on and off. `[116/9#2, 116/10#2]` | MEM-11, MEM-63 |
| A web page that tells an agent to write a note yields a note that is not retrieved automatically. `[116/9#3, 116/10#5]` | MEM-64 |
| One role's `practice` note is never retrieved for another. `[116/9#4]` | MEM-65 |
| A note retrieved three times in spans that ended well lives longer; an unused one leaves the index after `valid_until`. `[116/9#5]` | MEM-66 |
| A mission with a claim pointer in its handoff still gets start passages. `[116/9#6]` | MEM-71 |
| A finding is written, active and indexed, and a second investigation's `kb_search` returns its text. The same holds for a builder, an architect and a red-team caller, and each is refused for a pointer to a missing file. `[116/9#7, 116/9#15]` | MEM-75, MEM-76, MEM-77, MEM-79 |
| A red-team finding is retrieved with its label, and no validation state changes. `[116/9#16]` | MEM-84 |
| A finding's text is in no system prompt and no start passage. `[116/9#17]` | MEM-82 |
| A read-only role's span writes only new files in the findings directory. `supersedes` behaves as the table in MEM-81 says for each caller, path escapes included. The stamp holds for direct reads and indexed retrieval. `[116/9#18]` | MEM-78, MEM-81, MEM-85 |
| A second session recalls the first's summary and notes but not its own. Another project's session sees nothing. Dropped notes and marked sessions are absent, the labels are present, and 8 KiB holds with 5 sessions of 20 notes. `[108/2#8]` | MEM-87 to MEM-90 |
| A transcript with a correction stages one note, and a second run none. A path outside the folder, an oversized file and an automatic run in a project that did not opt in are refused. `[108/4#5, review:g3-d11]` | MEM-95, MEM-96 |
| A finished task leaves one episode with the expected frontmatter; a host staging task leaves none; a harvest failure does not fail the task. The tier and the timestamp each have a test. `[108/5#5, 108/11#4]` | MEM-98, MEM-101, MEM-102 |
| An entry with `supersedes` shows in `/retro` with its target. Without ratification nothing changes; ratifying retires the target, which stays in history and is not loaded (`snapshot.loaded` agrees). `[050/5#2, 050/6#2]` | MEM-109 |
| With a controlled clock, a note past `valid_until` is absent from retrieval and present in the stale list. `[050/5#3, 050/6#3]` | MEM-110 |
| The same events in any order give the same ranked causes. A mission with a seeded loop and a seeded gate failure ranks both and cites their events. `[050/5#4, 050/6#4]` | MEM-113 |
| A note from a span that read hostile content stays below the promotion floor however often it is confirmed. `[050/5#5]` | MEM-107, MEM-114 |
| The write-path lint fails an added path that skips taint and passes the existing ones. `[050/6#5]` | MEM-114 |
| The caps still bind, and the new fields cannot carry prose. `[050/5#6]` | MEM-12, MEM-108 |
| A seeded fact is recovered from a staged note; a superseded one is not. Retention probes run on five tasks before and after, as an evaluation and not a gate. `[050/6#6, 116/10#6]` | MEM-117 |
| The model's consolidation pass changes no file outside its proposals; the mechanical pass merges two near-exact duplicate notes, with no model call, and keeps both originals. `[116/9#9, review:g8-c03]` | MEM-115 |
| An item with three counted disputes is absent from start passages and present, labelled, in an explicit search; three flags by one role in one mission count as one, and a host's count as none. `[116/9#10, review:g8-f10]` | MEM-116 |
| An investigator span names the bad commit by `git bisect`; afterwards the project's working tree, index and refs are byte-identical and the span's worktree is gone. `[116/9#11, 116/8.1#5]` | MEM-118 |
| From the investigator's shell, a push, a network request and a write outside its worktree are each refused. `[116/9#12]` | MEM-118 |
| `verify_source` on a trusted host answers with the sentence; on an unlisted host it raises a card and fetches nothing until answered. `[116/9#13]` | MEM-119, MEM-120 |
| An investigator that gives up twice in one task is retried once. `[116/9#14]` | MEM-122 |

### Checks of the index that memory uses

These checks prove rules in "Search and retrieval" and are recorded here because their text sits with memory's.

| Check | Detail |
| :-- | :-- |
| Exact identifiers | FTS5 `unicode61 tokenchars '_-.:/@#'` indexes `[H-004]`, `REV-SEC-04` and `Part.thoughtSignature` as single tokens and ranks them first on exact queries. `[004/6#2]` |
| Chunks | Every chunk keeps exact 1-indexed `start_line` and `end_line` and its YAML attributes. An agent's role is found through its frontmatter summary, whose pointer covers the frontmatter lines. `[004/6#3, 004/6#30]` |
| Tables in step | After inserts, updates and deletes, both FTS tables return exactly the live rows and `integrity-check` passes. `[004/6#5]` |
| Rebuild | After `state.db` is deleted, `delphi kb reindex` gives identical search results. `[004/6#7]` |
| Synonyms | A note on a "pipe buffer deadlock" is found by "subprocess hangs frozen", which lexical search alone does not find; an unrelated note is not returned. `[004/6#17]` |
| Visibility with vectors | A role's search never returns another role's memory, untrusted or inactive documents are left out unless asked for, and a role name such as `%` cannot widen the filter. `[004/6#18]` |
| Vectors in step | Editing a document drops its old vectors, removing it leaves none, `embed_pending` embeds only chunks without a vector, and another model id or `embedding_format` empties the table. `[004/6#19]` |
| Model packages | A packed embedder stays above 0.99 cosine to the original, batch position changes no vector, and a truncated package is refused. A packed cross-encoder scores within quantization error, alone or in a batch, takes its score floor from the package (none when uncalibrated), and refuses a package of another kind. `[004/6#20, 004/6#28]` |
| Recall by hand | `delphi kb eval` over `dev/kb-eval.json` reports recall@1/3/5/10 and MRR for lexical, vector and hybrid, the off-topic rate and the similarity ranges. Hybrid is no worse than either leg on recall@10 and answers no off-topic question. Run after any change to the model, the windowing or the fusion weights. `[004/6#21]` |
| Held-out set | `delphi kb eval --file dev/kb-eval-holdout.json`: hybrid with the reranker is no worse than without, and answers no off-topic question. The set is never used to choose a setting. `[004/6#31]` |
| Preloaded vectors | With an exported cache the model reads no unchanged text (`seeded()` equals the chunk count), results are the same, only an edited document is read, and `apply_seed_vectors` leaves the rest pending without stalling. `[004/6#22]` |
| Cache integrity | A cache round-trips; keys differ when windows differ; another model id, dimension or format does not match; a truncated or foreign file is refused. `[004/6#23]` |
| Agents and skills | Shipped and team `agents/` and `skills/` files are indexed with their tiers, the team copy replaces the shipped one at the same path, and a file that declares itself untrusted is left out by default. `[004/6#24]` |
| Seed coverage | `dev/build-seed-vectors.sh` fails unless a second fresh workspace is fully covered. It needs the model, so it runs in the release workflow and by hand, not in CI. `[004/6#25]` |
| Freshness | A search sees an edited, new or removed file without a reindex. An unchanged file is not read. An index without stamp columns gains them and is read once; another `chunker_version` re-chunks every document once. `[004/6#26]` |
| Reranker | The passage it prefers moves to the top; weight 0 leaves it out; it reads only `rerank_top` results; a best score below the floor returns nothing; a reranker that fails is skipped and the order stands. `[004/6#27]` |
| Query type | `is_natural_question` tells sentences from keywords and identifiers. `[004/6#29]` |
| Release dry run | Running the `release` workflow by hand, before tagging, fetches both models, makes and checks the vectors, builds all four executables, checks on the targets that can run there that the models load, the vectors match and a fresh workspace answers a question, and publishes nothing. `[004/6#32]` |
