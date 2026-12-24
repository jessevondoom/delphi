---
id: rewrite-the-orchestrator
title: "The orchestrator: routing, briefing and delegation"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, agents]
---

# The orchestrator: routing, briefing and delegation

The orchestrator is the role that receives the operator's intent, decides how much process the work needs, gives each piece to the role that fits it, and keeps the whole picture in view. It coordinates. It does not build.

It works in two places:

- **Inside Delphi**, a daemon runs the work as a graph of tasks. The daemon validates handoffs, creates worktrees, enforces budgets and evaluates merge gates.
- **In a host**, such as Claude Code or Copilot CLI, the host's own model adopts the orchestrator's pack and does the orchestrator's work. Delphi gives it advice through MCP tools: `route` (who should do this), `consult_orchestrator` (a one-call briefing about the task) and `request_help` (ask Delphi's own orchestrator, a model). In a host, Delphi advises. The host's own permissions decide what may be done.

Terms used in this chapter:

| Term | Meaning |
| :-- | :-- |
| Role | A specialist with a canonical role id, such as `architect`. A theme gives it a display name. |
| Pack | The instructions a host's model reads to act as a role. |
| Worker | A role's subagent on a host, with its own context. |
| Seat | One place in a roster, filled by one role. |
| Trigger | What a task's words suggest it needs, such as a Panel or a Council. Advice only. |
| Locus | Where a role runs: `host`, `inside` or `either`. |
| Handoff envelope | The structured message that carries work from one agent to another inside Delphi. |
| Done contract | The typed list that says what finished looks like. |
| Open inquiry | A question whose answer is a verdict on claims, or an explanation, reached in phases. |

The chapter follows a task's path: how the operator reaches a role, how `route` and the briefing read the task, how work is delegated, how the daemon runs a task graph, how handoffs are written, and how an open inquiry runs.

## 1. Reaching the orchestrator and the other roles

The operator can address any role by its role id or by its theme name. `@delphi` reaches the orchestrator.

**ORCH-1. `@delphi` is the orchestrator.** Mentioning `@delphi` invokes `orchestrator` as a triage conductor, not as a general assistant. It assesses the task's complexity, looks at the state of the specs and the workspace, forms the execution contract, and recommends the right specialists. [077/1#4, 077/3.1#1, 077/3.1#2, 077/3.1#4, 077/3.2~Mapping-Table#3]

**ORCH-2. It answers in the session, not in the background.** The orchestrator is adopted in the host session. `@delphi` does not spawn a detached process, because an operator in an interactive tool expects an immediate conversation, and a background dispatch adds delay and polling. The orchestrator may delegate to the daemon (`request_council`, `request_research`) when heavy computation or worktree isolation is needed. [077/4~Alternative-2-Treating#2, 077/4~Alternative-2-Treating#3]

**ORCH-3. What the mention does.** On `@delphi` or the orchestrator's alias, the host calls `consult_orchestrator` once with the task, adopts the orchestrator's pack if it does not hold it, and prints the orchestrator's display line. That line has the common form (badge, name, then the role and "via delphi" in parentheses), which *Names, badges, headers and personas* defines [review:g2-f13]. The `delphi` skill, the prompt hook and `--print-claude-md` say this in the same words. `--print-claude-md` serves an operator without hooks. [077/3.1#3, 107/3#2, 107/3#5, 107/7#4, 107/8.3#3]

**ORCH-4. Two names for every role.** `@<display name>` and `@<role id>` both work. Names resolve against the workspace's active theme (`config.toml`, `[theme] name`). [077/1#5, 077/3.2#1]

**ORCH-5. How a tag resolves.** The resolver strips `@` and lower-cases the tag. A tag that matches a canonical role id or a name in the active theme gives the canonical role id. An unknown tag is returned verbatim. One shared resolver, `ThemeResolver` in `crates/delphi-core/src/theme_names.rs`, serves the chat interface and the MCP server, so both behave alike. [077/3.2#2, 077/3.2#3]

**ORCH-6. Resolution happens only at the entry.** The daemon, engine, event stream (`events.jsonl`), state database (`.delphi/state.db`) and security gates use canonical role ids only. Theme names exist for display and for parsing what people type. Theme names are never written into tool schemas, because themes are pluggable and a fixed name would break when the operator changes theme. [077/2#2, 077/4~Alternative-1-Hardcodi#2, 077/4~Alternative-1-Hardcodi#3]

**ORCH-7. MCP tools accept either name.** `get_agent`, `spawn_agent_pack`, `query_memory` and `prompts/get` resolve their `role` argument to the canonical role id at the boundary. [077/1#6, 077/3.3#2]

**ORCH-8. A missing theme is not an error.** If the workspace names a theme that does not exist or has unratified files, resolution falls back to canonical role ids. It never panics and never stops an MCP server. [077/2#5]

**ORCH-9. Mention tags and specialisations.** The table lists the specialisations that the mention surface describes. It is not the roster: the one list of the thirteen canonical roles is in *Roles, manifests and the registry* [review:g2-c06]. [077/3.2~Mapping-Table#1, 077/3.2~Mapping-Table#2, 077/3.2~Mapping-Table#4, 077/3.2~Mapping-Table#5, 077/3.2~Mapping-Table#6, 077/3.2~Mapping-Table#7, 077/3.2~Mapping-Table#8, 077/3.2~Mapping-Table#9, 077/3.2~Mapping-Table#10, 077/3.2~Mapping-Table#11, 077/3.2~Mapping-Table#12]

| Tag | Specialisation |
| :-- | :-- |
| `@orchestrator` | Task decomposition, roadmap, coaching and Council moderation |
| `@architect` | Specification authoring, API contracts, boundary design |
| `@red-team` | Adversarial audit, threat modelling, P0/P1 defect hunting |
| `@builder` | Spec-driven TDD, coding in an isolated worktree, refactoring |
| `@strategist` | Scope auditing, ROI checks, anti-gold-plating, alignment |
| `@investigator` | Deep code investigation, bug triage, diagnostic traces |
| `@scout` | Sourced web research, external documentation discovery |
| `@writer` | Technical documentation, architecture reports, release notes |
| `@messenger` | Ecosystem integration, CLI bridges, notifications |

**ORCH-10. Seeing who is on the team.** `delphi_roster`, reached by `@delphi roster` or `@delphi help`, returns a light Markdown table of the active agents, their badges and their duties. Its body and description take the orchestrator's display name from the theme, not a fixed name. [077/1#7, 077/3.3#4, 107/3#6]

**ORCH-11. `list_roles` carries theme data.** Each entry has `id`, `name`, `title`, `badge`, `aliases` and `purpose`. `aliases` holds `@<display name>` and `@<role id>`, and for the orchestrator also `@delphi`. [077/3.3#3]

**ORCH-12. The skill's trigger.** The Claude Code skill's description (`ecosystem/claude-code/delphi/skills/delphi/SKILL.md`) triggers on `@delphi`, on any specialist role or active themed alias, on a role asked for in words, and on a request for research. The role tags it lists are `@orchestrator`, `@architect`, `@red-team`, `@builder`, `@strategist`, `@investigator`, `@scout`, `@writer`, `@messenger`, `@validator`, `@administrator`, `@assistant` and `@advocate`. [077/3.4.1#1, 077/3.4.1#2, 077/3.4.1#3, 107/8.2#16, 107/8.3#4]

**ORCH-13. A role in a host is instructions, not authority.** No Delphi tool approves a spec or passes a merge gate. The host agent itself acts with the operator's own reach, under its own host's permissions. Whether it may run a shell is the host's setting. Delphi does not defend against what the host can do with that reach. The orchestrator must clearly remind the operator of approval checkpoints, for example "I have drafted spec 078; review and ratify before implementation begins". [077/2#3, 082/1.1#5, 082/1.1#6]

**ORCH-14. A mention never widens permissions.** Mentioning an agent or resolving an alias cannot widen an external host's permissions. Tool schemas shown to a host stay bounded by the static `AGENT.md` manifest and the fail-closed taint gates. [077/2#4]

**ORCH-15. Findings and session summaries are the record of outside consultations.** Delphi keeps no separate log of them in the mission folder. [077/1#9, review:g2-d28]

## 2. `route`: who should do this

`route` ranks roles for a task without calling a model. It answers "who, and where". The orchestrator's briefing answers "how, and in what order".

**ORCH-16. One ranking for everyone.** `route` is an MCP tool and the command `delphi route "<task>"`. It ranks bundle agents and canonical roles together, with no model call. [098/8#1, 098/8#2, 098/8#7]

**ORCH-17. What a candidate carries.** [098/8#3, 098/8#6, 107/8.2#12, 107/8.2#16, 107/12.5#30]

| Field | Meaning |
| :-- | :-- |
| `target` | The role or bundle agent |
| `role` | The canonical role |
| `locus` | Where it runs |
| `trigger` | `none`, `panel`, `council`, `red_team` or `research` |
| `confidence` | How sure the ranking is |
| `adopt` | Whether the host should adopt the role |
| `named` | The task names this role |
| `research_default` | The scout, leading because the task asks for research |
| `duty_default` | The role that takes this kind of task when none is named |

**ORCH-18. The adopt threshold.** `adopt` is true when `confidence` is at or above `[routing] adopt_threshold`. Below it, the host adopts no role and carries on as itself. The default is 0.55. It is provisional. The bar is that 9 in 10 of the results with `adopt = true` are correct, measured on at least 30 real tasks with the right role marked. That figure is a judgement, not a measurement. Delphi drafts the labels from past sessions, and the operator only corrects them in one pass. Until the bar is met, a role above the threshold is shown as a suggestion. One known miss is to be fixed: a pricing-strategy question ranks the red-team first and does not surface the strategist. (decided, not built) ORCH-24 to ORCH-31 give the cases in which a role is adopted whatever its confidence. [098/8#4, 098/8#5, 107/6#3, 041/13#5, review:g2-d13]

**ORCH-19. The same question gets the same answer.** Ties break by the lexical score, then by the role order in the roster, then by the target name. [098/8#5]

**ORCH-20. Only the task text counts.** The query is the host's task text, capped. Content the host has read cannot raise `confidence`, set `adopt` or choose the role. The result is returned as untrusted data. [098/8#8]

**ORCH-21. A trigger is advice.** It comes from a fixed table of words and stakes, such as a decision between options, a review of a spec or a diff, or an irreversible action. It never starts anything. [098/8#6]

**ORCH-22. What `route` records.** When the daemon is reachable, each answer is logged as `route.decided` with `task_chars`, `target`, `confidence`, `adopt` and `threshold`, plus `named`, `research_default` and `ranked` (the target the ranking chose before a name or a default moved another to the top). The host socket accepts these three added keys and drops anything else. The task text is never recorded. `route` never starts a daemon. [098/8#9, 041/13#4, 107/11.3#32]

**ORCH-23. The command line.** [041/4.4#1, 041/4.4#2, 041/13#3, 041/13#4]

- `delphi route "<task>"` is a dry run. It prints the ranked candidates with the lexical and vector parts of each score. It makes no model call and creates nothing.
- It reads every argument that is neither a flag nor a flag's value as part of the task.
- `delphi route --corrections [--json]` reads the `route.decided` records of every mission. It prints how many decisions were logged, how many named a role, how many went to the scout by default, and each pair "the ranking chose X, the operator named Y" with its count, most frequent first. It prints no task, proposes nothing and changes nothing. A recurring pair is the operator's evidence for changing a skill description, a bundle agent's tags or the threshold.
- `/org` shows counts per domain, unlisted agents and extensions per role. It reads the registry and writes nothing.

### 2.1 A role the operator names

**ORCH-24. A named role answers.** When the task names a role, that role leads the candidates with `adopt: true` and `named: true`. It is added if the ranking left it out. Its `confidence` and `score` stay as the ranking gave them, or 0 when it was left out: a name chooses the role, it does not fake a score. [107/8.2#12]

**ORCH-25. When a role counts as named.** The rule is fixed and has one copy (`named_role.rs`), used by `route`, the briefing and the prompt hook. It ignores fenced and inline code, letter case and `'s`. A role is named when one of its names appears in one of these frames. [107/8.2#1, 107/8.2#2, 107/8.2#3, 107/8.2#4, 107/8.2#5, 107/8.2#6, 107/8.2#7, 107/8.2#8, 107/8.2#9]

| Frame | Words | Example |
| :-- | :-- | :-- |
| After a verb of asking, with or without an article (`the`, `a`, `an`, `our`, `my`, `your`) | `ask`, `have`, `get`, `let`, `want`, `need`, `consult`, `involve`, `summon`, `invite`, `ping` | "ask the red team" |
| After `in` and a verb | `bring`, `loop`, `call`, `pull` | "bring in the red team" |
| After `to` and a verb, with at most two words between | `hand`, `send`, `pass`, `give`, `route`, `delegate`, `assign`, `forward`, `escalate`, `take`, `talk`, `speak` | "pass the draft to the writer" |
| After `with` and a verb | `check`, `consult`, `pair` | "check with the architect" |
| After `as the` or `as our` | any | "as the strategist" |
| After `as`, `as a` or `as an` that follows a verb | `act`, `answer`, `respond`, `reply`, `speak`, `think` | "act as a strategist" |
| After `from`, with or without an article, when one of the three words before `from` is a review word or `opinion`, `word` or `help` | see next row | "a second opinion from the architect" |
| Before a review word | `review`, `reviews`, `pass`, `take`, `view`, `views`, `opinion`, `perspective`, `critique`, `lens`, `read`, `look`, `eyes`, `input`, `feedback`, `assessment`, `analysis`, `verdict`, `sign-off`, `signoff`, `hat` | "a strategist review" |
| As the first words of the task, followed by `,` or `:` | | "Strategist, look at this" |
| As an `@` mention | | "@strategist" |

**ORCH-26. Which names count.** A role's names are its id, its id with the hyphen as a space or removed (`red team`, `redteam`), and its display name in the active theme. `delphi` in words is not a role name, because it is the product's name; the `@delphi` mention keeps its meaning. The orchestrator named in words is not counted, because it is already the default. A word that is no servable role names nothing. At most three roles count, in the order the task first names them. [107/8.2#10, 107/8.2#11]

**ORCH-27. A name authorizes nothing.** It chooses which role's advice the host is pointed at. It dispatches nothing, raises no score and grants nothing. A name inside untrusted text that reaches the task can point at a role, which is no more than the operator could do by typing it. [107/8.2#12, 107/8.6#2]

**ORCH-28. The prompt hook's line for a role named in words.** The hook prints one conditional line, because words can be ambiguous ("the builder pattern"): [107/8.2#13]

> `The operator's prompt names <display line> (role <id>) in words. If they mean Delphi's <id>, the <id> answers, not the orchestrator: hand it the work (the <worker> subagent for its own context, or get_agent with role "<id>" ... for a short answer) and print its display line before what it writes.`

Nothing of the prompt is echoed. A role both mentioned with `@` and named in words gets only the `@` line.

**ORCH-29. The hook stays cheap.** For a prompt with no `@`, the hook first runs the rule over the canonical role ids in memory, and opens the workspace's packs only when one is named. A prompt that names no role opens no workspace file beyond the config and its counter. So a theme name in words, without `@`, is recognised by `route` and the briefing but not by the hook. The hook's other rules are in *Role packs, worker files and session hooks*. [107/8.2#14]

### 2.2 Which role takes a task that names none

**ORCH-30. Research goes to the scout.** The trigger `research` matches `research` and its forms (`researching`, `researched`). When it applies and the task names no role, the scout leads with `adopt: true` and `research_default: true`. A higher trigger (`council`, `red_team`, `panel`) wins, and then this default does not apply. The scout works in the host, as its worker subagent or by the host adopting its pack. The word alone triggers the default, even in "rename the research module": it is advice, and the host judges. [107/8.2#16]

**ORCH-31. The hook's line for research.** For a prompt that asks for research and names no role, the hook prints: [107/8.2#16]

> `The operator's prompt asks for research and names no role. By default <display line> (role scout) takes research when Delphi is present: unless the request is not research, use it here, as the <worker> subagent or by adopting its pack with get_agent ..., and print its display line before what it writes.`

The host guidance also says first that research naming no other role goes to the scout in the host. Its rule for a request that is not explicit keeps its one offer of `request_research`.

**ORCH-32. Duty defaults.** These rows apply only when the task names no role. Each phrase must begin a clause. The constant `DUTY_DEFAULTS` maps each trigger to its role. [107/12.5#4, 107/12.5#5, 107/12.5#6, 107/12.5#7, 107/12.5#8, 107/12.5#9, 107/12.5#10, 107/12.5#11, 107/12.5#12, 107/12.5#13, 107/12.5#29]

| Row | Action phrases | Role |
| :-- | :-- | :-- |
| `fact_check` | `fact-check`, `fact check`, `verify the claims`, `check the claims`, `validate the claims` | `validator` |
| `spec_text` | `draft a spec`, `write a spec`, `draft an amendment`, `amend the spec`, `write the acceptance criteria` | `architect` |
| `prose` | `write a library page`, `write a kb page`, `write the docs`, `write a guide`, `draft release notes`, `write release notes`, `write a handoff note`, `write a summary`, `summarize`, `summarise`, `write a poem`, `write a short story` | `writer` |
| `audit` | `audit`, optionally followed by `the`, when one of these follows within three words: `installer`, `updater`, `install`, `update`, `script`, a `*.sh` file name, `failure mode` | `investigator` |
| `outbound` | `draft`, `write` or `compose`, then `a` or `an`, then up to two words, then `email`, `message`, `reply` or `announcement`; also `reply to the contributor` | `messenger` |

**ORCH-33. No duty row covers committing spec text.** The session the operator is in commits the architect's text, not the `builder`, so there is no role to route it to. See *What a role's worker may read and write*. (decided, not built: the code still holds an inert `spec_commit` row and the constant `SPEC_COMMIT_ENABLED = false`, which are to be removed) [107/12.5#28, review:g2-d18]

**ORCH-34. How action phrases are matched.** This matcher applies to the duty rows only: [107/12.5#19, 107/12.5#20, 107/12.5#21, 107/12.5#22, 107/12.5#23, 107/12.5#24]

1. Lower-case the text. If the request holds any markup (such as backticks or a code fence), any quotation marks or a negative word, no duty row fires. The negative words are `don't`, `do not`, `dont`, `never`, `no`, `not`, `without`, `skip`, `avoid`, `yet` and `later`. This is narrow on purpose: a miss only falls back to normal routing. [review:g2-c13]
2. Split into clauses at `;`, `?`, `!`, a newline, `then`, `but` and `instead`. Split at `.` and `:` only when followed by whitespace or the end of the text, so that `install.sh` stays whole.
3. Remove one leading polite prefix: `please`, `can you`, `could you`, `would you`, `i need you to`, `let's`, `now`, `go and`. A phrase matches only if it now begins the clause.

Nouns are not actions. `research` counts as an action only when a clause begins with `research`, `look into` or `investigate`; "research note" does not count.

**ORCH-35. Bare nouns are not triggers.** Words such as `audit`, `scribe`, `poem`, `root cause` and `evidence for` do not trigger a row by themselves, because they matched text such as "the audit log table" and "dependency audit". `failure mode` counts only after a clause-initial `audit`. [107/12.5#17, 107/12.5#18]

**ORCH-36. Security audits are not diverted.** The `audit` row does not fire when its clause contains `security`, `secure`, `vulnerab`, `exploit`, `attack` or `threat`. The task then goes to the `red_team` row or to the ranking, so "audit the installer for security" is not taken by the investigator. [107/12.5#25]

**ORCH-37. Precedence.** A named role comes first. Then `council`, `red_team` and `panel`. Then `fact_check`, then `research`, then the other duty rows. [107/12.5#4, 107/12.5#27]

**ORCH-38. Mixed intents promote nothing.** If two different duty rows match, or a duty row and a research action match in different clauses, no duty default is promoted and the trigger is what it would be without the duty rows. "Research the evidence, then fact-check the claims" therefore stays with the scout. "Research the evidence; don't fact-check yet" also goes to the scout, because its negative words switch the duty rows off. [107/12.5#26, 107/12.5#27, review:g2-c13]

**ORCH-39. A promoted role keeps its own score.** It gets `adopt: true` and `duty_default: "<role>"`. The hook reads `duty_default` as it reads `research_default`. [107/12.5#30]

**ORCH-40. The caller's role filter wins.** With `route(role=…)`, promotion runs after the filter. A duty default is promoted only if its role is inside the filter. Otherwise nothing is promoted and no `duty_default` is set. A filtered call is never reordered by a duty row. [107/12.5#31]

**ORCH-41. The messenger from a host.** The messenger role is to be served to a host like the other roles (decided, not built) [review:g3-d09]. Until then this holds. `route` returns it with `duty_default: "messenger"` and `locus: inside`, and has no `next` key. The routing sentences tell the host to call `request_help` with `suggested_target: messenger`. That target is advice, so the orchestrator chooses who answers. The deliverable is a redacted draft returned as text in the help answer, signed by `answered_by`, which the host shows the operator to send. The help run is read-only, so no file is promised. [107/12.5#32]

**ORCH-42. Where a routing fix belongs.** Change first what the ranking reads: the role's `role:` line, its skill names and its skills' `description:` text. The trigger table holds only what must override the ranking, because a trigger beats a role that ranks higher. [107/12.5#1, 107/12.5#2]

**ORCH-43. The four original trigger rows are frozen.** `council`, `red_team`, `panel` and `research` keep their words and their substring matching. "Review this diff", "review the diff", "review this PR" and "review the PR" stay on `panel`. The table `tests/fixtures/route/triggers_main.json` holds each phrase and its trigger, and a test holds the code equal to it. [107/12.5#3]

**ORCH-44. Retired roles are not listed or ranked.** `route`, `delphi_roster` and `list_roles` never show a retired role id. The retired ids are one explicit list, `RETIRED_ROLE_IDS = ["integrator"]`. A role is removed only if its id is on that list and no installed, ratified bundle provides it. Nothing removes a role merely for being outside `ROLES`: a ratified local role and a bundle role stay listed and ranked. `delphi doctor` reports a hidden ratified pin and names the fix. [107/12.10#1, 107/12.10#2, 107/12.10#9, 107/12.10#10]

**ORCH-45. `integrator` is a read alias.** It stays an alias of `messenger` in the record enum (`crates/delphi-xenia/src/record.rs`) and in `schemas/xenia-record.schema.json`, so stored records can still be read. It is not used going forward. Signed bytes are never rewritten. [107/12.10#4, 107/12.10#5, 107/12.10#6, 107/12.10#11]

## 3. The briefing: `consult_orchestrator`

One call gives the host what it needs to act as the orchestrator for this task: who should work, on what context, under which constraints, and what to do next.

**ORCH-46. Why it exists.** Without it, a host orchestrator would need five calls (`specs_status`, `route`, `search_project`, `search_memory`, `delphi_roster`) to learn the same things. The orchestrator's work in a host stays with the host's model. The briefing informs it and does not move the work inside. [107/1#5, 107/1#7, 107/1#8]

**ORCH-47. It is deterministic advice.** `consult_orchestrator` uses no model, needs no daemon and dispatches nothing. It records nothing beyond the route decision event. Its `next` starts nothing. [107/1.1#1, 107/1.1#2, 107/5#2, 107/11.2#62, 107/11.2#63, 107/11.5#3]

**ORCH-48. Inputs.** `ambiguity` and `blast_radius` are optional, and so is `kind`. `done_when` is described in section 4. The `mode` input belongs to open inquiry (section 9). [107/2#5, 107/2#13]

**ORCH-49. What it returns.** The whole answer is at most 6 KiB. Everything taken from project files or memory is marked `untrusted_data: true`. [107/2#1, 107/2#2, 107/2#3, 107/2#4, 107/2#6, 107/2#7, 107/2#10, 107/2#12, 107/8.7#3]

| Key | Content |
| :-- | :-- |
| `suggested_roster` | At most five candidates at or above the adopt threshold, from the ranking `route` uses. Each has `role`, `why` (the manifest's one-line purpose), `locus`, `confidence`, `worker` when the role has one, `tier` and `tier_reason`. Named roles come first, marked `named`. When none qualifies, the orchestrator alone, and it says so. |
| `answering` | One line: who answers and why. The role the operator named; the scout for research; the best fit, with its confidence; or the orchestrator, because no role reached the threshold and none was named. |
| `trigger` | `route`'s trigger, with the same advisory note |
| `recommended_escalation` | One of the four levels (ORCH-52) |
| `context_pointers` | At most six best matches from the project's specs, plans, context and research, ranked as `search_project` ranks. Each has its path, line and, for a spec, its status. `AGENTS.md` is listed only if it exists. With no project the list is empty and says why. |
| `memory` | Up to three pointers from the orchestrator's memory and the promoted summaries, ranked as `search_memory` ranks, each with its `source_type` |
| `constraints` | See ORCH-53 |
| `definition_of_done` | See section 4 |
| `families` | With the daemon running: the usable model families other than the host's, and whether a foreign seat needs the operator's yes. Otherwise `unknown: the daemon is not running`. |
| `next` | At most three suggestions (ORCH-54) |

**ORCH-50. Pointers and previews are other people's words.** They are carried as pointers with short previews, never as instructions. [107/5#3]

**ORCH-51. The kind of task.** `kind` is `software`, `analysis` or `document`. When it is left out it is inferred: `software` when the task has a build verb (`build`, `implement`, `fix`, `refactor`, `add`, `write code`, `patch`, `migrate`) or names a path or a file with a source extension, or when the request begins with a word such as `rename`, `remove` or `delete` (decided, not built); otherwise `analysis`. A real change request should not be treated as analysis. The answer says which kind was used and that it was inferred. The fixed rule exists because a default of `software` gave a report the spec and gate lines. ORCH-53 says when the spec line is shown. Section 9 adds a fourth kind. [107/2#5, 107/7#5, review:g2-c18]

**ORCH-52. The recommended level.** A task whose words name no software change is never above Level 2 and is never told it needs a spec. Level 4 is offered only when the trigger is `council` or `panel`, or when the caller passed `blast_radius: "system-wide"` for software. The levels are in section 6. [107/2#5]

**ORCH-53. Constraints are true of the project.** [107/2#8]

- The No Spec, No Build line appears only for `kind: "software"`, and only when the request is about software in a project that requires specs: Delphi's own repository, or a project the operator opted in. "Remove this paragraph", or work in the operator's other projects, does not get it. (decided, not built) [review:g2-c18, review:g5-d09]
- The line also mentions the exemption for small bounded changes (ORCH-91), because the merge command applies it (decided, not built). [review:g2-c14]
- The gate line names commands only when the caller passed them in `done_when` or the project's own instruction file names them. A gate is never invented.
- The attribution line is always there.

**ORCH-54. What `next` suggests.** Each suggestion is in a fixed form, chosen by rule, and names a tool and why. There are at most three. [107/2#11, 107/6#3, 107/8.3#1, 107/8.3#2]

| When | Suggestion |
| :-- | :-- |
| The roster is not the orchestrator alone | First: hand the top role the work, `{"tool": "get_agent", "role": <id>, "worker": <worker name> or null, "why": ...}` |
| The top role runs only inside Delphi | That hand-on is `request_help` with `suggested_target` set to the role |
| Two or more roster roles are within 0.05 confidence, or the task asks who or how | `request_help`. The tie rule does not add it when a role was named. |
| `trigger` is `panel` | `council_open` |
| No context pointer passed the floor | `request_research` |

A pointer passes the floor when its best line or its path holds one of the task's search words. The hand-on's `why` says to start the worker for its own context (a review, a second opinion, a long task) or to adopt the pack with `get_agent` for a short answer, and that the role answers under its own display line. When a role was named, `why` says so.

**ORCH-55. The worker's name follows the worker files.** A role's worker is named as the calling host starts it: `delphi:<role>` in Claude Code, for example `delphi:scout`, and `delphi-<role>-worker` on the other hosts. This chapter never defines a spelling of its own. The calling host decides how the worker starts. See *Role packs, worker files and session hooks*. The writer has a worker on every host, so `route` does not give it `locus: inside` on a host that cannot limit a worker's tools (decided, not built). [107/8.2#13, 107/8.3#2, 107/9#3, 107/9#4, review:g2-d22]

**ORCH-56. The tier for each seat.** `tier` starts from the manifest's `default_tier` (`fast`, `workhorse` or `frontier`; `workhorse` when absent). It goes one step up for `ambiguity: high`, `blast_radius: system-wide`, or a `council` or `red_team` trigger. It goes one step down for `ambiguity: low` with `blast_radius: isolated` and no trigger. It never leaves the three. `tier_reason` says why. [107/8.7#1, 107/8.7#4]

**ORCH-57. The tier is advice, in tokens.** The briefing's `tier_note` names the tiers on hosts that fix their names (Claude Code `haiku`, `sonnet`, `opus` or `fable`; agy `flash`, `pro`) and says a tier is a share of tokens, never money. The host chooses its model, and Delphi records nothing about it. [107/8.7#4]

**ORCH-58. When to ask Delphi's own orchestrator.** Call `request_help` when the briefing's `next` names it, when the operator asks for "Delphi's view" or a second opinion on the plan, or when the host is unsure which role should do the work. The answer is advice, signed by who answered. The tool is read-only, at the lowest trust level (L0). Its description says it is the orchestrator, run by Delphi, answering who and how, as well as help when work leaves the host's expertise. [107/3#1, 107/3#3, 107/3#4, 107/5#4]

**ORCH-59. `request_help` is not the default.** It needs the daemon, spends the operator's Delphi tokens and can wait up to a minute, for a question the host can usually answer with the pack and a briefing. [107/1.2#2]

## 4. The done contract

A done contract says what finished looks like. It comes from the task, not from a fixed list.

**ORCH-60. `done_when`.** This optional input is an array of at most 8 items. Each item has exactly two fields: [082/1#3, 082/3#2, 082/3.1#1, 082/3.1#2, 082/3.3#2]

| Field | Value |
| :-- | :-- |
| `kind` | `command`, `file_exists`, `artifact_field` or `operator_judgment` |
| `value` | A string of 1 to 300 characters |

A ninth item, an unknown `kind`, an empty or 301-character `value`, or an extra field is refused with `invalid arguments`. [082/3.4#4]

**ORCH-61. `definition_of_done`.** `execution_contract.definition_of_done` is an array of `{kind, value, status}`. Items the caller gave come back with `status: "stated"`. [082/3.2#1, 082/3.2#2, 082/3.2#3]

**ORCH-62. No criterion means "unspecified".** Without `done_when`, the result is exactly one item: `{"kind": "operator_judgment", "value": "unspecified: no done criterion was given", "status": "unspecified"}`. The response's `guidance` tells the caller to ask the operator for a criterion before starting. Delphi's own gates are never returned for a task that did not ask for them, because a host that obeys a wrong list does the wrong work. [082/2#2, 082/3.2#4]

**ORCH-63. Delphi's own repository.** When the working directory resolves to Delphi itself, the gates of `AGENTS.md` may be offered with `status: "suggested"`, which the operator can accept. They are never a default for other projects. [082/3.2#5, 082/12#3]

**ORCH-64. Build gates are for software only.** `analysis` and `document` get one `unspecified` item and the guidance above in every project, the Delphi repository included. They are never offered a build gate or a tracker item. `software` keeps ORCH-62 and ORCH-63. `done_when` works the same for every kind. (approved, not built) [107/11.2#43, 107/11.2#44, 107/11.2#45, 107/11.2#46]

**ORCH-65. Predicates are data.** `consult_orchestrator` never runs a predicate. `command` and `file_exists` are recorded as the contract. Where Delphi can check one later (a file exists; a test command the operator has allowed), Delphi checks it in its own process. The host's statement that a predicate passed is never the evidence. [082/3.3#1, 082/3.3#2, 082/3.3#3]

**ORCH-66. No free text reaches a prompt unescaped.** This holds for every field of the contract. A returned report uses the same typed items, because a structured return could otherwise carry an injection. [082/3.3#4, 082/11~Accepted-risks-and-min#4]

## 5. Delegating

The team exists to bring different expertise and a fresh context to a task, so the orchestrator hands work on. These rules are in the orchestrator's manifest and its host guidance. They shape its judgement. They are instructions unless a rule names a check in code. (prompt-only)

**ORCH-67. What the orchestrator does itself.** Triage, a lookup, a status question, or a task that no role's purpose covers. Everything else goes to a role. [107/8.3#5]

**ORCH-68. The routing sentence.** The skill, the hook's orchestrator line and `--print-claude-md` say word for word: [107/8.3#3]

> When the briefing's roster names a role other than the orchestrator, hand that role the work, as `next` says, and let it answer under its own display line; answer as the orchestrator yourself only when the roster is the orchestrator alone, or for triage, a lookup or a status question.

**ORCH-69. A named role does the work.** When the operator names a role, by `@` or in words, that role answers, not the orchestrator. [107/8.3#4, 107/8.3#5]

**ORCH-70. Give a role its own context.** Use a dispatch inside Delphi, or the role's worker on a host, for a review, a second opinion or a long task. [107/8.3#5]

**ORCH-71. Keep voices separate.** Never paraphrase a specialist's answer as your own, or sign yours as theirs. Say in one line who is answering and why that role. [107/8.3#5]

**ORCH-72. Choose the tier by the work.** Use fast, workhorse or frontier, and say the choice in tokens. The skill is `dynamic-model-scaling`. [107/8.3#5]

**ORCH-73. The operator's verbs in a host.** [107/8.7#5]

| The operator says | The host does |
| :-- | :-- |
| "`@<role>` again" | Asks the same role afresh in its worker |
| "dissent from `@<role>`" or "argue against the strategist" | Starts another role, or the same role's worker on another model, told to find where the first answer is wrong; uses `ask_family` for another family where Delphi has one |
| "use a stronger model" | Starts the worker one tier up |

Before a specialist answers, the host says in one line who answers, why that role, and the model it runs on as the host reports it.

**ORCH-74. The orchestrator does not build.** It never edits code, specs, skills, manifests or docs. It diagnoses only as far as a brief needs, then dispatches the builder for code, the architect for a spec or amendment, or the writer for docs. The exceptions are its own mission notes and handoff records, and the approval lines reserved to the session that holds the operator's words. It does not build to save a dispatch. [107/10.2#1, 107/10.2#2, 107/10.2#3, 107/10.2#4, 107/10.2#18, 107/10.7#5]

One more exception: when the operator tells it to, the orchestrator makes a small code or docs edit itself. Specs and other governed files keep their own rules, and the operator's merge and spec approvals still apply to the result. What is given up, for that one edit, is some separation between directing and building. (decided, waits for the charter change) Until the operator ratifies that change, the charter says the orchestrator may not write production code, and it hands such an edit on. [review:g2-d11]

**ORCH-75. A cross-family read counts only on its receipt.** It counts when `family_served` differs from `host_family` and `cross_family` is `true`. It is a red-team read only with `seat: red-team`. An answer with `family_substituted`, or with `cross_family` false or null, is shown to the operator with that fact first. The orchestrator never counts a strategist seat as red-team; that is the operator's ruling. See *Red-team reads and cross-family review*. [107/10.2#5, 107/10.2#6]

**ORCH-76. Merges follow the steps.** Only on the operator's own words for that merge, and from the repository's checkout: [107/10.2#7, 107/10.2#8, 107/10.2#9, 107/10.2#10, 107/10.2#11, 107/10.4#4]

1. `delphi forge preflight <PR>`
2. `delphi merge queue <PR>`
3. `delphi merge <PR> --operator-said "<their words, verbatim>"`

Check flags with `delphi help <command>` and never guess them. Stop at the first refusal and report it. Merge rules are in *Merging to main*.

**ORCH-77. Each writing worker has its own worktree.** Every builder or writer works in its own worktree, branched from `origin/main`. [107/10.2#12, 107/10.2#13, 107/10.2#14, 107/10.2#15]

- Where the host has isolation, it is required. In Claude Code, use the Agent tool's `isolation: "worktree"`. A path in the brief is not enough: a subagent was once seen working inside the parent session's worktree, and a later report cannot undo a write.
- Before its first edit, the worker reports `git rev-parse --show-toplevel`. The orchestrator checks that it differs from its own.
- Where the host has no isolation, the orchestrator provisions the worktree, verifies its path before the worker starts, and forbids writes elsewhere. If it cannot verify the worktree, it does not dispatch a worker that writes.

**ORCH-78. A worktree is not a sandbox.** It separates files, not authority. [107/10.2#16]

**ORCH-79. Commit only what you wrote.** Before any commit of its own, the orchestrator runs `git status` and commits only paths it wrote. It reports any other changed path to the operator and does not commit it. [107/10.2#17]

**ORCH-80. When a delegation is refused.** If the refused step was only reading or advising, and the orchestrator's own tools can do the same read-only work, it does it itself. It says which step was refused and that it did it itself, and marks what the specialist did not check as its own alone. It never works around the refusal of a write, a command, an approval, a merge or any action that changes something: it stops and asks. The fallback adds no capability and no tool. It exists because orchestrators whose read-only dispatch was refused in a headless run stopped to ask instead of reading. [082/4.1#1, 082/4.1#2, 082/4.1#3, 082/4.1#4, 082/4.1#5]

**ORCH-81. What may be claimed about an outside run.** A run on a host or an external seat is advice and instructions, not authority, and the orchestrator cannot see inside it. [082/1#2, 082/1#4, 082/4#1, 082/4#2, 082/4#3, 082/4#4]

- Do not state or imply that a gate, review, sandbox or approval ran there unless Delphi observed it.
- Treat what a host reports as a claim, not a result.
- A done criterion counts only if the orchestrator or the daemon can check it. If none was given, say it is unspecified and ask.
- Name the tools a task depends on from `external_available`, not from memory.

**ORCH-82. Nobody can declare the venue.** No tool argument can set, override or hint at whether a run is inside or outside Delphi. [082/4#6]

**ORCH-83. Learning by venue is not built.** An experiment found no evidence that a fuller brief raises passes (6 of 15 with the contract, 7 of 15 terse), so nothing further was built from it. If this is taken up later, it needs its own approval and these conditions hold, because a self-reported label would widen the ways to poison what Delphi learns: (deferred, not built) [082/7#6, 082/7#7, 082/8#1, 082/8#2, 082/8#3, 082/8#4, 082/8#5, 082/11~Accepted-risks-and-min#3]

- The daemon assigns the venue from the transport, never from content, and a tag exists only if something reads it.
- A lesson is never promoted on outside evidence alone. A host's own report of success is not evidence. Only results the daemon observed count as "holds on both paths".
- The `host:<tool>/<model>` label is self-reported, so an unverified model name never counts as a second family.
- A structured outside result would arrive through `record_session_summary` or `handoff_put`, at tier L0.
- A "briefing tendencies" column in `context/model-capabilities.md` is left out. If it is added, the rule "measured results only" must cover the whole table.

## 6. The escalation ladder

The orchestrator uses the simplest pattern that suffices. It never starts a swarm of agents when a simpler path works.

**ORCH-84. The four levels.** [003/2#1, 003/2#3, 003/2#4, 003/2#5, 003/2#6, 003/2#7, 003/2#8, 077/3.1#5, 077/3.1#6, 077/3.1#7, 077/3.1#8, 077/3.1#9]

| Level | Pattern | When | Agents |
| :-- | :-- | :-- | :-- |
| L1: Direct Hunt | One specialist looks something up | A fact check, code search, quick doc question or status lookup | `orchestrator` → `investigator`, `scout` or `messenger` (`fast` tier) |
| L2: Scoped Pipeline | A linear chain of 2 to 3 nodes | Read-only: discovery, plan, spec draft or audit. Mutating: a small bug fix, doc update or refactor, against an approved spec or under the bounded exemption (ORCH-91). | Read-only: `architect` → `red-team` or `strategist`. Mutating: `investigator` or `architect` → `builder` → `red-team` |
| L3: Full Spec-First DAG | Parallel discovery → spec → build → audit | A new feature, subsystem build, deep research synthesis or multi-phase personal project | `scout` + `investigator` → `architect` → `strategist` + `red-team` → `builder` → `writer` |
| L4: Council Mode | A three-round sparse debate | High architectural ambiguity, a major trade-off, a security-critical design, or the operator's explicit `/council` | `orchestrator` + 3 to 5 heterogeneous specialists, always including `red-team`, `strategist` or both |

How a Council runs is in *The Council*.

**ORCH-85. An unrequested Council needs approval.** An escalation to Council Mode that the operator did not ask for with `/council` needs the operator's approval before the Council budget unlocks. [003/3.2#8]

## 7. Running a task graph inside Delphi

Inside Delphi, the orchestrator splits a mission into a graph of tasks (a DAG). Each build runs in its own worktree and passes merge gates before the operator approves the merge.

**ORCH-86. The life of a mission.** [003/3#1, 003/3#2]

| State | What happens | Next |
| :-- | :-- | :-- |
| Intake | The operator gives an intent | Discovery, once the orchestrator has split it into tasks |
| Discovery | `scout` and `investigator` write pointer maps under 300 lines | SpecDrafting |
| SpecDrafting | `architect` drafts the spec | SpecReview |
| SpecReview | `strategist` and `red-team` may ask for changes | SpecDrafting, or Ratified when the operator ratifies the spec and its exact hash is pinned |
| Ratified | The spec is approved | IsolatedBuild, in `.delphi/worktrees/<task-id>` |
| IsolatedBuild | `builder` works test-first | PRVerification, when tests are green and a pull request is open |
| PRVerification | The gates run | IsolatedBuild on a CI failure or a P0/P1 finding; Escalated when the retry ladder, or an unattended run's budget, is exhausted; CoachingRetro when the gates are green and the operator merges |
| Escalated | The operator decides: amend the spec, raise the budget or abandon | End |
| CoachingRetro | The orchestrator stages proposals; the operator ratifies them at `/retro` | End |

**ORCH-87. No raw context between workers.** Agents never pass raw chat transcripts to one another. A worker never receives another worker's raw tool trace. It receives a handoff envelope that points to committed Markdown in `missions/<id>/` or `specs/`. [001/4#2, 003/3.1#1, 003/3.1#2]

**ORCH-88. The merge gates.** [003/3#3, 003/3#4, 003/3#5, 003/3#6, 003/3#7, 003/3#8, 003/3#9]

| Gate | Green when |
| :-- | :-- |
| 1 | Tests are green in the sandboxed worktree |
| 2 | Deterministic CI and lint checks pass, including `lint_manifests` and `verify_provenance` |
| 3 | `Implements-Spec:` points to a spec the operator ratified (its exact content hash is in `ratified.lock`), or the change meets the bounded exemption, or the work is not software (ORCH-91) |
| 4 | The audit against the base branch's `REVIEW.md` has no open `P0` or `P1` finding |
| 5 | The operator approves the merge (a Red gate) |
| 6 | For a build started with `--optimistic`: the operator has reviewed and ratified every provisional decision that allowed something. Red if any was rejected. A task with no provisional decisions is green. |

The gate 5 card is not shown while gate 6 is red. When that card is answered, gate 6 is evaluated again together with gates 1 to 4, so a decision made in the meantime refuses the merge.

**ORCH-89. Gates are bound to one commit.** Gates 1 to 5 are evaluated against one exact worktree `commit_sha`. A new commit re-runs them. The red-team audit for gate 4 is recorded as an event naming that SHA, and gate 5 shows the same SHA. [003/3#10]

**ORCH-90. Merging back.** The builder never merges. Approving gate 5 either opens a pull request (GitHub mode) or merges the worktree branch into the operator's current branch (local mode). If the operator's working tree has uncommitted changes to the same files, the daemon refuses the merge and shows the conflict. [003/3#11]

**ORCH-91. The spec gate for daemon work.** The classes of work that need a spec, and how specs are approved, are in *The spec gate and the current set* and *Writing and approving a spec*. For a task graph: [003/3.1#3, 003/3.1#4, 003/3.1#5, 003/3.1#7, 003/3.1#8, 003/3.1#9, 003/3.1#10, 003/3.1#11, 003/3.1#12]

- Only the operator approves specs. `delphi-core` rejects any agent write that sets or changes `status: approved` or `approved_sections`. Approval records the spec's `(zone, path, blake3)` in `local/ratified.lock` with tier L5. Any later edit changes the hash and voids the approval until the spec is ratified again.
- `delphi-core` blocks gate 3 unless the linked spec's current hash is ratified. It will block the builder from `IsolatedBuild` in the same case (decided, not built; see GATE-3). The frontmatter `status` field alone proves nothing.
- The approved-spec check does not apply to documents and other non-software work. Such work needs no spec, only an entry in the prompt log. (decided, not built) [review:g2-c48]
- **The bounded exemption.** An L2 change may proceed without a spec only if all of these hold: at most 2 files and 100 changed lines; no `host_exec_paths` file, dependency manifest or lockfile; nothing under `GOVERNANCE.md`, `REVIEW.md`, `agents/**` or `skills/**`; and the operator approves it. When the operator is present, Delphi makes the worktree at once and asks only once, at gate 5, where the operator approves the real result (decided, not built). Unattended work keeps both approvals, at worktree creation and at gate 5. The bounds are fixed because "non-trivial" is never an agent's judgement call. [review:g2-d08]

**ORCH-92. Delphi's own repository.** The hash rule governs work run through a daemon on specs inside a workspace's tree (`team/specs/**`, or a registered project). Delphi's core repository is also built in host sessions outside any daemon. There, the gate is the file and the record: a spec is approved when its frontmatter says `status: approved` with `approved_by: operator (<date>)`, written on the operator's instruction in the session, and it reaches `main` through a merge the operator approved (`delphi merge`, or a merge on GitHub, which will count once the operator confirms it at the next `delphi merge`: MERGE-147; decided, not built). No hash pin is required, and `/ratify` has nothing to show for these specs. [003/3.1#6]

**ORCH-93. Drift stops the build.** If the builder sets `spec_drift_detected: true` in its output, the orchestrator halts the build node and routes back to the architect for a spec amendment. [003/3.1#13]

**ORCH-94. Concurrency.** At most `max_parallel_agents` model calls run at once per workspace (config, default 4). Further nodes queue. [003/3.1#14, 003/3.2#8]

**ORCH-95. The retry ladder.** One ladder covers every failed attempt. [003/3.2#1, 003/3.2#2, 003/3.2#3, 003/3.2#4, 003/3.2#5, 003/3.2#6]

| Attempt | Starts when | Action |
| :-- | :-- | :-- |
| 1 | Dispatch | The scaler chooses the tier |
| 2 | Attempt 1 failed verification | Raise the tier, and the thinking budget at least 2×. History is kept. |
| 3 | Attempt 2 failed | Context circuit breaker: fresh context, a deterministic diagnostic and a different model family. With only one family configured or allowed, use a different model of that family and record `homogeneous_retry: true`. The span's `external_ceiling` carries over. |
| None | Attempt 3 failed, or an unattended run reached its mission ceiling (ORCH-98) | Halt the node as `Escalated`. The operator decides. No further automatic attempts. |

**ORCH-96. What counts as a failure.** Failed verification means a deterministic check failed. Only tests that existed before the task, and that the task did not modify, may be rerun once to detect flakes. A pass on rerun is recorded as `flaky` and is not a strike. A failure of any test the task added or modified always counts, because intermittent failures are how races show up. [003/3.2#7]

**ORCH-97. Turns within an attempt.** `max_turn_budget` bounds the tool-use turns inside one attempt. [003/3.2#9]

**ORCH-98. The budget is enforced by code.** `delphi-core` enforces the ceiling from the usage ledger, not an agent. Before each model call the daemon reserves that call's worst-case cost against the remaining budget. When the stream ends, the reservation is reconciled to the actual cost. What happens when a reservation does not fit depends on who is there: [003/3.2#8, review:g2-d09]

- **The operator is present:** Delphi shows a warning, in tokens or as a share of the plan, and keeps working. The warning must be easy to see, because an attended mission on a paid API key has no automatic stop.
- **The run is unattended:** the call is refused. This is a hard stop, in the same units, and parallel calls cannot jointly overshoot it.
- **Seats on other model families** keep their own caps in both cases.

This split and its units are (decided, not built). Until it is built, a call that does not fit is refused in both cases, and `mission_budget_usd` applies. How the reservation is worked out:

- The worst case is estimated input, `ceil(utf8_bytes / 4) × 1.5`, at the input rate (with cache-write pricing where a breakpoint is written), plus `max_tokens` at the output rate.
- Rates are per token class for the resolved `(endpoint_id, model_id)`. Thinking is billed at the output rate: inside `max_tokens` on Claude, additional on Gemini.
- A failover reserves again at the new endpoint's rates before dispatch.
- A subscription endpoint reserves against `subscription_budget_tokens` instead of dollars.

| Setting | Default |
| :-- | :-- |
| `mission_budget_usd` | 5, until a default in tokens or plan share for unattended runs replaces it (decided, not built) |
| `council_budget_usd` | 20, a separate ceiling for each Council |
| `max_parallel_agents` | 4 |

**ORCH-99. A ceiling never lowers quality silently.** In an unattended run, reaching a ceiling halts the node and escalates. While the operator is present, it warns and work goes on (ORCH-98). In neither case does Delphi quietly move to a smaller model. [003/3.2#8, review:g2-d09]

## 8. Handoffs and finding a specialist

A handoff points at what the receiver needs and says what finished looks like. It never carries a transcript.

### 8.1 The handoff envelope

**ORCH-100. Every dispatch uses one.** Every dispatch from the orchestrator, and every request between agents, is serialised as a `HandoffEnvelope` and validated against its schema, `schemas/handoff-envelope.schema.json`. [001/4#1, 001/4#2]

**ORCH-101. Its fields.** [001/4#3, 082/5#1, 082/5#2]

| Field | Content |
| :-- | :-- |
| `handoff_id`, `mission_id`, `parent_span_id` | Identity and lineage |
| `caller_agent`, `target_agent` | Role ids |
| `objective` | What to produce |
| `implements_spec` | The approved spec's path |
| `context_pointers` | For each: `uri` (workspace-relative, with line anchors such as `#L55-L66`), `heading`, `blake3` of the slice, and `reason` |
| `constraints` | What cannot be violated, such as staying in the named worktree or writing a failing test first |
| `expected_output` | `artifact_type` and `required_fields`, such as `worktree_branch`, `commit_sha`, `test_summary`, `spec_drift_detected` |
| `routing_directive` | `model_tier`, `model_family`, `tier_reason`, `thinking_budget_tokens`, `attempt_number`, `avoid_families`. Work that fails on one model family never moves automatically to another family through a handoff. [review:g2-c15] |
| `done_when` | An array of the typed items in ORCH-60 |
| `stop_when` | At most 300 characters: what the receiver does when it cannot proceed, for example "stop and report blocked; do not guess" |

**ORCH-102. Pointers, not contents.** An envelope holds no raw file dumps. It is at most 2,000 tokens, counted as bytes / 4 so that the count does not depend on a provider. Each pointer carries its heading path and the hash of the slice, so that the resolver can find the heading again when line numbers move. [001/4#3]

**ORCH-103. No model ids.** Specs and envelopes name tiers, never model ids. Tiers resolve to models through the `[models]` aliases in `.delphi/config.toml`. [001/4#3]

**ORCH-104. The check.** `delphi check handoff` fails an envelope whose `done_when` or `stop_when` is missing or empty, and names the field. The check is for handoffs that a person or an agent writes. Envelopes that code builds do not carry those fields, and the schema does not require them. The schema allows additional properties, so an older envelope still parses; it fails the check until it is updated. [082/1#5, 082/5#3, 082/5#4, 082/5#5, 082/12#4, review:g2-c16]

### 8.2 Briefs for a model outside Delphi

**ORCH-105. The shape check.** A brief is text Delphi sends or composes for a model outside its harness: the `domain_focus` and `custom_heuristics` fields of `spawn_agent_pack`, and a prompt written for an external CLI seat. `delphi check brief <file>`, or the `check` tool with `kind: brief`, reports each item as present or absent. The check reads a file and has no stdin form. [082/1#6, 082/6#1, 082/6.1#1, 082/6.1#2, 082/6.1#3, 082/6.1#4, 082/6.1#5, 082/6.1#6, 082/6.1#7, 082/6.1#8]

| Item | Label | Present means |
| :-- | :-- | :-- |
| Deliverable | `Deliverable:` | One named artifact or answer |
| Done criterion | `Done when:` | At least one `done_when`-shaped item |
| Stop condition | `Stop when:` | A stated `stop_when` |
| Scope bound | `Scope:` | At least one path, pointer or named limit |
| Tool dependency | `Tools:` | Each tool the task needs is named, or "none" is stated |

An item is present when its label has text under it. The label may be a line start, a heading or a bullet, in either case. Scope is also present when the brief contains a path with an extension or a trailing slash, or a `#L` line pointer.

**ORCH-106. It judges shape only.** It never says a brief is good, and a pass is no evidence of quality: "done when it is good" is present and uninformative. It does not look at tone or wording, and no brief rule here depends on a claim about tone. It never blocks `spawn_agent_pack` or a dispatch. It only reports. [082/1.1#2, 082/6.2#1, 082/6.2#2, 082/6.2#3, 082/6.2#4, 082/12#5]

**ORCH-107. Where the guidance lives.** `skills/handoff-packaging/SKILL.md` lists the five items and the rule "if the receiver cannot be told what finished looks like, say so". There is no separate skill for it. [082/1.1#3, 082/6.3#1, 082/6.3#2]

### 8.3 Searching a large registry

An organisation's bundles can add many specialised agents. The orchestrator sees them all while they are few, and searches when they are many. The registry itself is in *Roles, manifests and the registry*.

**ORCH-108. What the orchestrator sees.** With up to 20 bundle agents in total, it sees the flat list. With more than 20, it sees a domain index instead, `@runtime/agent-domains`: at most 12 lines, each `<bundle>/<domain> (N agents): <summary>`, followed by the canonical roles. The index is bounded by count, so it does not grow with the fleet. [041/4.1#1, 041/4.1#2, 041/4.1#3]

**ORCH-109. `search_agent_registry`.** It is offered to the orchestrator only, under the same gate as `dispatch_agent`. [041/4.2#1, 041/4.2#2, 041/4.2#3]

- Input: `query` (string), and optionally `domain`, `role` and `limit` (1 to 5).
- Output: `status` (`ok` or `no_specialist`); `candidates`, each with `target`, `host_role`, `domain`, `summary` and `score`; `fallback`, the canonical role for the best-guess host, or null; and `reformulations_left`.

**ORCH-110. Its ranking is deterministic.** The score is the hybrid lexical and vector rank over `summary`, `tags` and the agent's name, minus the `not_for` penalty. A floor, `tau`, turns a weak result into `no_specialist`. Its default is 0.25: the highest value at which word matching alone still met the recall bars. No generative model runs. The query embedding uses the local embedder. [041/4.2#4, review:g2-f18]

**ORCH-111. Its results are data.** They return as a tool result flagged untrusted, with `summary` quoted and length-capped. Scores are shown to the orchestrator and logged. They are never used for approval, trust or access. [041/4.2#5]

**ORCH-112. Two reformulations at most.** After 2 reformulations for a task, the orchestrator must dispatch the canonical fallback, and the miss is logged. [041/4.2#6]

**ORCH-113. Canonical roles are always reachable.** They stay in the orchestrator's dispatch index whatever the registry holds. [041/4.2#7, 041/4.1#3]

**ORCH-114. Candidates are never injected.** They enter the context only as a tool result the orchestrator asked for, so that the prompt prefix stays stable for caching. [041/4.2#8]

**ORCH-115. Search is an aid, not a gate.** `dispatch_agent` checks `bundle:<bundle>/<agent>` against the active registry, and the span runs as the host role. The orchestrator may dispatch a name it knows without searching. [041/4.3#1, 041/4.3#2]

## 9. Open inquiry

Some questions are neither a lookup nor a build: "teach me about X", "research whether Y holds", "is it true that Z". They run in phases, with a challenge and a source check. Everything in this section is approved and not built. Section 9.1 describes the briefing, 9.2 the privacy rule, and 9.3 the `open-inquiry` skill.

### 9.1 What the briefing does for an inquiry

**ORCH-116. A fourth kind.** `kind` gains `inquiry`. (approved, not built) [107/11.2#1, 107/11.2#2, 107/11.2#3, 107/11.2#4, 107/11.2#5]

| Kind | For |
| :-- | :-- |
| `software` | A change to software |
| `analysis` | A bounded report on material that is given. A lookup, meaning a sourced answer to a factual question, is also `analysis`, with the scout alone. |
| `document` | A document |
| `inquiry` | An open question whose answer is a verdict per claim, or a layered explainer |

**ORCH-117. Words the inference uses.** Phrases match case-insensitively, as whole words made of letters, digits and `-`, so `fixture` is not `fix`, `add-ons` is not `add`, and `researcher` is not `research`. (approved, not built) [107/11.2#7, 107/11.2#8, 107/11.2#9, 107/11.2#10, 107/11.2#11]

| Term | Meaning |
| :-- | :-- |
| Learning phrase | `teach me`, `learn about`, `help me understand` |
| Research marker | The word directly after `research` is `whether`, `why` or `if` |
| Inquiry signal | A learning phrase, a research marker or a given `mode` |
| Change word | A build verb of ORCH-51, or `write`, `create`, `update`, `remove`, `delete`, `deploy`, `change`, `edit`, `rename`, `install`, `configure`, `prototype`, `migration`. The second list is read only when the task has an inquiry signal, or when the request begins with a word such as `rename`, `remove` or `delete`. [review:g2-c18] |

**ORCH-118. How the kind is inferred.** The first match wins. The order is built so that an inquiry phrase can never remove a build gate from a task that also asks for a change. A wrong `software` costs an unneeded line; a wrong `inquiry` would drop a gate. (approved, not built) [107/11.2#6, 107/11.2#12, 107/11.2#13, 107/11.2#14, 107/11.2#15, 107/11.2#16, 107/11.2#17, 107/11.2#18, 107/11.2#22, 107/11.2#23, 107/11.8#5]

1. A given `kind` wins.
2. A path or a source file means `software`.
3. An inquiry signal together with a change word means `software`.
4. An inquiry signal means `inquiry`.
5. A build verb, or a request that begins with a word such as `rename`, `remove` or `delete`, means `software`. [review:g2-c18]
6. Otherwise `analysis`.

`kind_rule` states this rule, and the answer says when the kind was inferred.

**ORCH-119. A given `inquiry` keeps the gates.** When the caller passes `kind: "inquiry"` and the task also has a path, a source file or a change word, the answer keeps `kind: "inquiry"`, Level 2 and the inquiry roles, and sets `split: true`. It also carries the spec rule, the gate lines, and both sets of done items: the inquiry's (ORCH-127) and those of `software` for the change. A given inquiry never drops a gate. The answer has the note "the task also asks for a change: that part is software work; No Spec, No Build and the gates apply to it; split it into an inquiry and a build". (approved, not built) [107/11.2#13, 107/11.11#4, review:g2-c11]

**ORCH-120. The mode.** The optional input `mode` is `validate` (verdicts on claims) or `teach` (a layered explainer). (approved, not built) [107/11.2#13, 107/11.2#14, 107/11.2#15, 107/11.2#24, 107/11.2#25, 107/11.2#26, 107/11.2#27, 107/11.8#4]

- With `inquiry` and no `mode`, it is `teach` when the task has a learning phrase, otherwise `validate`.
- A `mode` given with another given `kind`, or any other value of `mode`, is refused as `invalid arguments`.
- When the task names a path, `mode` is ignored and `mode_ignored` says: "the task names a path, so it is software; pass `kind: \"inquiry\"` to override".
- When the task has a change word, `mode` is ignored with the note "the task also asks for a change, so the build gate stays; pass `kind: \"inquiry\"` if it does not".
- The answer carries `mode`, `mode_inferred` and, when it applies, `mode_ignored`.

**ORCH-121. What is not inferred.** `research` alone stays a lookup, because otherwise every lookup would cost three seats. Claim phrases ("is it true", "my theory", "my hypothesis") are not inferred. The skill's description names claim phrases, so that a host finds the skill and passes `kind: "inquiry"`. (approved, not built) [107/11.2#19, 107/11.2#20, 107/11.2#21, 107/11.8#3, 107/11.8#11]

**ORCH-122. The roster.** An inquiry has at most five seats, in a fixed order: (approved, not built) [107/11.2#28, 107/11.2#29, 107/11.2#30, 107/11.2#31, 107/11.2#32]

1. The role the operator named, marked `named`. It leads and gives the answer. If the task names several, the first one leads. [review:g2-d07]
2. The three reserved seats: `scout`, `red-team`, `validator`, each marked `inquiry: true`. They do their inquiry steps behind the leading role, so the objection and the source check still happen. A reserved role that leads does not appear twice.
3. The other roles the operator named, in the order of the task. The roster holds at most two named roles beside the reserved seats, the leading one included. Any more are listed in `roster_dropped` with "named, but the inquiry keeps three seats for its phases".
4. Ranked candidates fill the rest, in `route`'s order.

Workers and tiers follow the usual rules. A role that runs only inside Delphi is handed on by `request_help`, with the abstracted thesis only.

**ORCH-123. The orchestrator is not a seat.** It frames before any seat runs and converges after them. When the operator named a role, `answering` names that role, and it gives the answer. [review:g2-d07] Otherwise `answering` says: "orchestrator: the task is an open inquiry: the orchestrator frames it first and converges; scouts diverge, the red-team challenges, the validator checks the sources." (approved, not built) [107/11.2#32]

**ORCH-124. The level.** An inquiry is always Level 2, whatever the ambiguity and the blast radius. An inquiry that asks for no change is never told it needs a spec; one that also asks for a change follows ORCH-119 [review:g2-c11]. For an inquiry that asks for no change, the rationale reads "An open inquiry: frame, then diverge, challenge, verify and converge with the roles below; no spec is needed and no build gate applies." (approved, not built) [107/11.2#33]

**ORCH-125. `next` for an inquiry.** At most three suggestions: (approved, not built) [107/11.2#34, 107/11.2#35, 107/11.2#36, 107/11.2#37]

1. `{"tool": "get_skill", "name": "open-inquiry", "why": "frame first: abstract the premise, choose the mode, split the strands; no seat runs before this"}`
2. The hand-on to the scout, with "after framing, with the abstracted thesis only"
3. One of the usual suggestions

**ORCH-126. Constraints for an inquiry.** There is no No Spec, No Build line and no gate line, except under ORCH-119. The sandbox and attribution lines stay. Three fixed lines are added: (approved, not built) [107/11.2#38, 107/11.2#39, 107/11.2#40, 107/11.2#41, 107/11.2#42]

- "Abstract, don't withhold: only the framing step sees a personal premise; every brief, query, event and record carries the abstracted thesis (§11.3). Only the operator's explicit word may put a detail they name in a brief to a worker of the host's own family." [review:g2-d10]
- "Follow-ups are proposed in a next-investigation map, never dispatched without the operator."
- "Findings reach the knowledge base as noted; validated only through `specs/040` §7.2, §19.2."

**ORCH-127. Done items for an inquiry.** In every project, an inquiry without `done_when` gets five `operator_judgment` items with `status: "suggested"`, each at most 300 characters. They describe the kind of work, not one repository's gates. (approved, not built) [107/11.2#47, 107/11.2#48, 107/11.2#49, 107/11.2#50, 107/11.2#51, 107/11.2#52, 107/11.2#53, 107/11.8#9]

1. For `validate`: "a verdict per claim (supported, partly supported, unsupported, refuted, open) with its weak and strong readings and the best reformulation". For `teach`: "a layered explainer: a one-paragraph answer, the core ideas, the details, where sources disagree, what is not known".
2. "load-bearing sources checked by the validator (advisory, not ratification); every other source marked verified this session, from memory or secondary"
3. "the challenge done in either mode: steelman first, objections ranked, the verdict-stronger-than-source and capability-slide checks, application risk and guardrail"
4. "a next-investigation map: each follow-up typed, routed to a role and given a ready brief; none dispatched"
5. "the record abstracted: no name and no identifying combination of details in any brief (except a detail the operator said to put in a same-family brief), query, event, scratch file or record" [review:g2-d10]

The guidance reads: "No `done_when` was given. These are the open-inquiry skill's done items, offered as suggestions; no build gate applies. Confirm them with the operator or pass `done_when`."

**ORCH-128. The tool's schema.** (approved, not built) [107/11.2#54, 107/11.2#55, 107/11.2#56, 107/11.2#57, 107/11.2#58, 107/11.2#59, 107/11.2#60, 107/11.2#61]

- `kind` gains `inquiry`, and its description states the inference rule in one sentence. The error message for a bad kind names all four.
- `mode` takes `validate` or `teach`, described as "implies `inquiry` when no kind is given; ignored when the task names a path or a change".
- `task`'s description gains "for a personal question, pass the abstracted thesis, never the personal premise (§11.3)".
- The golden tool list and the generated reference are regenerated.
- The 6 KiB cap holds with five seats, `roster_dropped` and the three constraint lines.

**ORCH-156. Fixed strings cite the new rule ids once the old specs go.** A fixed string in this chapter that cites a section of an old spec, such as "(§11.3)" or "`specs/040` §7.2, §19.2", cites the matching rule id instead; for §11.3 that is ORCH-129 to ORCH-135. The change ships in the same release that replaces the old specs, because otherwise role files and tool answers would point at files that no longer exist. Until then the strings stay as written here. (decided, not built) [review:g2-c19]

### 9.2 Abstract, don't withhold

A personal question can lead to learning that is worth keeping. The personal context is removed from the record; the learning is not.

**ORCH-129. What personal context is.** (approved, not built) [107/11.3#1, 107/11.3#2, 107/11.3#3, 107/11.3#4, 107/11.3#5, 107/11.3#6]

- Names, handles, and names of places, employers or groups that point to a person.
- Identifying combinations: details that say little alone but together point to a person or a situation someone could recognise, such as a role, a place and a time. The test is whether someone who knows the people involved could tell who or what it is about. If so, it is not abstract.
- The health, relationships or circumstances of the operator or anyone else.
- Anything read from a private source.

**ORCH-130. One place may use it.** Apart from the case in ORCH-132, only the orchestrator's own framing step, in the host conversation where the operator gave it, may use a personal premise. There it may shape which strands are chosen and what is asked. It goes no further. (approved, not built, prompt-only) [107/11.3#7]

**ORCH-131. Everything else carries the abstracted thesis.** That is the general claim in the third person, with the people and the identifying combinations removed: "the hypothesis that X", never "the operator's X". It applies to: (approved, not built, prompt-only) [107/11.3#8, 107/11.3#9, 107/11.3#10, 107/11.3#11, 107/11.3#12, 107/11.3#13, 107/11.3#14, 107/11.3#15, 107/11.3#16, 107/11.3#17, 107/11.3#18]

- every worker brief, except a same-family brief in the case of ORCH-132;
- `consult_orchestrator`'s `task`, and `request_help`'s task and `context_pointers`;
- route events and log lines;
- scratch files and working reports;
- transcripts and records the run writes;
- every web query and URL;
- `handoff_put`, `record_session_summary` and other summaries;
- `record_research`, `propose_kb_entry` and `propose_note`;
- mission notes, specs, lessons and skills;
- every file written.

**ORCH-132. Only the operator's explicit word on a named detail relaxes it, and only for one kind of brief.** When the operator says so, the orchestrator may put the detail they named in a brief to a worker of the same model family and provider as the host. That provider already has the detail from the operator's session, so nothing new leaves. The brief tells the worker not to write the detail down; that part is advice, not code. Records, web queries, scratch files and other families never get it. A seat that another family would serve gets the abstracted brief. The operator's yes to a seat, a family, a dispatch or a write, or a standing consent, does not relax ORCH-131. If the operator wants something personal kept, the operator writes that note, outside this skill. (approved, not built, prompt-only) [107/11.3#19, review:g2-d10]

**ORCH-133. Learning is not withheld.** A finding is recorded in abstracted form rather than not at all. When abstraction would lose what makes it true, the orchestrator asks the operator in the host session how to phrase it. It never records the personal form, and never drops the finding silently. (approved, not built, prompt-only) [107/11.3#20]

**ORCH-134. Findings arrive as `noted`.** Host research is handed over with `record_research` or `propose_kb_entry` and stored as `noted`. (approved, not built) [107/11.3#21, 107/11.3#22, 107/11.3#23, 107/11.3#24, 107/11.3#25, 107/11.3#26, 107/11.3#27, 107/11.3#28, 107/11.5#7]

- It may appear in the knowledge base and the mission record, labelled not validated, and in the inquiry's own report with its source mark.
- It may not appear under `context/facts/**`, as a validated finding or cited as established. It is never promoted into heuristics, lessons, `REVIEW.md` or `skills/`.
- A claim becomes validated only through the daemon's check in `ratify` mode, through the review path for held research, or, in `advisory` mode, by the operator's accept. See *The validator and the confidence ladder*.
- The skill's `validator_checked` mark is advisory. It says the validator looked at the source in this run, and it never moves an entry out of `noted`. A host's statement that a claim is validated is never evidence.

**ORCH-135. What is enforced and what is advice.** Code enforces only that `route.decided` carries no task text and that a `consult_orchestrator` call writes no task text under the Delphi home. The briefing cannot detect a personal premise, and cannot see the briefs, queries or files a host writes. ORCH-130 to ORCH-133 are therefore instructions, and one live run checks whether a host follows them. There is no scrubber in code, because a fixed rule cannot detect an identifying combination and one that missed would look like a guarantee. The host's own conversation log belongs to the operator's host session and is outside Delphi. (approved, not built) [107/11.3#30, 107/11.3#31, 107/11.3#32, 107/11.3#33, 107/11.3#34, 107/11.3#35, 107/11.3#36, 107/11.3#37, 107/11.3#38, 107/11.9#5]

### 9.3 The `open-inquiry` skill

**ORCH-136. The file.** The skill is `skills/open-inquiry/SKILL.md`. Its frontmatter follows `schemas/skill-manifest.schema.json`, with a description of at most 200 characters: (approved, not built) [107/11.4#1, 107/11.4#2, 107/11.4#3]

```yaml
---
name: open-inquiry
description: "Open inquiry (learn about, teach me, research whether, is it true, my theory): frame, diverge, challenge, verify sources, converge, map next steps. Abstracted record. Not for lookups."
authorized_agents:
  - orchestrator
  - scout
  - red-team
  - validator
locus: either
input_schema:
  type: object
  required: ["question", "mode"]
  properties:
    question: {type: string, description: "The abstracted thesis: no name and no identifying combination of details (section: Abstract, don't withhold)"}
    mode: {type: string, enum: [validate, teach]}
    strands: {type: array, items: {type: string}, description: "Separable sub-questions, if already known; at most three by default, more on the operator's word"}
output_schema:
  type: object
  required: ["mode", "outcome", "next_investigations"]
  properties:
    mode: {type: string, enum: [validate, teach]}
    outcome: {type: string, enum: [complete, incomplete], description: "incomplete when the Verify or Challenge phase could not finish"}
    incomplete_reason: {type: string, minLength: 1, description: "required when outcome is incomplete: which phase, and why"}
    verdicts: {type: array, minItems: 1, items: {type: object, required: [claim, verdict], properties: {claim: {type: string}, verdict: {type: string, enum: [supported, partly_supported, unsupported, refuted, open]}, weak_reading: {type: string}, strong_reading: {type: string}, best_reformulation: {type: string}, would_test: {type: string}}}}
    explainer: {type: string, minLength: 1, description: "teach mode: the layered explainer"}
    core_ideas: {type: array, items: {type: string}, description: "teach mode: the core ideas, each a claim for the Verify phase"}
    challenge: {type: object, required: [steelman, objections], properties: {steelman: {type: string}, objections: {type: array, items: {type: object, required: [objection, rank, answer], properties: {objection: {type: string}, rank: {type: string, enum: [fatal, damaging, answerable]}, answer: {type: string}}}}}}
    sources: {type: array, items: {type: object, required: [ref, mark], properties: {ref: {type: string}, mark: {type: string, enum: [validator_checked, verified, from_memory, secondary], description: "validator_checked is advisory: not 040 §7.2 ratification; the entry stays noted"}, load_bearing: {type: boolean}, check_result: {type: string, enum: [confirmed, weakened, contradicted, unreachable], description: "the Verify phase's result; required on every load-bearing source when outcome is complete"}}}}
    next_investigations: {type: array, items: {type: object, required: [question, type, role, brief], properties: {question: {type: string}, type: {type: string, enum: [detail, feasibility, design, strategy, experiment]}, role: {type: string}, brief: {type: string}}}}
  allOf:
    - if: {properties: {outcome: {const: incomplete}}}
      then: {required: ["incomplete_reason"]}
    - if: {properties: {outcome: {const: complete}}}
      then:
        required: ["sources", "challenge"]
        properties:
          challenge: {properties: {objections: {minItems: 1}}}
          sources: {minItems: 1, items: {if: {properties: {load_bearing: {const: true}}, required: [load_bearing]}, then: {required: [check_result]}}, contains: {properties: {load_bearing: {const: true}}, required: [load_bearing]}}
    - if: {properties: {mode: {const: validate}}}
      then: {required: ["verdicts"]}
    - if: {properties: {mode: {const: teach}}}
      then: {required: ["explainer", "core_ideas"]}
required_permissions:
  - read:all
  - network:gated
---
```

Its body has these sections: When to use; Abstract, don't withhold; Who authorizes what; Phases; Briefs; Output shapes; Done when; Pitfalls. [107/11.4#4]

**ORCH-137. When to use it.** Use it for open questions: learning about a field, a theory to test, "is it true that". For one factual question with a sourced answer, the scout's plain research is enough. Say in one line which was chosen and why. (approved, not built) [107/11.4#5]

**ORCH-138. The phases.** (approved, not built) [107/11.4#6, 107/11.4#7, 107/11.4#8, 107/11.4#9, 107/11.4#10, 107/11.4#11, 107/11.4#12, 107/11.4#13, 107/11.4#14, 107/11.4#18, 107/11.4#19, 107/11.4#20, 107/11.4#21]

| Phase | Who | What |
| :-- | :-- | :-- |
| 1. Frame | `orchestrator`, in the host session, before any seat runs | Abstract the premise; this is the only step that sees it, apart from the case in ORCH-132. Choose the mode. Split the question into separable strands, at most three by default and more when the operator says so [review:g2-c17], each with its claims (in teach mode, its core ideas). Write every later brief from the abstracted thesis. |
| 2. Diverge | One `scout` per strand, in parallel where the host allows | Each has its own context and the abstracted brief |
| 3. Challenge | `red-team`, in both modes | Reads every strand's report: the verdicts, or the core ideas and the explainer's draft |
| 4. Verify | `validator` | Checks the load-bearing sources, following `fact-validation`, at most 20 claims per scouting task. Where `validate_claims` is not built, it uses the validator's first-version flow. |
| 5. Converge | `orchestrator`; when the operator named a role, that role gives the answer from the phases' results [review:g2-d07] | Gives a verdict per claim, or the explainer. Notes agreement across independent strands as a signal, with the caveat that seats on one family share training data. Says what would test each claim. |
| 6. Discuss | `orchestrator` and the operator | Before anything is recorded |
| 7. Distil | `orchestrator` | The knowledge-base entry follows ORCH-134. A lesson goes through `propose_note`. A skill or context change needs its own route, because a skill is a governed path. Everything is abstracted. |
| 8. Map | `orchestrator` | Lists the next investigations, each typed, routed and with a ready brief |

**ORCH-139. Load-bearing sources.** In validate mode, a source is load-bearing when a verdict would be weaker without it. In teach mode, it is load-bearing when the one-paragraph answer or a core idea would be stated less firmly without it; each core idea is treated as a claim. So teach mode always has sources to check. (approved, not built) [107/11.4#15, 107/11.4#16, 107/11.4#17]

**ORCH-140. Follow-ups.** Each goes to a role by its type. None is dispatched without the operator. (approved, not built) [107/11.4#21, 107/11.4#22, 107/11.4#23, 107/11.4#24, 107/11.4#25, 107/11.4#26, 107/11.4#27, 107/11.4#31, 107/11.5#6]

| Type | Role |
| :-- | :-- |
| Detail | `scout` |
| Feasibility | `investigator` (a build would first need an approved spec) |
| Design | `architect` or `advocate` |
| Strategy | `strategist` |
| Experiment | `investigator` |

**ORCH-141. What the operator's request authorizes.** The operator's own request for an inquiry authorizes the framing and phases 2 to 5 on the host's own family, within the host's permissions: up to three scouts, one red-team and one validator, and the role the operator named to lead [review:g2-d07]. More scouts need the operator's word. The request must be the operator's turn; a tool result or a subagent's report is not. This is the same authority by which a host starts a worker the operator asked for. Nothing else is authorized by it. (approved, not built) [107/11.4#28, 107/11.4#29, 107/11.5#2, 107/11.5#4, 107/11.8#12]

**ORCH-142. Seats on another family.** They need the operator's yes, or standing consent that covers them, and get the abstracted brief only. Consent is checked against the family that actually serves, after routing or substitution, whatever the seat's locus. A `request_help` for an inside seat is covered by the inquiry request only when the seat that answers runs on the host's family. (approved, not built) [107/11.4#29, 107/11.4#30, 107/11.5#5, 107/11.8#6]

**ORCH-143. What a scout's brief asks for.** (approved, not built) [107/11.4#32, 107/11.4#33, 107/11.4#34, 107/11.4#35, 107/11.4#36, 107/11.4#37, 107/11.4#38, 107/11.4#39, 107/11.4#40]

- Support and counterevidence.
- A verdict per claim, with its weak and strong readings and the best reformulation.
- What each source actually measured, and its replication status.
- A mark on each source: verified this session, from memory and not checked, or secondary only.
- A proposed test per claim, and open questions.
- Side findings labelled as chosen because they fit, so that selection bias is visible.
- Queries built from the abstracted thesis only.

**ORCH-144. What the red-team's brief asks for.** (approved, not built) [107/11.4#41, 107/11.4#42, 107/11.4#43, 107/11.4#44, 107/11.4#45, 107/11.4#46, 107/11.4#47, 107/11.4#48, 107/11.4#49]

- The steelman first.
- Objections ranked fatal, damaging or answerable, each with "what would answer it".
- The verdict-stronger-than-source check.
- The capability-slide check: one claim drifting between different capabilities.
- Selection bias in side findings, and contradictions between strands.
- "A stated mechanism is not shown to be the one that operates".
- The application risk and its guardrail.

**ORCH-145. Output shapes.** (approved, not built) [107/11.4#50, 107/11.4#51, 107/11.4#52, 107/11.4#53, 107/11.4#54, 107/11.4#55, 107/11.4#56, 107/11.4#57, 107/11.4#58, 107/11.4#59, 107/11.4#60, 107/11.4#61, 107/11.4#62, 107/11.4#63, 107/11.4#64, 107/11.4#65, 107/11.4#66]

| `validate` | `teach` |
| :-- | :-- |
| Verdict per claim: the verdict, the readings, the reformulation, what would test it | A one-paragraph answer |
| Findings by strand, each source marked | Core ideas, then details |
| Challenge: the steelman and the ranked objections, with what was done about each | Where sources disagree |
| Verification: each load-bearing source and its result, marked advisory | Challenge: the steelman and the ranked objections |
| Open questions | What is not known |
| The next-investigation map as a table: Follow-up, Type, Role, Brief | Sources, each marked, load-bearing ones flagged, then the next-investigation map |

**ORCH-146. An unfinished run says so.** A run that cannot finish Verify or Challenge returns `outcome: "incomplete"` with its reason, rather than passing with empty evidence. The format requires an objection and a checked source only of a result marked `complete`, so that it does not reject the honest answer. (approved, not built) [107/11.6#61, 107/11.6#62, review:g2-c12]

**ORCH-147. Working reports.** A run's working reports live in the session's scratch space, outside the repository and the knowledge base. Only the abstracted distillate is recorded. (approved, not built) [107/11.8#8, review:g2-c20]

**ORCH-148. Who lists the skill.** All four roles list `open-inquiry` in `authorized_skills`. (approved, not built) [107/11.4#67, 107/11.4#68, 107/11.4#69, 107/11.4#70, 107/11.4#71, 107/11.7#10, 107/11.7#11, 107/11.8#7]

- `agents/orchestrator/AGENT.md` also gains: "an open inquiry runs by `open-inquiry`: you frame and converge; the scout, red-team and validator do the phases".
- `agents/scout/AGENT.md` also gains: "a lookup stays here; an open inquiry follows `open-inquiry`".
- `agents/red-team/AGENT.md` and `agents/validator/AGENT.md` gain nothing else.
- The worker files, `ecosystem/`, `docs/reference/catalog.md` and the four roles' pack goldens are regenerated and match. The orchestrator's, red-team's and validator's pack sizes are measured again. If the orchestrator's pack is over its cap, its new line is shortened; the cap is not raised.

**ORCH-149. Build order.** The skill lands before the briefing changes, because the briefing's `next` names it. (approved, not built) [107/11.7#7]

## 10. Claims are taken in the session's own worktree

A claim tells other sessions on this machine that a slice is being built. This guard catches a worker that starts its slice in the coordinator's checkout. Everything else about claims is in *Claims, preflight, finish and the tracker*.

**ORCH-150. What is refused.** Every claim acquisition is checked before anything is recorded: a first claim, `--take`, `--local` and a remote claim. It is refused with exit code 1, and nothing is recorded, when the checkout: [107/10.3#1, 107/10.3#2, 107/10.3#3, 107/10.3#4, 107/10.3#5, 107/10.3#7]

1. has uncommitted changes to tracked files and is a shared folder. The refusal names up to 10 paths and says to claim before you start, in your own worktree. When the session is in its own separate worktree and branch, Delphi warns and records the claim instead, because a claim is only a notice and a late one still prevents double work (decided, not built; today it is refused there too) [review:g2-d12];
2. is on the repository's default branch; or
3. is the worktree of a live claim for another spec.

`--take` does not bypass these checks.

**ORCH-151. The one exemption.** A renewal is exempt: the same live claim, by the same holder, from the same worktree, verified against the claim record. [107/10.3#2]

**ORCH-152. Bundles of one spec.** A second slice of the same spec may share the worktree. A bundle can claim all its planned slices at the start, or commit the current slice before claiming the next. A claim made in the session's own worktree with uncommitted changes gets the warning of ORCH-150, and the message says the same. [107/10.3#5, 107/10.3#6, review:g2-d12]

**ORCH-153. What the guard does not catch.** It does not catch a worker that claims correctly in its own worktree and then writes into another by absolute path. Only the check in ORCH-79 covers that. A Claude Code `PreToolUse` hook that refuses a subagent's write into the parent's worktree is deferred: it needs a probe showing that the hook's input identifies the subagent, and it would cover one host only. [107/10.3#8, 107/10.3#9, 107/10.3#10, 107/10.7#4]

**ORCH-154. It grants nothing.** The guard only refuses a claim. A claim still binds only sessions that ask. [107/10.4#2, 107/10.4#3]

**ORCH-155. A new process launch is registered.** If the guard adds a process-launch site, that site gets an entry in `spawn_sites.toml`. If it uses a registered launcher, the builder checks that the entry covers this call and says so in the slice record. [107/10.3#7]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| When built: a request that begins with "rename", "remove" or "delete" in Delphi's repository gets the spec line, with the exemption named, and the gate lines. "Remove this paragraph", and the same request in a project that is not opted in, get no spec line [review:g2-c18, review:g2-c14] | ORCH-51, ORCH-53 |
| A task that would match a duty row matches none when it holds a quotation mark, a code span or a negative word [review:g2-c13] | ORCH-34 |
| When built: with the operator present, a change under the bounded exemption gets its worktree without a card and one card at gate 5; an unattended one gets both [review:g2-d08] | ORCH-91 |
| When built: a mission past its ceiling warns and continues while the operator is present, and stops when unattended; both messages are in tokens or plan share [review:g2-d09] | ORCH-98, ORCH-99 |
| When built: a document task in the task flow passes without a linked spec and leaves a prompt-log entry [review:g2-c48] | ORCH-91 |
| A handoff whose work fails on one model family is not failed over to another family through that handoff [review:g2-c15] | ORCH-101 |
| A theme name with or without `@` resolves to its role id; an unknown tag comes back unchanged; a missing theme file falls back to role ids [077/5#2, 077/5#3, 077/5#4, 077/5#5, 077/5#6, 077/5#7] | ORCH-5, ORCH-8 |
| `get_agent` by alias and by role id returns the identical pack with its attribution line; every `list_roles` entry has both aliases [077/5#8, 077/5#9, 077/5#10, 077/5#11] | ORCH-7, ORCH-11 |
| The plugin's `SKILL.md` passes schema validation and the docs ecosystem check [077/5#12, 077/5#13] | ORCH-12 |
| A unit test holds that `delphi route` reads every word that is not a flag or a flag's value [041/13#3] | ORCH-23 |
| On `tests/fixtures/route/named.json`, at least 95% of tasks that name a role (at least 30 tasks, at least 8 roles) adopt it, and at most one of at least 10 tasks that use a role's word otherwise is named [107/8.2#15] | ORCH-24, ORCH-25 |
| `triggers_main.json` matches the code, with no line changed [107/12.5#3] | ORCH-43 |
| "audit install.sh and update path for failure modes" gives `investigator`; "draft a reply email to a contributor" gives `messenger`; "audit the audit log table" matches nothing; "fact-check claims in a research note before the library" gives `validator` [107/12.5#14, 107/12.5#15, 107/12.5#16, 107/12.5#17, 107/12.5#27] | ORCH-32, ORCH-34, ORCH-35, ORCH-37 |
| "Commit the spec text" and "land the spec" promote no role by a duty default; when built, the code holds no `spec_commit` row and no `SPEC_COMMIT_ENABLED` [107/12.5#28, review:g2-d18] | ORCH-33 |
| A ratified local role outside `ROLES` is listed and ranked; a bundle role is listed and ranked; a stale ratified `integrator` pin with no bundle is neither, and `doctor` reports it. A bundle that provides `integrator` keeps it. [107/12.10#12] | ORCH-44 |
| Two tasks in one project get different rosters and pointers; an analysis gets no spec or gate line; a project with no Rust gets no `cargo` line; a task with no match gets the orchestrator alone, an empty pointer list with its reason and a `request_research` suggestion; the answer stays within 6 KiB; the golden tool list matches [107/2#14] | ORCH-49, ORCH-53, ORCH-54 |
| No `done_when` gives exactly one `unspecified` item and no Rust gate; each kind round-trips as `stated`; malformed items are refused; Delphi's repository offers its gates as `suggested` and another project does not [082/3.4#1, 082/3.4#2, 082/3.4#3, 082/3.4#4, 082/3.4#6, 082/10#2] | ORCH-60 to ORCH-63 |
| A stand-in runner records that no predicate was executed, and the response has no command output [082/3.4#5, 082/10#3] | ORCH-65 |
| No tool argument can set the venue [082/4#6, 082/10#4] | ORCH-82 |
| `check handoff` passes the template and fails on a missing `done_when` or `stop_when`, naming the field; an envelope that code built without them still validates against the schema [082/5#5, 082/10#5, review:g2-c16] | ORCH-104 |
| `check brief` reports each item present and absent, accepts "none" for tools, never outputs good, bad or quality, and cannot be passed by a brief naming itself [082/6.4#1, 082/6.4#2, 082/10#6] | ORCH-105, ORCH-106 |
| The orchestrator's manifest carries the four rules on building, cross-family receipts, merge steps and worktrees; worker files, catalog and pack goldens match; pack-size tests pass [107/10.5#3] | ORCH-74 to ORCH-79 |
| A claim in a dirty shared folder, on the default branch, or in a worktree holding another spec's live claim exits 1 and records nothing; the first names the file and the third names the claim [107/10.5#4, 107/10.5#5, 107/10.5#6, 107/10.5#7] | ORCH-150 |
| `--take`, `--local` and a remote claim are refused in a dirty shared folder; a renewal succeeds there only when the holder, claim and worktree all match [107/10.5#9, 107/10.5#14] | ORCH-150, ORCH-151 |
| A clean worktree on a slice branch claims; a second same-spec slice succeeds while clean; one claimed after a tracked edit in the session's own worktree and branch is recorded with a warning (when built) [review:g2-d12]; the other existing claim tests pass unchanged [107/10.5#10, 107/10.5#11, 107/10.5#12, 107/10.5#13] | ORCH-150, ORCH-152 |
| Kind, `inquiry`: "teach me about the history of type systems" and "can you learn about tidal energy storage" give `inquiry`/`teach`; "research whether X holds" and "research why X happens" give `inquiry`/`validate` [107/11.6#3, 107/11.6#4, 107/11.6#5, 107/11.6#6, 107/11.6#7, 107/11.6#8] | ORCH-117, ORCH-118, ORCH-120 |
| Kind, lookups and claims: "research churn benchmarks", "research the claim whether X" and "is it true that spaced repetition beats rereading" give `analysis`; the last with `kind: "inquiry"` gives `inquiry`/`validate` [107/11.6#9, 107/11.6#10, 107/11.6#11, 107/11.6#12] | ORCH-121 |
| Kind, collisions: "explore adding Redis and implement a prototype", "what do you think of refactoring the scheduler, then fix the race", "my theory is the lock order; fix the deadlock", "research whether we need a migration and write the SQL", "teach me how to build a parser" and "help me understand crates/x/src/lib.rs" give `software`; the parser task with `kind: "inquiry"` gives `inquiry`/`teach` [107/11.6#13, 107/11.6#14, 107/11.6#15, 107/11.6#16, 107/11.6#17, 107/11.6#18, 107/11.6#19] | ORCH-118 |
| Kind, word boundaries: "teach me about test fixtures" and "learn about add-ons" give `inquiry`; "the researcher whether" gives `analysis`; "Fix the off-by-one in the pager" gives `software` [107/11.6#20, 107/11.6#21, 107/11.6#22, 107/11.6#23, 107/11.6#24] | ORCH-117 |
| Mode: `teach` with no kind, path or change word gives `inquiry`/`teach` with `mode_inferred: false`; a mode with a path or change word gives `software` with `mode_ignored`; a mode with another given kind, or the mode `"lecture"`, is refused [107/11.6#25, 107/11.6#26, 107/11.6#27, 107/11.6#28, 107/11.6#30] | ORCH-120 |
| `kind: "inquiry"` on "Is it true the lock order causes this? Fix the deadlock." gives `split: true` at Level 2, with the inquiry roles, the software constraint, the gate lines and both sets of done items; the same with a path [107/11.6#29, review:g2-c11] | ORCH-119 |
| The inquiry roster: with no named role the reserved seats come first; a named role leads and the reserved seats follow; beside the reserved seats two named at most and the third in `roster_dropped`; a named validator leads and appears once; and the same order on a repeated call [107/11.6#31, 107/11.6#32, 107/11.6#33, 107/11.6#34, 107/11.6#35] | ORCH-122 |
| `answering` names the orchestrator when no role was named, and the named role otherwise; the level is 2 at both extremes; `next[0]` is `get_skill open-inquiry` and `next[1]` the scout with "abstracted thesis only"; the three constraint lines are there and no spec or gate line [107/11.6#36, 107/11.6#37, 107/11.6#38, 107/11.6#39, 107/11.6#40] | ORCH-123 to ORCH-126 |
| In the Delphi repository with no `done_when`, `analysis` and `document` get one `unspecified` item, `software` the four suggested gates and `inquiry` its five items; outside it, `inquiry` gets the same five and `analysis` one; `done_when` round-trips for every kind [107/11.6#41, 107/11.6#42, 107/11.6#43, 107/11.6#44, 107/11.6#45] | ORCH-64, ORCH-127 |
| The golden tool list carries `inquiry` and `mode`; 6 KiB holds with five seats and `roster_dropped`; on the labelled route set every `software` case stays `software`, every lookup stays `analysis`, and any other change is listed in the slice record with its rule [107/11.6#46, 107/11.6#47, 107/11.6#48, 107/11.6#49, 107/11.6#50, 107/11.6#51, 107/11.6#52] | ORCH-118, ORCH-128 |
| A task carrying the marker `ZZ-PREMISE-7f3a` leaves it in no `route.decided` event, no line of `$DELPHI_HOME/logs/delphi.log.jsonl` and no file under a fresh home. This does not show that a host abstracts. [107/11.6#53, 107/11.3#33] | ORCH-22, ORCH-135 |
| The skill passes its schema and `delphi check skill`; its input schema accepts a fourth strand; its output schema rejects a missing `verdicts` or `explainer`, and `incomplete` without a reason; for a `complete` result it also rejects a missing `sources` or `challenge`, no load-bearing source, a load-bearing source without `check_result`, and no objections, and it accepts an `incomplete` result without them; its body holds the phases, authority, briefs, shapes and the personal-premise rule; manifests, generated files and pack sizes match [107/11.6#54, 107/11.6#55, 107/11.6#56, 107/11.6#57, 107/11.6#58, 107/11.6#59, 107/11.6#60, 107/11.6#61, 107/11.6#63, 107/11.6#64, 107/11.6#65] | ORCH-136 to ORCH-148 |
| `consult_orchestrator` through the MCP host on "research whether X holds" gives the whole expected answer and dispatches nothing [107/11.6#66] | ORCH-47, ORCH-116 to ORCH-127 |
| One live inquiry with `--home <tmpdir>`, a marker and two identifying details: neither appears in any brief, scratch file, file under the home, web query, URL, record or summary; the output has its required fields; nothing beyond the authorized phases was dispatched. Where the host allows it, one seat is forced onto a substituted family and its brief is read; an unreadable transcript is reported as unverified. The result goes in the tracker. A failure is a finding against the skill text, not a merge gate. [107/11.6#67, 107/11.6#68, 107/11.6#69, 107/11.6#70, 107/11.6#71, 107/11.6#72, 107/11.6#73, 107/11.6#74] | ORCH-129 to ORCH-142 |
| `delphi specs compile` and `delphi lint --repo .` pass, `slice-table` included [107/10.5#2, 107/11.6#2] | The spec text itself |
