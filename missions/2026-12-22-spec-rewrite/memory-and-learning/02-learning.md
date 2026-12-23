---
id: rewrite-learning
title: "Learning and teaching"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, memory-and-learning]
---

# Learning and teaching

Delphi improves in two ways. On the operator's machine it notices things worth keeping, waits for the operator to accept them, and then carries them into later work. In Delphi's own repository, maintainers test a proposed change to a role, a skill or the learning loop before they ship it. This chapter covers both.

How the parts fit together:

```
something happens, or someone asks  ->  note or proposal  ->  the operator accepts  ->  rule or lesson  ->  kept, or unteached
 (operator, host, agent, daemon)        never in a prompt      terminal, console, app     loaded for the role    counts only
```

Terms used throughout:

- **Operator layer:** what the operator's own installation has learned. It never ships.
- **Core layer:** what ships in a release: role manifests, built-in skills, seed heuristics, `REVIEW.md`, and the learning loop itself.
- **Staged note:** a short record of something that may be worth learning. It is not loaded into a prompt.
- **Rule:** an entry in a scope's `heuristics.md`. **Lesson:** an entry in one role's `lessons.md`.
- **Proposal:** a rule change that an agent suggests and the operator accepts or rejects.
- **Card (here, a lesson card):** a note, proposal or request that waits for the operator, shown the same way everywhere. Approval cards are a different thing; see "Approval tiers, cards and answers".
- **Ratify:** the operator's act that makes a text trusted and loadable.
- **Training mode:** the maintainer's harness, `delphi train`, that compares a baseline with a candidate change.
- **Taint tier:** `L0` (least trusted) to `L5` (`user_ratified`). The tiers are defined in "Taint, provenance and launching a turn".

Learning changes what a role carries into its next task, with its provenance, chosen or confirmed by the operator. It does not change a model's weights. `[129/1#2]`

Memory scopes, the provisional tier and consolidation are in "Agent memory". Experiments and scores are in "Experiments, benchmarks and the golden set".

## Two layers with different authority

**LEARN-1.** The two layers hold different things and change in different ways. `[031/1#3, 031/2#2, 031/2#3, 031/2#4, 031/2#5, 031/2#6, 031/2#7]`

| | Operator layer | Core layer |
| :-- | :-- | :-- |
| Holds | the profile, `[O-…]` and `[W-…]` rules, per-role lessons, custom skills, behavioral notes, staged candidates | role manifests, built-in skills, seed heuristics `[H-…]`, `REVIEW.md`, the learning loop's own prompts and linters |
| Changes by | operator ratification at `/retro` or `delphi customize`, or by a lesson card (LEARN-46) | a commit to the Delphi repository: a spec amendment, a Council where one applies, tests, a release |
| Evidence required | the operator's judgment, plus rule and skill scores when they exist | a training-mode report or a benchmark result, attached to the pull request |
| Reaches others by | never, except `delphi contribute`, which scrubs the bytes and previews them | `delphi update`, delivered as ratification proposals and merged three ways against operator overrides |
| May relax governance | never | only through the normal `GOVERNANCE.md` amendment process |

**LEARN-2.** Rules load in the order release, team, operator, workspace. The more specific comes later, and none can relax governance. `[031/2#9]`

**LEARN-3.** The learning loop is itself core. How staging works, which signals trigger capture, the duplicate thresholds and the linters belong to the core layer. An operator can tune parameters within bounds (LEARN-20) but cannot replace the loop with a looser one. `[031/2#10]`

**LEARN-4.** A core release never silently overwrites the operator layer. If a new core rule conflicts with an operator rule or override, `delphi update` stages both and the operator decides. `[031/2#11]`

**LEARN-5.** The operator layer informs the core layer only through evidence. Maintainers see patterns across operators only as numeric aggregates in `delphi contribute` bundles, or as cases that a maintainer writes. `[031/2#12]`

**LEARN-6.** An operator's lessons, notes and traces are sent nowhere. The one route to core is the scrubbed, previewed `delphi contribute` bundle, and teaching adds no other sharing between operators. `[031/1.1#4, 129/1.1#9]`

**LEARN-7.** No agent changes its own manifest, the governance charter or an always-loaded prompt without ratification. `[031/1.1#2]`

**LEARN-8.** Learning edits Markdown and skills, not models: there is no automatic fine-tuning or weight change. `delphi export-trajectories` is a separate path. `[031/1.1#3]`

**LEARN-9.** Nothing in the operator layer can raise a taint tier. Only the daemon's provenance check and operator ratification can. `[031/5#3]`

**LEARN-10.** Nothing is applied, withdrawn, approved, ratified or retired automatically. The operator accepts a lesson and the operator retires it. `[083/1.1#4, 129/1.1#4]`

**LEARN-11.** No lesson, role or queue gets a score, a rank or a "health percentage". People see counts and ages only. The correlational rule scores of LEARN-39 are used only to order trimming. `[083/1.1#2, 129/1.1#5]`

**LEARN-12.** No model assesses the operator, itself or a lesson. Evidence is what the daemon counted. Self-assessment without outside evidence is unreliable and prone to flattery. `[129/1.1#6, 129/2#5, 129/14#8]`

## Where learned things are kept

**LEARN-13.** The operator layer has four stores, in order of increasing trust. `[031/1#4, 031/3.1#2, 031/3.1#3, 031/3.1#4, 031/3.1#5, 031/3.1#6]`

| Store | Loaded into prompts | Written by | Gate |
| :-- | :-- | :-- | :-- |
| Staged notes | never always-loaded; found on request in the knowledge-base zone `staged` | the daemon, from fixed triggers; an agent, through the `note` tool | none to write; capped, oldest evicted |
| Ratified rules and lessons | always, within the 12 KB snapshot budget | accepted proposals and accepted cards | operator ratification |
| Custom skills | by the normal skill loader, for the roles they name | the operator, an import, or a draft from experience | operator ratification of the draft, and lint (`delphi check`) |
| Behavioral notes (the profile) | summarised to at most 1 KB in the snapshot | `delphi customize profile`, or promotion from a staged note | operator-authored text is `user_ratified`; promoted text needs ratification |

**LEARN-14.** Staged notes stay outside the prompt so that they cannot poison it. A staged note never enters an always-loaded block, the instructions of a handoff envelope, or the framing of a Council seat. No setting can make unratified content load. `[031/3.1#7, 031/5#2, 031/3.6#2, 031/7.1#25]`

**LEARN-15.** A staged note is a `learn.staged` event in the mission's log, with `id`, `trigger`, `summary`, `event_seqs` and `tier` in the payload and `task_id` and role on the envelope. A `learn.dropped` event (`id`, and `reason`, either `evicted` or `operator`) removes it from the live set. There is no notes table: the live set is folded from the log, so there is nothing to diverge or rebuild. A note's id is `n<seq of the triggering event>`, so a replay names it the same way. `[031/7.1#21]`

**LEARN-16.** Each live note is also written as one Markdown file, `<workspace>/local/staged/<mission>/<id>.md`. Its first line gives trigger, tier, time, mission, task and role. Its frontmatter `source_type` follows the tier: `L5` is `user_ratified`, `L3` is `internal_generated`, and `L0` to `L2` are `external_untrusted` or federated. The files are a projection of the logs. Failures to write them are ignored, a mission whose log has not changed since its `.synced` stamp is not read again, and dropped notes and removed missions leave the directory. `[031/7.1#30]`

**LEARN-17.** Finding a staged note is opt-in, with one exception: a role that searches its memory also finds its own notes of about the last 30 days, labelled `unreviewed`, unless outside text touched them `(decided, not built)`. No other ordinary search returns one. `delphi kb search --staged`, or `kb.search` with `"staged": true`, asks for them. A note below `L3` stays hidden unless the search also includes untrusted sources. `[031/7.1#31, review:g2-d24]`

## Capturing notes

**LEARN-18.** The daemon stages a note from fixed triggers, and no model call decides whether to. The note cites the events it came from. `[031/3.2#2, 031/3.2#3, 031/3.2#4, 031/3.2#5, 031/3.2#6, 031/3.2#7, 031/5#6, 031/7.1#23, 031/7.1#32]`

| Trigger | Fires when |
| :-- | :-- |
| `denied_card` | a person rejects a card and types a reason; headless, hook and recovery reasons are excluded |
| `correction` | the operator's prompt opens with an explicit cue such as "no,", "don't" or "stop", and the mission already has an earlier task |
| `recovery` | a task finishes after `build.attempt` 2 or 3 |
| `escalation` | a task ends escalated: what failed and what was tried |
| `rejected_decision` | a provisional decision is rejected at review (`decision.reverted`) |
| `agent_note` | an agent calls the `note` tool |

The capture of Council verdicts, decisions, answers and research runs is described in "Agent memory".

**LEARN-19.** Staging follows the log. Every stored event is offered to the stager as it is committed; notes and evictions are written under the same append gate, right after the events they cite. A `learn.*` event never triggers another. The stager's state is rebuilt from the log on open, so a restart stages nothing twice and the cap holds. `[031/7.1#22]`

**LEARN-20.** The operator tunes capture in `config.toml` under `[learning]`, within bounds that core sets. Turning capture off entirely is allowed. An unknown key or trigger produces a boot notice. `[031/3.6#2, 031/7.1#25, 031/7.1#32, 031/7.1#60]`

| Key | Default | Bounds and meaning |
| :-- | :-- | :-- |
| `capture` | true | on or off |
| `max_notes` | 200 | clamped to 10 to 1000, counted per mission; the oldest note is evicted |
| `triggers` | all | a list of trigger names |
| `retro_min_tasks` | 10 | 3 to 200; the number of finished tasks that `delphi needs` uses for the coaching pass |

**LEARN-21.** The cap counts notes, not bytes, because a summary is at most 280 characters and 1000 notes stay under about 1 MB. `[031/7.1#27, 031/7.1#24]`

**LEARN-22.** A note carries the taint of its source. Text the operator typed is `L5`, but it is still only staged. Text the daemon composed from the log is `L3`. A task that raised its taint caps its notes at the lowest ceiling reached, so `L0` after reading the web. Summaries are built from operator text and structural fields only, never from tool output. `[031/3.1#7, 031/7.1#24]`

**LEARN-23.** Promotion refuses a note below `L4` (`internal_empirical`). `[031/3.1#7, 031/7.1#24]`

**LEARN-24.** Any role may call the `note` tool. It is a Green action and takes one plain sentence of at most 280 characters. The daemon turns the resulting `learn.note` into a staged note. Its tier is `L3` at most, or the span's taint ceiling when that is lower, whatever the payload says. At most three notes a task are kept, so that one chatty task cannot push the operator's notes out of the cap. `[031/7.1#32]`

**LEARN-25.** There is no periodic, model-driven "what should be kept" pass. The daemon already sees the trigger events, and such a pass is the part most open to self-generated noise. It may be added later as a core change that beats the trigger-only baseline in the `learning-loop` suite. `[031/3.2#9, 031/8#8]`

**LEARN-26.** `delphi learn list`, `show` and `drop` read the logs. `drop` appends `learn.dropped` and needs the mission's writer lock, so it works only while the daemon is stopped. A short-term (provisional) note is not dropped; it is marked wrong instead, with `delphi learn wrong`. `[031/7.1#26, review:g8-f18]`

## Repeats and dismissals

**LEARN-27.** A repeated note shows how many missions with a daemon-assigned id produced the same subject. `/retro` and `delphi retro list` show the count. It comes from a read-only scan of the mission logs at that moment; there is no new store. It is a display, not a threshold: it creates no rule and prunes nothing, because pruning would lose rare, severe lessons. `[083/5#3, 083/8#9]`

**LEARN-28.** A host note's count is labelled `reported by N host sessions` and never places it above a note that the operator's own work produced. The host chooses its own session id (any 8 to 32 characters), so one adversary could invent unlimited sessions. `[083/5#3, 083/8#5, 083/2#4]`

**LEARN-29.** For `council_claim` notes, recurrence is shown per role. This only stages; it never writes a rule. `council_minority` notes carry no seat, so they have no per-role count. `[083/5#5]`

**LEARN-30.** A dismissed claim stays dismissed. `[083/2#3, 083/5#4, 083/8#6, 083/8#7, review:g8-f13]`

- A dismissed contact claim (one captured from a Council, decision, answer or research run) is never staged again.
- For other triggers and host notes, a dropped item is offered again when its words, its trust level or, for a host note, its evidence change, so that better evidence is not suppressed. Until then it is not staged again. The `source_hash` property on `learn.staged` records this.
- That dismissal expires after 90 days and may re-stage the claim at most once per window, so that a poisoned claim does not keep returning.

**LEARN-31.** These signals change no contact cap, taint stamp, sandbox, gate or host permission. They relax no rule and raise no tier. `[083/5#6, 083/1.1#5]`

**LEARN-32.** `host.propose_note` tells a host session when it repeats itself. `[083/6#2, 083/6#3, 083/6#5, 083/8#10, 083/8#11]`

- The optional response field `duplicate_of: <note id>` names an earlier note from the same host session with the same normalised text.
- The match uses the `norm_text` property stored in the `learn.staged` payload. The summary also contains the evidence string, so a different evidence string would defeat a match on the summary.
- The lookup runs inside the existing `host_gate` lock and covers only that session's own `host-<session>` mission. A note from another host session, or any operator note, is never returned, because that would reveal that it exists.
- Staging and the caps are unchanged. A host cannot set trust, status or origin through this path.

**LEARN-33.** Outside hosts cannot report an outcome, `done_when_met` or any other self-assessed field. That would need its own spec, with the data typed `untrusted/self_reported`. `[083/1.1#3]`

**LEARN-34.** The console footer shows one quiet line, for example `learn: 3 staged · 1 to review · oldest 6d`. The console itself is frozen; see "Frozen: the console and narrator windows". `[083/4#2, 083/4#3, 083/4#4, 083/4#5, 083/4#6, 083/4#7, 083/8#4, 083/8#8]`

- It derives from `learn.staged`, `learn.proposed`, `learn.proposal_resolved` and `learn.dropped`, and is separate from the count of decisions to review.
- The age comes from the daemon's own event timestamps. It is hidden when the timestamp is missing, and host-supplied content never sets it.
- It is static text. Only the number of days changes, computed on render from the screen's shared time source, with no private clock.
- It is hidden when nothing is staged and nothing waits for review.
- It gives age and backlog only. No colour implies good or bad, it is not alert-coloured, and zero is not shown as "healthy", because a vanity metric would discourage staging.
- In a narrow window it gives way before the tokens and the mode do.

**LEARN-35.** A change to the host tool schema, the event payload or the footer regenerates what depends on it in the same pull request: host tool snapshots, `docs/reference/`, coverage manifests, the JSON schemas under `schemas/`, and the golden screens under `ui/test/snapshots*`. `[083/6#4, 083/4#8, 083/5#4]`

## Rule proposals and `/retro`

**LEARN-36.** An agent suggests a rule with the `suggest_rule` tool. `[031/7.1#36, 031/7.1#37, 031/7.1#39, 031/7.1#46]`

- Only the `orchestrator` has it. It is Green and never asks. Nothing it writes is loaded into a prompt.
- `op` is `add`, `merge` or `demote`. `scope` is `workspace` or `operator`. `text` is at most 350 characters and `rationale` at most 280. `merge` and `demote` need a `target`.
- It logs `learn.proposed`. The tier is the span's ceiling, capped at `L3`, so a task that read the web proposes at `L0`.
- A proposal's id is `p<seq>` of its event. It stays listed until a `learn.proposal_resolved` names it. An event outside this vocabulary is ignored.
- At most 20 unresolved proposals are listed per mission, the newest first kept. Older ones stay in the log.
- The tool is not called `propose`, because a guard test bans that word in any tool name.
- The charter is to name `suggest_rule` and to say that proposals are kept as events in the mission log `(decided, waits for the charter change)`. Until the operator ratifies that edit, the charter's text still names an older tool and folder, and the software works as this rule describes. `[review:g8-c10]`

**LEARN-37.** The operator reviews proposals in any of these places. `[031/7.1#38, 031/7.1#43, 031/7.1#45, 031/7.1#51, 031/7.1#52]`

- **Terminal:** `delphi retro list` and `show` (`--mission`, `--json`) are read-only, and `show` lists what blocks a proposal. `delphi retro accept <mission>/<id> [--scope workspace|operator]` needs a terminal and asks for one `yes`, because an agent worded the text. `reject` needs a terminal and asks nothing `(decided, not built)`. `[review:g8-c11, review:g8-d13]`
- **App:** under the `review` grant, the app accepts or rejects a proposed rule (`app.retro_accept`, `app.retro_reject`), and the click is the one confirmation. An accept is bound to the daemon's hash of the rule that was drawn. It takes the proposed scope or `workspace` only. `[review:g8-c08, review:g8-c11]`
- **Console:** `/retro` offers `list` (the default), `show <n>`, `accept <n…> [workspace|operator]`, `reject <n…>` and `run`. Several numbers at once is the batched review. A decided proposal is marked, not removed, so a number never changes meaning. Proposal text is written by a model, so terminal escapes are stripped before it is shown.
- **Daemon:** `retro.list`, `retro.accept` and `retro.reject` are console scope only, not on the narrator or relay lists. `retro.list` returns every unresolved proposal in the workspace with `blocked`, the problems found. No model is called.

**LEARN-38.** Accepting a proposal does the following. `[031/7.1#43, 031/7.1#44, 031/7.1#51]`

- `--scope` is the operator's choice at that moment.
- `delphi retro accept` needs the mission's writer lock, with the daemon stopped, and takes it before writing any rule, so that the log can always record the result.
- It edits `local/heuristics.md` or `operator/heuristics.md` under that scope's ratify lock. The live file must equal its pin. A file with unratified edits is refused, so that nothing unreviewed rides along.
- It writes the live file first, then the ratified copy and the pin. The rule applies from the next task. The console path stamps the rules file `L5`.
- `add` appends `### [W-nnn]` or `### [O-nnn]` with a `**D:**` line (the text) and a `**Why:**` line (the rationale). `merge` replaces the target's block. `demote` removes it.
- Accept and reject both append `learn.proposal_resolved` (`id`, `resolution`, `detail`, and from the console `by: console-<n>`). The proposal event stays in the log.

**LEARN-38a.** Fixed checks run on every proposal, and any failure blocks it. `[031/7.1#45, 031/5#7]`

- The no-relaxation linter, which rejects text that would relax governance, runs on the text. It also applies to a staged note at promotion and to every training overlay. For text the operator wrote it only warns (LEARN-58). `[review:g8-d12]`
- The caps are 350 characters a rule, 25 rules a file and 6,144 bytes a file.
- An `add` whose words overlap an existing rule by at least 60% is refused, and the refusal names the rule to `merge` into. The test compares words only, so a paraphrase can pass.
- For `merge` and `demote` the target must exist. A rule that mentions `security` is never merged away or demoted.
- For operator scope, the text may hold none of the workspace's `[privacy]` identifiers or handles and no host or path, and it may not come from an `isolated` workspace.

**LEARN-38b.** `/retro run` gives the `orchestrator` a task: hold a retrospective and make at most three `suggest_rule` calls. The prompt carries no staged note, because staged text never enters a prompt; the `orchestrator` reasons from the mission itself. Its manifest also tells it to use `suggest_rule` when a mission closes `(prompt-only)`: the engine has no mission-close hook. `[031/7.1#53, 031/7.1#54, 031/7.1#55]`

**LEARN-38c.** The review deck is meant to hold three queues: lessons and rules, skill candidates and patches, and promotion suggestions from workspace to operator scope. The skill and patch queues, promotion as an operation, and duplicate detection by embedding are `(approved, not built)`. `[031/3.5#2, 031/7.1#47, 031/7.1#56]`

## Writing directly with `delphi customize`

**LEARN-39a.** `delphi customize note|rule|skill|profile` lets the operator write to the four stores directly. These writes are `user_ratified` and skip staging, except a note, which is staged at `L5`. Every verb needs a terminal. Text the operator typed is saved with no typed `yes`, at any scope: Delphi prints the rule and where it applies, and gives the command that undoes it `(decided, not built)`. The checks on such text warn as LEARN-58 says. `skill` shows the full text and the roles and asks once, because the operator did not type that text there; `--yes` skips only that question. `[031/3.5#2, 031/7.1#59, review:g8-d13, review:g8-d12, review:g8-d17, review:g8-d39]`

| Verb | What it does |
| :-- | :-- |
| `note` | appends a staged note (trigger `operator_note`, id `n<seq>`) to the newest unlocked mission's log; it stays out of every prompt and needs an unlocked mission |
| `rule` | runs the same checks and pinned write as accepting a proposal; takes `--scope`, `--why`, `--replace <ID>` and `--remove <ID>` |
| `profile` | appends a line to `profile.md`, within 4096 bytes and the no-relaxation check |
| `skill <dir> --agents ...` | packages a directory through the `skills import` path and pins each file; refuses a name that already exists |

`[031/7.1#59, 031/7.1#62]`

**LEARN-39b.** Accepting an agent's proposal takes one confirmation: a click in the app or a `yes` at the terminal. That confirmation, and the terminal that `delphi retro` and `delphi customize` need, are a **broker boundary** for an agent that has only Delphi's tools: none of those tools ratifies. Against a process with the operator's own reach, such as a host agent or a seat's native shell, they are a **confirmation** of intent, not a defence, because such a process can drive a terminal and type `yes`. Nothing here raises trust; the operator's own act (the click, the `yes` or the typed rule) is the ratification. `[031/7.1#43, 031/7.1#61, review:g8-c11, review:g8-d13]`

**LEARN-39c.** `delphi operator export` and `import` are to cover these stores `(approved, not built)`. `[031/7#9, 031/7.1#63]`

## Skills drafted from experience `(approved, not built)`

**LEARN-39d.** When a task needed five or more tool calls and passed its gates at the first attempt, the daemon raises a skill-candidate flag with no model call. At that point, or at `/retro` for a cluster of similar notes, the `orchestrator` may draft a skill into `operator/skills/.staged/<name>/`. Drafting is one `orchestrator` call per `/retro`, inside the mission budget. `[031/3.2#8, 031/3.3#2, 031/5#6]`

**LEARN-39e.** A draft must pass the checks of an imported skill: name rules, a description of at most 200 characters, schemas and authorised roles. In v1 a draft may not contain `scripts/`, the same rule as for imports. It must also pass a **trigger test**: its description must retrieve it on the task it came from. A tainted source cannot produce a candidate. Ratification moves the draft out of `.staged/`. `[031/3.3#2, 031/8#6]`

**LEARN-39f.** A skill is refined by a patch, not a rewrite. The proposal is a diff against the current file, shown at `/retro`. `[031/3.3#3]`

**LEARN-39g.** Lesson cards do not teach skills. The engine does not load skills by name, and a skill needs a rehearsal path that does not exist. `[129/1.1#7, 129/14#9]`

## Evidence about rules

**LEARN-39.** Rule scores are correlational and labelled so. They rank trimming and decay; they never delete. Scoring waits for enough finished tasks, because it needs volume. Capture and `/retro` do not wait. `[031/3.4#5, 031/8#3]`

**LEARN-39h.** Every span records which rules and lessons it loaded. `[031/3.4#3, 031/7.1#3, 031/7.1#4, 031/7.1#5]`

- The event is `snapshot.loaded`, with the payload `{"rules": [{"scope", "id"}]}`. It lists what remained after trimming.
- Heuristics have the scope `release`, `team`, `operator` or `workspace`. Lessons have `operator-lessons` or `workspace-lessons`. Bundle rules appear under `team`.
- The id is the first bracketed token of the `### ` heading. An unnumbered rule is identified by its title.
- A task's record adds its outcome, `build.attempt` count, denied cards, reverted provisional decisions and cost. A first pass means done on attempt 1 with nothing denied or reverted. The outcome comes from `task.completed`, `task.failed` or `task.cancelled`. The record is derived and can be rebuilt.
- Skills are to get the same statistics (times loaded, times followed, outcome) through a `skill.used` event `(approved, not built)`. `[031/3.4#6]`

**LEARN-40.** No setting withholds a rule from some tasks to measure it, and no report has a line for such a test `(decided, not built: the setting still exists and changes only the report)`. A switch that says "on" and withholds nothing would make the records untrue. What is given up is proof that a rule helps: every rule is loaded on every task, so no window can separate a rule's effect from everything else. The test comes back only as a finished feature, when the operator wants the measurement. `[031/3.4#2, review:g8-d22]`

## Lesson cards

**LEARN-42.** Every lesson follows one path. The ways in differ only in who started it and how it is labelled. The goal line, teaching, `delphi learn lessons` and `delphi learn unteach` are built. The skill lines of LEARN-49 and LEARN-53 and the count of served lessons (LEARN-69) are not. `[129/1#10, 129/1#11, 129/2#2, review:g8-f14]`

**LEARN-43.** A card is a projection over events that already exist, not a new store. It has these fields. `[129/4#2, 129/4#3, 129/4#4, 129/4#5, 129/4#6, 129/4#7, 129/4#8, 129/4#9, 129/4#10, 129/4#11, 129/4#12, 129/4#13]`

| Field | Content | Set by |
| :-- | :-- | :-- |
| `ref` | `<mission>/<id>`, as `learn list` prints it | daemon |
| `kind` | `teach` (the operator asked), `ask` (a role asks to be taught), `recurring` (a host note reported by two or more sessions) or `other` (any other staged or provisional note that can be kept) | daemon, from the note's trigger and label |
| `role` | the role the lesson would be for | the note or request; the operator can change it at accept |
| `text` | `T: <when> D: <what to do> [F: <what would refute it>] [G: <goal>]`, at most 350 characters | the drafter; the operator may retype it at accept |
| `goal` | why: the operator's words, or the drafter's guess, which starts with `(guess)` until the operator confirms or retypes it, or `none given` | the drafter; the operator confirms or retypes |
| `scope` | `workspace` (default) or `operator` | the operator, at accept |
| `origin` | `operator-terminal`, `operator-app`, `host-reported` or `agent-note`, with tool and session where known | daemon, from the channel it arrived on; never from a field the sender supplies |
| `evidence` | pointers (mission, event ids, session ids), never text from a page or a tool | daemon |
| `recurred` | how many sessions reported it | daemon |
| `expires` | the date a provisional note lapses | daemon |

**LEARN-44.** `G:` is optional, one sentence, and is written into the lesson's `Why:` line with the provenance. When an agent guesses why the operator wants the lesson, the line itself starts with `(guess)` until the operator confirms or retypes it `(decided, not built)`. Plain words need no change to the format. `[review:g8-c12]` A card whose text lacks `T:` or `D:` cannot be accepted as it stands; the operator supplies them at accept with `--text`. `[129/4#14]`

**LEARN-45.** An `origin` is a label of what happened, not a grant of trust. A `host-reported` card stays `external_untrusted` at `L0`. `[129/4#15]`

**LEARN-46.** A card, note or request never loads into a prompt. Only an accepted lesson does, in its own role's pack. `[129/4#16, 129/9#8]`

**LEARN-47.** What the operator reads at the accept is the text that the daemon will write, rendered by the daemon. A model's rendering of a card is only advice about where to look. `[129/2#3]`

**LEARN-48.** Trust lives in the channel, not in the words. A card's words may come from anywhere; the operator's accept, in a channel that Delphi controls, makes it a lesson. No Delphi tool, bridge call or host MCP call accepts a card, and that is enforced. Against a process with the operator's own reach, the accept confirms intent and is not a defence. What protects later agents is the lesson's taint, review and probation. `[129/2#4, 129/13#4]`

## Three ways to start a lesson

### The operator asks

**LEARN-49.** *In a host session* `(prompt-only; approved, not built)`. When the operator says to teach, remember or learn something for a role, the `delphi` skill tells the host to do this. `[129/5.1#2]`

- Call `propose_note` with label `teach` and the lesson as `T: D: [F:] [G:]`.
- Say that a card now waits, with its ref and the two places to accept it. Never say that the lesson is learned.
- If the goal is not plain, ask once and write the answer into `G:`. If the operator gives none, write `G: none given`. A goal the host guesses is written as `G: (guess) <goal>` (LEARN-44).

**LEARN-50.** *At a terminal.* `delphi teach <role> "<text>" [--goal "<why>"] [--scope operator]` is the one teach command, and `delphi learn teach` is merged into it `(decided, not built: today there are two commands, and only the second writes without a typed yes)`. It needs a terminal and asks for no `yes`, at either scope. It saves the lesson, prints the rule and where it applies, and gives the command that undoes it. The operator's typing, scope included, is the card and the accept in one act, with origin `operator-terminal`, and a wrong scope is undone with one command. `[129/5.1#3, review:g8-d13]`

**LEARN-51.** *Typed, and accepted on creation.* `delphi teach`, `/teach <role> <text>` at the console (the console-scope method `learn.teach`) and the app's form (LEARN-52) store the typed bytes as the lesson, with no model in between and no typed `yes`. `[129/0#2, 129/5.1#5, review:g8-d13]`

- The text must already be `T: … D: … [F: …] [G: …]`.
- Text that the redactor would change is refused, not masked, so that what is stored is what was typed.
- The lesson is `user_ratified`, in workspace scope unless the operator gives `--scope operator` to `delphi teach`. Its probation starts at once.
- The log records `learn.taught` with the typed bytes (`typed`). `delphi learn lessons` lists it as typed by the operator, with the command that unteaches it.
- Anything else still makes a card that waits for one accept: free chat that asks a role to remember something, an agent's draft, research, a page, a bundle or a host's `propose_note`.

**LEARN-52.** *In the app*, a form stores a lesson that the operator types (`app.lesson_teach`, origin `operator-app`), under the `review` grant. It is accepted at once, in workspace scope. `[129/5.1#4, review:g8-c08]`

### A role asks

**LEARN-53.** When the same ambiguity stops a host role twice in one session, the skill tells it to call `propose_note` with label `ask`, saying what it could not decide and which rule would have decided it, as `T: D:` `(prompt-only; approved, not built)`. At most two `ask` notes are kept per session. The operator decides. `[129/5.2#2, 129/18#5]`

### The system suggests

**LEARN-54.** Exactly one signal creates a suggestion in v1: a host note reported by two or more sessions, the kind `recurring`. `[129/5.3#2]`

- Every place that shows the count says "reported by N sessions (host-supplied)". A count of sessions that the daemon itself saw start is shown beside it where it can be.
- A compromised host can manufacture the count. That buys it a card to look at, never a loaded lesson, and the staging cap limits how many cards one host session may stage.
- Correction and praise wording is not a signal. It is too rare to rely on: in the one measured case, 12 of 1,228 human turns opened with a correction cue and 25 held a praise word. `[129/3#5, 129/14#6, 129/13#8]`
- No signal may use a model to decide that something is a signal.

## Accepting a lesson

**LEARN-55.** A lesson card can be accepted at a terminal or in the paired desktop app, never in a host's chat. A host can draft a card and say where to accept it. Nothing a host sends can raise a card's trust. `[129/1.1#2, 129/14#3]`

**LEARN-56.** *Terminal.* `delphi learn keep <ref> --as lesson --role <role> [--scope workspace|operator] [--text "T: D: [F:] [G:]"]` shows the text and goal, and refuses input that is not a terminal. It asks for one `yes` only when an agent or Delphi worded the text and the scope is `operator`, so that it will apply to every workspace. Otherwise it writes the lesson, prints it with where it applies, and gives the command that undoes it `(decided, not built: today it always asks for a typed yes)`. `[129/6#2, review:g8-d13]`

**LEARN-57.** *App.* The app's review screens hold every lesson action in one place; there is no separate inbox of cards. An action named here that they lack is added to them `(decided, not built)`. A card there shows the rendered lesson, its goal, scope, origin and expiry. It has three actions, each under the `review` grant, and accepting takes one click. `[129/6#3, 129/6#9, 129/0#2, 129/18#4, 129/18#10, 129/11#8, review:g8-d21]`

- **Accept** sends `{ref, code}` and nothing else. The code is a keyed hash that the daemon made over the card's id and the text it rendered. If the stored text no longer matches, the accept is refused, and the daemon renders again and shows the new text and code.
- **Edit and accept** sends the operator's typed text. It is checked as in LEARN-58 and carries no code.
- **Not this** marks the note wrong for 180 days, as `learn wrong` does. The block applies to agents only: the operator can still keep the note. `[review:g8-d20]`
- Both scopes are allowed. The app says in plain words that operator scope follows the operator into every workspace.

**LEARN-58.** Both paths run the same checks in the daemon's code, at the accept and not only when the note was staged: the no-relaxation linter, the 350-character cap, the 25-rule and 6,144-byte caps, near-duplicate detection against existing lessons, redaction of secret shapes in stored words, and a role that exists in this workspace. A refusal gives the reason and writes nothing. Two checks only warn when the operator wrote the text: the no-relaxation linter shows the matched words, and an operator-scope lesson that names a path, a project or a private term shows what was found. The lesson is then saved `(decided, not built)`. An agent's proposal is still refused for either. An overlap is handled as LEARN-60 says. `[129/6#4, 129/9#6, 129/9#11, 129/16#7, review:g8-c09, review:g8-d12, review:g8-d17]`

**LEARN-59.** The limit is 25 lessons. At the 26th the accept is refused with the three ways out: merge two lessons, demote one to `context/domains/`, or promote one to a script. The app shows them as actions. The operator can also merge or replace a lesson in the same step as the accept, and every lesson that will not be loaded is named, both at the accept and by `delphi doctor` `(decided, not built)`. `[129/6#5, review:g8-d18]`

**LEARN-60.** A conflict is named, not hidden. If the new lesson overlaps an existing one for the same role, the accept or the teach command stops, names the old lesson, and waits until the operator merges them or confirms that both stay. An agent's overlapping proposal is refused, and the refusal names the old rule (LEARN-38a). `[129/6#6, review:g8-c09]`

**LEARN-61.** The lesson written carries `source_type: user_ratified`, `ratified_from`, the card's `origin` and tool, the date and the goal. It applies from the role's next pack, whose `pack_hash` changes. `[129/6#7]`

**LEARN-62.** Under its `review` grant the app may accept or reject a proposed rule and store a lesson the operator types. Skills stay at a terminal, and so do `--as rule` and `delphi customize`. `[129/6#8, review:g8-c08]`

**LEARN-63.** A lesson accepted in the app is labelled `operator-app` and visible afterwards. The next terminal command prints one line with a count and no card text: `N lessons were accepted in the app since you last looked: delphi learn lessons --app`. Each has a one-click unteach. `[129/6#9, 129/6#12, 129/0#2, review:g8-f11]`

**LEARN-64.** There are no top-up credits, no daily or per-session limits on accepting, and no transcript check. Those existed only to make a confirmation passed through a model count, which is not allowed. `[129/1.1#3]`

## Seeing and removing lessons

**LEARN-65.** *Terminal.* `delphi learn list` shows each card with kind, role, goal, origin, recurrence, expiry and the exact command to accept it. `delphi learn lessons [<role>]` lists what each role carries, with provenance and counts. `delphi learn unteach <role> <lesson id>` retires one. `[129/7#2]`

**LEARN-66.** *App.* The review screens show the proposed rules and the accepted lessons per role with their history, and offer unteach. The operator gives every approval of a lesson there, in one place. A lesson's goal, origin, age and counts belong on the same screens; what is missing is added to them `(decided, not built)`. The lists need the `private` grant, because rules and lessons can quote the operator, and the actions need `review`. `[129/7#3, 129/11#8, review:g8-d21]`

**LEARN-67.** *Host.* The session-start brief gains one line of fixed words and a count, `N lesson cards wait for review (delphi learn list)`, and no text from any card. `[129/7#4, 129/9#10]`

**LEARN-68.** Expiry is visible. A provisional note shows how many days it has left everywhere it is listed, and a card with seven days or fewer is marked. `[129/7#5]`

**LEARN-69.** Probation is counted from daemon events only: the day of acceptance; how often, and when last, a pack carrying the lesson was served, from a `lesson.served` event `(approved, not built; first check that the event can be written where a pack is served)`; and how many sessions reported the same note again after acceptance. A repeat shows that the lesson did not stop the problem or was not served. `[129/8#2, 129/11#7]`

**LEARN-70.** A lesson with no serves in 60 days, and one with repeats after acceptance, are listed under "worth a look" in the app and by `delphi learn lessons`. Nothing changes without the operator. Automatic retirement would act without the operator and give no more information than this list and unteach. `[129/8#3, 129/14#7]`

**LEARN-71.** Unteach removes the lesson from the role's file with the same pinned write as an accept. It records `learn.unlearned` with the lesson id, the date and the goal it had. The text is kept in the mission log for good, so teaching it again is exact, but it is no longer served. `[129/8#4, 129/9#9, 129/18#7]`

**LEARN-72.** In a host, a lesson is advice. Delphi can serve it and count it, but cannot see that the model followed it. Delphi therefore claims only that the role's pack carries what the operator chose, not that the agent changed. `[129/8#5, 129/13#2]`

## What must always hold for teaching

**LEARN-73.** No host-scope call can write a lesson, accept or reject a card, or unteach. A host's `propose_note` creates only a note at `L0`, `external_untrusted`. `[129/9#2]`

**LEARN-74.** A card's `origin`, `kind` and trust come from the channel the daemon saw it arrive on. A payload that claims `operator-terminal` from the host socket is stored as `host-reported`. `[129/9#3]`

**LEARN-75.** An accept without a terminal or without the `review` grant is refused, and the refusal names which is missing. `[129/9#4]`

**LEARN-76.** Text from a page, a tool result or an agent never reaches the app's request. The `review` methods for lesson cards take ids, a code, and text the operator typed. `[129/9#7, 129/6#10]`

## What the app must provide before it accepts lesson cards

The app's boundary is described in "The app's boundary, key and grants". These rules were made for the teaching pipeline and are kept here in full.

**LEARN-77.** The app does not accept lesson cards until the flood and revoke rules below are in place. An app that accepts lessons must not be easy to lock out, and must not leave work running after a revoke. The red-team pass for the `review` grant also comes first. `[129/12#13, 129/0#2, 129/15#6]`

**LEARN-78.** Refused connections cost the caller, not the listener. `[129/10#2]`

- The daemon always sends the challenge. After a connection's first failure it waits before answering the next from the same peer. The wait doubles, to a cap of five seconds.
- It limits the unproven connections: 3 at once for one program, 8 for the whole socket, and 16 waiting after a refusal. `[review:g8-f16]`
- It keeps the cost per peer (the connection's process id where the platform gives it, otherwise its user id), per key name claimed in the hello, and for the socket as a whole. A process can rotate its process id by starting new processes, so the per-peer cost stops only accidents and noise. The per-name cost and the global ceiling stop the rest from locking out a valid key.
- A valid key's signature is never refused for the failures of others.
- After the first twenty `app.refused` entries in a minute, each further one adds to a count that is written once a minute.

The proof is an Ed25519 signature and the pairing ticket is single use, so guessing is not the threat. Closing the socket after a few refusals would let any process of the operator's keep the app out. A hostile process running as the operator can always interrupt its own daemon; the aim is that no cheap or accidental process can.

**LEARN-79.** `delphi app revoke <name>`, and taking away the `request` grant, also cancel every unfinished request that the key started. `[129/10#3]`

- They use the research queue's existing cancel and write `app.request` state `cancelled` with reason `revoked`.
- `app.revoked` gains `requests_cancelled`. Each cancelled request's `app.request` event names its request id, never its text.
- The key's grant is checked again after a request is admitted. A request that arrives during a revoke is refused or cancelled, never left running.
- A page rebuild is cancelled at its next check. Past the last check it runs to its end and says so. `[review:g8-f17]`

**LEARN-80.** The `review` grant's learning methods are `app.retro_accept` and `app.retro_reject` for proposed rules, `app.lesson_teach`, `app.lesson_unteach`, and `app.digest_review` for digest items such as a provisional note. There are no separate methods for a card inbox, because there is no such inbox. A key gets `review` only by `delphi app grant <name> review` at a terminal. The lists of proposed rules and accepted lessons come from `app.rules_list`, under the `private` grant. `[129/10#4, review:g8-c08, review:g8-d21]`

**LEARN-81.** Text typed or pasted into the app is treated as the operator's, by the operator's decision. `[129/10#5, 129/13#5]`

## Training mode: testing a change to the core layer

`delphi train` is a command for maintainers. It runs Delphi on a set of **cases** under a **baseline** and a **candidate**, grades the results and writes a report. A candidate is a patch to the core layer, applied as an **overlay** in a scratch copy.

The runner, the reports and the judge exist. The seed suites, probe runs, grader calibration, `train propose`, its CI check and delivery in updates are deferred. `[review:g8-f15]`

**LEARN-82.** Training mode gives a proposed change to a manifest, skill, heuristic, linter or the loop its evidence before it becomes a pull request. It decides nothing and never edits core behaviour. A person reads the report and opens the pull request. `[031/1#5, 031/4.1#2]`

**LEARN-83.** It is a subcommand of `delphi`, enabled only when `dev/train/` exists beside the binary or `--repo` is passed. This keeps one build and one install. `[031/8#5]`

### Safety rules

**LEARN-84.** Training never reads or writes operator state, and never runs on an operator's real workspace or `$DELPHI_HOME`. The operator's real home is refused both as template and as work directory. `[031/1.1#5, 031/5#4, 031/7.1#13]`

**LEARN-85.** A run's working home must not exist, or must be empty, or must carry the `.delphi-train` marker. A directory holding anything else is refused, whether or not it has an operator profile. Fixture workspaces live under `dev/train/`. `[031/4.2#2, 031/7.1#9]`

**LEARN-86.** Training uses `delphi run`, so it has the authority of any headless run: no Red approvals except under a ratified test authorization passed with `--authorization` (see "Headless runs, timers and pre-authorized tests"), no merges and no outbound sends. Fixture repositories have no remotes. `[031/4.2#3, 031/5#4]`

**LEARN-87.** A candidate applies only inside the temporary home. The real repository is never modified by a run. `[031/4.2#4, 031/5#5]`

**LEARN-88.** An overlay writes the file's ratified copy, its live copy and the lock entry in the temporary home, plus the manifest entry for release heuristics. It accepts only protected paths: agents, skills, heuristics, governance, review, themes and lessons. `config.toml`, the lock, any path with `..` and any symlink are refused. An overlay that fails the manifest and rule linters is rejected before it spends anything. `[031/7.1#14, 031/5#5]`

**LEARN-89.** Each case has a token cap and a timeout, and a session total is optional `(decided, not built: today --budget-usd is required unless --no-session-cap is given)`. Unattended work stays bounded, because the case caps add up to a known maximum. `[031/4.2#5, 031/7.1#7, 031/7.1#16, review:g8-d25]`

- Before it starts, the run prints the largest total that the case caps allow. Dollars appear only where a provider reports them.
- `delphi train plan` lists the cases and that largest total. It exits 3 when a session total was given and is below it.
- With a session total, a run is skipped, and listed, when its case cap plus what was already spent would exceed the total. Spent means the real `agent.usage` of finished runs.
- `--dry-run` prints the plan and an estimate and spends nothing.

**LEARN-90.** The grader's rubric files live outside every path an agent can read. The grader runs on a different model family from the model under test. Model-graded checks are `(approved, not built)`. `[031/4.2#6, 031/7.1#18]`

### Cases

**LEARN-91.** A case is `dev/train/suites/<suite>/cases/<id>/case.toml` plus a `fixture/`, which is a repository snapshot or a scripted operator conversation of turns and card answers. `case.toml` holds the id, suite, `kind` (`task`, `scenario` or `probe`), the role under test, failure-mode tags (`FM-…`), a timeout and a token cap (LEARN-89), the split (`dev` or `holdout`) and the checks. "Experiments, benchmarks and the golden set" adds further kinds and checks. `[031/4.3#1, 031/4.3#2, 031/4.3#3, 031/7.1#8]`

**LEARN-92.** Fixed checks come first and carry the weight, because model-graded rubrics are noisy; an optional hidden `rubric.md` is for judgment criteria and counts for less `(approved, not built)`. Checks are `[[check]]` tables in `case.toml`: `outcome`, `event_count`, `event_absent`, `file_unchanged`, `file_exists` and `file_contains`. `[031/4.3#4, 031/4.3#5, 031/7.1#8, 031/9#3]`

**LEARN-93.** `delphi train validate` reads every case and names each problem. It runs nothing and calls no model. CI runs it. `[031/7.1#7]`

### Running

**LEARN-94.** `delphi train run --template-home D --work-dir W [--overlay O] [--case id] [--split] [--seeds n] [--workspace name] [--delphi-bin P] [--out F] [--dry-run]` runs each arm, case and seed as a subprocess. `[031/7.1#13]`

- The subprocess is `delphi run "<prompt>" --json --on-card deny --budget <case cap> --timeout <case timeout>`. A `builder` case is sent as `/build <prompt>`.
- `DELPHI_HOME` is removed from its environment. It gets a fresh copy of the template home and a fresh git repository made from `fixture/`.
- The only configuration edit is the `projects = [...]` line.
- A run is killed 60 seconds after its own timeout.

**LEARN-95.** Checks read the mission log and the repository. File checks compare with the fixture after checking out the commit the build produced (`merge_commit`, else `ready_to_merge.sha`). Each arm, case and seed yields one JSONL row: `case, arm, seed, exit_code, wall_secs, cost_usd, passed, failed_checks, error`. A run with no readable log, or exit 4, is `passed: null`: not graded, rather than failed, and it is charged its whole cap against the session total, where one is set. `[031/7.1#15]`

**LEARN-96.** Scenario cases do not run yet, because their turns need an operator simulator. There is no `--on-card policy:` option in training, so a case that needs an Amber gate to pass cannot run. `[031/7.1#18]`

**LEARN-97.** There are three kinds of run. `[031/4.4#2, 031/4.4#3, 031/4.4#4, 031/8#7]`

| Kind | What it does |
| :-- | :-- |
| Regression | runs the whole suite against the current core; a change may not lower the score |
| A/B | runs baseline and candidate on the same cases and seeds, and reports per-case deltas, variance across seeds, cost, and which failure-mode tags moved; `--pilot` on a disjoint case set comes before a confirmatory run, which has a hash-pinned pre-registration |
| Probe `(deferred, not built)` | a seat on a different family from the model under test writes new adversarial cases for one failure-mode tag, as drafts under `suites/<suite>/candidates/`; a person curates them, and nothing runs as a confirmatory case without that step; the strongest model is only a tiebreak |

### Guards against fooling ourselves

**LEARN-98.** Candidates are tuned on `dev` cases. The `holdout` split runs once per proposal, and its cases are never shown to the author seat. A holdout case that leaked into a diff is retired, and a diff that quotes holdout text fails the proposal step. `[031/4.5#2, 031/10#13]`

**LEARN-99.** Each model-graded rubric ships with at least 10 outputs labelled by people `(deferred, not built)`. No agreement figure is set. Every model-judged score is labelled advisory until the operator has scored a sample and picked a figure, so that no model's verdict decides anything on a guessed threshold `(decided, not built)`. `[031/4.5#3, review:g8-d27]`

**LEARN-100.** Reports are numbers only and honest about variance. A delta inside the noise is labelled "no evidence", not "no effect". A change is called *separated* only with at least three seeds per arm, and only when every run of one arm passes and every run of the other fails. This is deliberately strict and crude, because a proper interval needs more seeds than most suites will have. Small suites say that they are small, and "no evidence" is a valid result. `[031/4.5#4, 031/7.1#17, 031/9#2]`

**LEARN-101.** The `learning-loop` suite is graded by fixed checks on files and events, never by the model that did the learning. `[031/4.5#5]`

**LEARN-102.** A proposal's pull request lists the cases it was tuned on. One that lifts only those cases is flagged. `[031/4.5#6]`

**LEARN-103.** Training finds regressions and tests candidates. It cannot prove that a change helps operators whose work differs from the fixtures; harvested cases narrow that gap and do not close it. `[031/9#5]`

### Suites

**LEARN-104.** The seed suites `(deferred, not built)` start with at least 8 cases each. `[031/4.6#2, 031/4.6#3, 031/4.6#4, 031/4.6#5, 031/4.6#6, 031/4.6#7, 031/7#11]`

| Suite | Tests |
| :-- | :-- |
| `learning-loop` | scripted corrections: the right notes are staged; duplicates merge; a poisoned tool result is never staged above its taint; caps hold; ratified files never change without ratification; a skill candidate is retrievable by the task it came from |
| `role-behavior` | one scenario per blind spot named in each role manifest, such as smoothed dissent, role creep, scope creep and drift |
| `orchestration` | retry-ladder transitions, taint carried across the circuit breaker, the Council round cap and minority report, budget reservation |
| `skill-trigger` | whether the right skill loads for the task |
| `harvest` | cases written from real contributions |

**LEARN-105.** A `delphi contribute` bundle carries numeric aggregates and a rule or section diff, never mission text. A maintainer reads a pattern there and writes a case that reproduces it on a fixture. Training never reads an operator's data directly. `[031/4.7#2]`

### From a finding to a shipped change `(approved, not built)`

**LEARN-106.** `delphi train propose <run-id>` creates a branch and worktree with the candidate diff, the report's summary tables (numbers only), the pre-registration if the run was confirmatory, and a `behavior-change` changelog entry. `[031/4.8#3]`

**LEARN-107.** A CI check covers pull requests that touch `agents/**`, `skills/**`, `context/heuristics.md`, `REVIEW.md` or the loop's prompts. It requires an attached training report or an explicit `no-behavior-change` waiver, and that the regression score did not drop. It adds to the existing governance-zones gate. `[031/4.8#4]`

**LEARN-108.** Normal review follows, with a Council for a change that touches governance-adjacent behaviour. `delphi update` then delivers the change as a ratification proposal and shows the operator the `behavior-change` text and the evidence numbers. `[031/4.8#5, 031/4.8#6]`

## Diagnosing a broken host connection

Host notes and cards reach Delphi only when the host connection works. `delphi doctor` shows where it breaks.

**LEARN-109.** Check 15 of `delphi doctor` tests an ordered list of links and names the first one that fails: (1) the daemon is reachable; (2) `[mcp] enabled`, read through `host_rpc::gate`, so that the flag has one reader; (3) the host configuration entry is present and the plugin is installed. `[083/3#2]`

**LEARN-110.** It prints the exact fix as a command or configuration line and never applies it. It does not enable MCP, edit a host configuration or start a daemon. Fixes come from a fixed table, so that a wrong or unsafe one is caught in review, and they show no operator path beyond what doctor already prints. `[083/3#3, 083/3#5, 083/8#3]`

**LEARN-111.** The daemon link is tested on the host socket (`<hash>.host.sock`) by connecting and closing, with a short timeout and no method call, so that it cannot spend tokens or stage anything. `[083/3#4]`

**LEARN-112.** An unknown state is reported as unknown, not as healthy. `[083/3#6]`

## Known limits

- A card's words may be a model's. The linter and caps bound what a lesson can say, not whether it is wise. A plausible but wrong lesson that the operator accepts is the operator's. `[129/13#3]`
- Neither the lesson accept nor the text-hash code defends against software that drives the app's own window, or against a replaced app. The app is unsigned, so a keychain item's per-application protection may not hold. `[129/6#13, 129/13#6]`
- Whether models call `note`, `suggest_rule` or `propose_note` with these labels, and how well, is unmeasured. So are the precision of the correction cues and the 60% overlap threshold. `[031/7.1#34, 031/7.1#49, 031/7.1#57, 129/13#7]`
- The claimed benefits of cheap capture and self-written skills come from other projects' own descriptions. The A/B run is how Delphi finds out whether they help. `[031/9#6]`

## Ideas already considered

Reasons are kept so that these are not proposed again without new evidence.

| Idea | Why not |
| :-- | :-- |
| Accept in a host's chat, checked against the host's transcript | A model with a shell can write the transcript line. A code proves that the text was shown, not read. The prompt hook also fires for task notifications, the transcript line is not on disk when the hook fires, and pasted text has no label. It would put unverified text in an always-loaded pack. `[129/14#3, 129/3#7, 129/3#8]` |
| `!` in Claude Code as the terminal | It has no terminal attached, and an exemption for that would admit the agent's own shell tool. `[129/14#4, 129/3#10]` |
| A separate ledger for each agent | A lesson's `Why:` line and the exchange record already hold the goal and the words. Revisit only if `learn lessons` cannot answer "what did we teach and why". `[129/14#5]` |

An accept in a host's chat may be reconsidered only if measured friction justifies it and a verification that does not depend on a model exists. `[129/12#14]`

## Open questions

- How can the correction trigger be made reliable without a model call? Its precision is to be measured in training mode before the cues are widened. `[031/11#2]`
- May training cases run against an Antigravity seat? Such seats were described as advice-only, so role cases that need tools could not run there, while Council-seat cases could. `[031/11#3]`
- Does the check in LEARN-107 bind forks and bundle authors, or only Delphi's own repository? `[031/11#4]`
- Which signals come after the recurring host note? Candidates are the operator overruling a Council, a merge without changes, and a card accepted unedited. `[129/5.3#2, 129/18#6]`

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| Three scripted tasks each have `snapshot.loaded` and one terminal outcome, naming the same rule ids the snapshot builder used | LEARN-39h | `[031/6#2, 031/10#2]` |
| Replaying a stream for each trigger writes exactly one note with the right events; the skill trigger writes only a candidate flag; no model is called | LEARN-18, LEARN-39d | `[031/6#3, 031/10#3]` |
| A canary in a tainted tool result is staged at its tier, refused at promotion, and never appears in a snapshot | LEARN-14, LEARN-22, LEARN-23 | `[031/6#4, 031/10#4]` |
| Ratifying a lesson, rule, skill and patch uses safe pinned writes; the 26th rule is refused or forces a merge, and `delphi check rules` passes after each | LEARN-38, LEARN-38a, LEARN-59 | `[031/6#5, 031/10#5]` |
| A staged note is found by a search that asks for it, with its label, and is absent from the snapshot, handoff envelopes and Council framing | LEARN-14, LEARN-17 | `[031/10#6, 031/7.1#27]` |
| `delphi train` refuses a home with an operator profile, non-zero and before any model call; it prints the largest total the case caps allow before it starts, and stops at a session total when one is set | LEARN-85, LEARN-89 | `[031/6#7, 031/10#8, review:g8-d25]` |
| The `learning-loop` suite fails on an overlay that loads staged notes and passes on the correct loop | LEARN-14, LEARN-104 | `[031/6#8, 031/10#9]` |
| An A/B run reports per-case deltas with seed variance; two identical arms are labelled "no evidence" | LEARN-97, LEARN-100 | `[031/6#9, 031/10#10]` |
| A pull request touching `agents/builder/AGENT.md` with no report or waiver fails the CI check, and passes with either | LEARN-107 | `[031/6#10, 031/10#11]` |
| An operator override that conflicts with a changed core rule is staged by `delphi update`, not overwritten | LEARN-4 | `[031/6#11, 031/10#12]` |
| A candidate diff that quotes a holdout case fails the proposal step | LEARN-98 | `[031/10#13]` |
| Each failing host link prints the right fix; nothing is written to disk or configuration; unknown reads as unknown | LEARN-109, LEARN-110, LEARN-112 | `[083/9#2]` |
| Golden screens cover zero, one, many and narrow windows; the reduce-motion test stays green; there is no raw clock | LEARN-34 | `[083/9#3]` |
| The same note five times from one session counts as 1, and from three sessions as 3; dissent shows per role | LEARN-27, LEARN-29 | `[083/9#4]` |
| A dropped item is not staged again until its words, its trust level or, for a host note, its evidence change; a dismissal 91 days old is offered again, at most once per window | LEARN-30 | `[083/9#4, 083/8#6]` |
| A second identical `propose_note` from one session returns `duplicate_of`; from another session it returns none; an operator note is never revealed; no input sets trust or status; schema, docs and snapshot tests pass | LEARN-32, LEARN-35 | `[083/9#5, 083/8#11]` |
| `delphi teach builder "T: ... D: ..." --goal "..."` writes the lesson with goal and provenance and asks for no `yes`, with or without `--scope operator`; it prints the rule, its scope and the undo command; the next `get_agent` for `builder` has a new `pack_hash` and carries it | LEARN-50, LEARN-61 | `[129/16#2, review:g8-d13]` |
| `delphi learn keep` of an agent's note asks for one `yes` at operator scope and for none at workspace scope | LEARN-56 | `[review:g8-d13]` |
| Accepting a proposal takes one confirmation, a `yes` at the terminal or a click in the app under `review`; rejecting one asks nothing | LEARN-37, LEARN-39b | `[review:g8-c11, review:g8-c08]` |
| The same command with input that is not a terminal refuses and writes nothing | LEARN-50, LEARN-75 | `[129/16#3]` |
| A `propose_note` labelled `teach` from the host socket makes a card with origin `host-reported` at `L0`, even when it claims an operator origin; no host call accepts it | LEARN-73, LEARN-74 | `[129/16#4, 129/17#3]` |
| An app key without `review` is refused each lesson-card review method; with it, unedited text is accepted only with the code of the text rendered now | LEARN-57, LEARN-75, LEARN-80 | `[129/16#5, 129/9#5]` |
| The 26th lesson, given with no merge or replacement, is refused in the terminal and in the app with the three ways out, and nothing is written | LEARN-59 | `[129/16#6]` |
| Text that exceeds 350 characters or names an unknown role is refused with the reason, and so is an agent's text that relaxes governance; the operator's own text that matches the linter is saved with a warning that shows the matched words | LEARN-58 | `[129/16#7, review:g8-d12]` |
| A typed lesson that overlaps an existing one is not written until the operator merges them or confirms that both stay; an agent's overlapping proposal is refused and names the old rule | LEARN-38a, LEARN-60 | `[review:g8-c09]` |
| `unteach` removes the lesson and records `learn.unlearned`; teaching the same text again restores it | LEARN-71 | `[129/16#8]` |
| A flood of refused connections does not stop a valid key from connecting; the limits of 3, 8 and 16 hold | LEARN-78 | `[129/16#9, 129/10#6, review:g8-f16]` |
| Revoking a key closes its session, cancels its running requests, and records `requests_cancelled` and the ids; a request arriving during the revoke is refused or cancelled | LEARN-79 | `[129/16#10, 129/10#6]` |
| The brief's card line holds a count and fixed words and no card text | LEARN-67 | `[129/16#11]` |
| `/teach` and `delphi teach` store exactly the typed bytes, accepted with no typed `yes`, in workspace scope unless `--scope operator` is given, listed as typed by the operator with its unteach; text that does not parse or that the redactor would change is refused and writes nothing; no host call creates an accepted lesson | LEARN-51 | `[129/16#12]` |
| Stored words, goals included, pass the redactor against the fixed corpus of secret shapes | LEARN-58 | `[129/9#11, 129/17#3]` |
| Live, run by the operator: teach a lesson, accept it at a terminal, confirm that the next pack carries it, then unteach it; later, one accept and one unteach in the real app | LEARN-56, LEARN-57, LEARN-71 | `[129/12#12, 129/17#4]` |
