---
id: spec-107-a-briefing-behind-the-orchestrator-mention-one-call-that-reads-the-task
title: "107: A briefing behind the orchestrator mention: one call that reads the task, and a model when the question needs one"
author: architect
timestamp: 2026-11-13T00:00:00Z
status: approved   # by the operator, 2026-11-13, in a host session ("approve all your plans and suggestions and go"). The approval was given to the plan this spec carries out (workstream 3: route the orchestrator mention to `request_help`, make `consult_orchestrator` read the task, fix the skill text) BEFORE this text was written; the operator has not read the text. Section 8 (2026-11-16) is an amendment written from the operator's words of that day; it takes effect when the operator merges its pull request.
approved_by: "operator (2026-11-13, in advance, on the plan; amendment 107-A2 (§10): operator (2026-12-12, PR #1153, \"approve and merge 1153\"))"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from the code on main (8592bb09) and one live call of `consult_orchestrator`
source_mission: 2026-11-13-host-experience
tags: [spec, hosts, mcp, orchestrator, routing, mentions]
---

# Spec 107: A briefing behind the orchestrator mention

> **Status: approved in advance, 2026-11-13** (see the frontmatter).
> **Amendment 107-A1 (§9, 2026-12-05) is approved** by the operator ("fix the 107 wording"): the worker name follows spec 106.
> **Amends:** [`specs/072`](072-host-cognitive-parity-and-external-orchestration.md) §4.1 (`consult_orchestrator`) and [`specs/077`](077-host-mention-routing-and-themed-alias-resolution.md) §3.1 and §3.4.2 (what `@delphi` does; the template it names does not exist and is withdrawn in favour of [`specs/105`](105-session-hooks-for-hosts-a-brief-at-start-mention-routing-at-the-prompt-and-a-marker-at-the-end.md)'s hook). **Reads** [`specs/082`](082-orchestrator-outside-delegation-contracts.md) §3 and [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §8.

---

## 1. Scope and objectives

| # | Observation (code on `main`, 2026-11-13) |
| :-- | :-- |
| E-1 | `consult_orchestrator` checks the task's length and otherwise ignores it. Its level comes from two enums, its pointers are `AGENTS.md`, `specs/` and the first three specs in listing order, and its constraints name this repository's Rust gates for every project. A report with no code was told to convene five roles and run `cargo test`. |
| E-2 | Neither shipped skill mentions `consult_orchestrator`; 077 routes `@delphi` to it. |
| E-3 | An orchestrator working in a host must make five calls (`specs_status`, `route`, `search_project`, `search_memory`, `delphi_roster`) to learn what one call could tell it. |
| E-4 | A model answers as the orchestrator only through `request_help`, which the skill presents as help for when work leaves the host's expertise. |

Objective: the orchestrator mention produces, in one call, a briefing that is about the task, and the host is told plainly when to ask Delphi's own orchestrator (a model, on the operator's Delphi tokens) and when to carry on as the orchestrator itself.

Under 098 the orchestrator's work in a host is done by the host's model with the orchestrator's pack. This spec does not move it inside. It gives that model what it needs.

### 1.1 Non-goals

- `consult_orchestrator` stays deterministic: no model, no daemon needed, nothing dispatched, nothing recorded beyond the route decision event that exists.
- No new tool.

### 1.2 Simpler alternative considered

*Send every orchestrator mention to `request_help`.* Rejected as the default: it needs the daemon, spends the operator's Delphi tokens and waits up to a minute for a question the host can usually answer with the pack and a briefing. Kept as the named escalation (§3).

---

## 2. B1: `consult_orchestrator` reads the task

The answer keeps its present keys (so a host that reads them still works) and changes how they are filled:

1. **`suggested_roster`** comes from the same ranking `route` uses over the task text (`route_any`), not from the level alone: the candidates at or above the adopt threshold, at most five, each with `role`, `why` (the manifest's one-line purpose), `locus`, `confidence` and `worker` (the worker subagent name of [`specs/106`](106-compact-packs-and-role-subagents-a-charter-excerpt-a-hash-check-and-a-worker-file-for-every-role.md) when the role has one). When no candidate reaches the threshold the roster is the orchestrator alone and says so.
2. **`trigger`** is `route`'s (`none`, `panel`, `council`, `red_team`), with the same advisory note.
3. **`recommended_escalation`** keeps its four levels, with two corrections: a task whose words name no software change (no build verb, no path, and the caller passed `kind: "analysis"` or `"document"`, a new optional enum with `"software"` as the default) is never above Level 2 and never told it needs a spec; and Level 4 is offered only when `trigger` is `council` or `panel` or the caller passed `blast_radius: "system-wide"` for software.
4. **`context_pointers`** are the best matches for the task from the project's specs, plans, context and research (the ranking `search_project` uses), at most six, each with its path, line and status for a spec. `AGENTS.md` is listed only if it exists in the project. With no project, the list is empty and says why.
5. **`memory`**: up to three pointers from the orchestrator's memory and the promoted summaries for the task (the ranking `search_memory` uses), each labelled with its `source_type`.
6. **`constraints`** are built from what is true of the project: the No Spec, No Build line only for `kind: "software"`; the gate line names commands only when the caller passed them in `done_when` or the project's own instruction file names them (a gate is never invented); the attribution line stays.
7. **`definition_of_done`** is unchanged (082 §3).
8. **`families`**: when the daemon is running, the usable families other than the host's and whether a foreign seat needs the operator's yes (104 R4); when it is not, `unknown: the daemon is not running`.
9. **`next`**: at most three fixed-form suggestions chosen by rule from the above, each naming a tool and why. Examples: `request_help` when the roster has two or more roles within 0.05 confidence of each other, or the task asks who or how; `council_open` when `trigger` is `panel`; `request_research` when no context pointer scored above the floor.
10. The whole answer is at most **6 KiB**. Everything taken from project files or memory is marked `untrusted_data: true`, as `route` does.

The inputs `ambiguity` and `blast_radius` stay optional. Every existing argument is accepted.

**Tests.** Two different tasks in one project get different rosters and pointers. An analysis task gets no spec constraint and no gate line. A project with no Rust gets no `cargo` line. A task with no match gets the orchestrator alone, an empty pointer list with its reason, and a `request_research` suggestion. The 6 KiB cap holds on this repository's 110 specs. The golden tool list is regenerated.

## 3. B2: what the orchestrator mention does

1. The `delphi` skill and the hook line of 105 §4 say the same thing: on `@delphi` or the orchestrator's alias, call `consult_orchestrator` with the task (one call), adopt the orchestrator's pack if not held, and print its display line.
2. They also say when to ask Delphi's own orchestrator instead: call `request_help` when the briefing's `next` names it, when the operator asks for "Delphi's view" or a second opinion on the plan, or when the host is unsure which role should do the work. The answer is advice, signed by who answered.
3. `request_help`'s description is reworded to say this (it is the orchestrator, run by Delphi, answering a question about who and how, as well as help when work leaves the host's expertise).
4. 077 §3.4.2's `templates/CLAUDE.md.tpl` is withdrawn: the hook carries the routing, and `--print-claude-md` prints the same two sentences for an operator without hooks.
5. `delphi_roster`'s body and description name the orchestrator's display name from the theme, not a fixed name.

## 4. Slices (one per pull request)

| Slice | Content | Hours |
| :-- | :-- | --: |
| B0 | this spec, the 072 and 077 amendments | 2 |
| B1 | the briefing | 8-10 |
| B2 | skill, hook line, `request_help` wording, `--print-claude-md`, the roster's themed name | 3-4 |

## 5. Authority and trust

- The briefing is advice built from files by fixed rules. It dispatches nothing and its `next` starts nothing.
- Pointers and memory previews are other people's words: they are marked untrusted and carried as pointers with short previews, never as instructions.
- `request_help` is unchanged in what it may do (read-only, L0 ceiling).

## 6. Not verified

- The thresholds in §2 item 9 (0.05, the floor) are first values. B1 records how often each suggestion fires on the route evaluation set (`route_any`'s 20 cases).
- Recorded by B1 (2026-11-13; `route_any::tests::how_often_each_briefing_suggestion_fires_on_the_labeled_set` holds the figures): the set has **40** cases, not 20. With no project (so `request_research`, which needs a project's pointers, is not counted) and the default adopt threshold 0.55: `request_help` fires on 1 case, `council_open` on 1, `request_council` on 0; the roster is one role on 20 cases and the orchestrator alone on 20. The 0.05 tie rule fired on none: no case had two roles at the threshold (confidence already discounts a close rival), so the one `request_help` came from a task that asks who or how. The floor B1 uses: a context pointer passes when its best line or its path holds one of the task's search words.

## 7. Amendments from review (2026-11-13)

A red-team review on 2026-11-13 (one critic, the author's own model family, so `homogeneous`; checked against the code) found the defects below. Each amendment **supersedes** the text above where they differ. The review ran after the advance approval; the operator has not read these either.

| # | Finding | Amendment |
| :-- | :-- | :-- |
| A1 | 105 §4 said the orchestrator mention means `get_agent`; this spec says `consult_orchestrator` first. | This spec's order stands; 105 was amended to match. |
| A2 | With `kind` defaulting to `software`, a caller that leaves it out still gets the spec and gate lines for a report. | When `kind` is left out it is inferred by a fixed rule: `software` when the task has a build verb from a fixed list (build, implement, fix, refactor, add, write code, patch, migrate) or names a path or file with a source extension; otherwise `analysis`. The answer says which was used and that it was inferred. |

## 8. Amendment (operator, 2026-11-16): a role the operator names answers, and the orchestrator hands work on

The operator's words, in a host session on 2026-11-16: "i've seen many instances when working in a claude host where i ask for a strategist review but get to orchestrator replying instead. i don't have any issue with the orchestrator taking simple tasks but the point of the exercise is to bring different expertise contexts to tasks, and the orchestrator needs to understand how to delegate", and, after an audit of the code was shown with eight ranked fixes: "execute on the changes above" (fixes 1 to 3). The operator approves this section by merging the pull request that adds it. It **amends** §2 items 1 and 9, §3 items 1 and 2, the research reflex of [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §7, and [`specs/105`](105-session-hooks-for-hosts-a-brief-at-start-mention-routing-at-the-prompt-and-a-marker-at-the-end.md) §4 and its budget rule (A4).

### 8.1 Found (audit of `main` at 78dab113, 2026-11-16)

| # | Finding |
| :-- | :-- |
| F-1 | A role named in words ("get a strategist review", "ask the red team") is no selection. The prompt hook reads only `@word`; the ranking gives a named role no weight, so a named role is adopted only when its words happen to score. (The audit's figures for five such prompts, confidence 0.23 to 0.43, were taken through `delphi route --home <dir>`, which read the home's path as part of the task and dropped the first word; `specs/041` §13 item 1 fixes that. They are not relied on here. On the shipped roles, "strategist review" alone scores 0.66.) |
| F-2 | With nothing adopted the roster is the orchestrator alone (§2 item 1), and the skill and the hook line said "carry on as the orchestrator". Even with a roster, `next` named no way to hand the role the work. On the labeled set of 40 the orchestrator was alone on 20. |
| F-3 | The orchestrator's manifest had no rule for a host: when to answer itself, that a named role answers, and that a role's worker gives it its own context. |

### 8.2 B3: a named role is chosen by a fixed rule

1. **The rule** (`named_role.rs`, one copy, used by `route`, the briefing and the hook). A role is *named* in a task when, outside fenced and inline code, a name of the role appears in one of these frames, case-insensitive, `'s` ignored:
   - after a verb of asking, optionally with an article (`the`, `a`, `an`, `our`, `my`, `your`): `ask`, `have`, `get`, `let`, `want`, `need`, `consult`, `involve`, `summon`, `invite`, `ping`;
   - after `in` and one of `bring`, `loop`, `call`, `pull` (`bring in the red team`), or after `to` and one of `hand`, `send`, `pass`, `give`, `route`, `delegate`, `assign`, `forward`, `escalate`, `take`, `talk`, `speak` with at most two words between (`hand this to the writer`, `pass the draft to the writer`), or after `with` and one of `check`, `consult`, `pair` (`check with the architect`);
   - after `as the` or `as our`, or after `as`, `as a` or `as an` that follows `act`, `answer`, `respond`, `reply`, `speak` or `think`;
   - after `from`, with an article or none, when one of the three words before `from` is a review word (below) or `opinion`, `word` or `help` (`a second opinion from the architect`);
   - before a review word: `review`, `reviews`, `pass`, `take`, `view`, `views`, `opinion`, `perspective`, `critique`, `lens`, `read`, `look`, `eyes`, `input`, `feedback`, `assessment`, `analysis`, `verdict`, `sign-off`, `signoff`, `hat` (`a strategist review`, `the architect's view`);
   - as the first words of the task, followed by `,` or `:` (`Strategist, look at this`);
   - as an `@` mention, resolved as 105 §4 item 1 resolves one.
2. **Names** are the role's ID, the ID with its hyphen as a space or removed (`red team`, `redteam`), and the active theme's display name. `delphi` in words is not a name (it is the product's name, and the `@delphi` mention keeps its meaning). The orchestrator named in words is not counted: the orchestrator is the default already.
3. At most three roles, in the order they are first named. A word that is no servable role names nothing.
4. **In `route` and the briefing**, a named canonical role is moved to the top of the candidates with `adopt: true` and `named: true` (added when the ranking left it out, with its confidence as the ranking gave it or 0). Its `confidence` and `score` are unchanged: a name chooses the role, it does not fake a score. The roster (§2 item 1) puts named roles first and marks them `named`. This supersedes, for a named role only, the rule of `route_any` that only the ranking chooses a role: the task text is still the only input, and choosing a role still authorizes nothing.
5. **In the hook** (amends 105 §4): a role named in words gets one line, conditional because words can be ambiguous ("the builder pattern"): `The operator's prompt names <display line> (role <id>) in words. If they mean Delphi's <id>, the <id> answers, not the orchestrator: hand it the work (the <worker> subagent for its own context, or get_agent with role "<id>" ... for a short answer) and print its display line before what it writes.` `<worker>` is spec 106's worker name for the role (§4 item 1 as amended by 106 §13; `delphi:<id>` in Claude Code, for example `delphi:scout`, and `delphi-<id>-worker` on the other hosts); the calling host decides how the worker starts (107-A1). Nothing of the prompt is echoed. A role both mentioned with `@` and named in words gets the `@` line only.
6. **Budget** (amends 105 §2 and A4): a prompt with no `@` first runs the rule over the canonical role IDs in memory; only when one is named does the hook open the workspace's packs, as it does for an `@`. A prompt that names no role still opens no workspace file beyond the config and its counter. A themed name in words without an `@` is therefore recognized by `route` and the briefing, which read the theme anyway, and not by the hook.
7. **Measured** by a second labeled set, `tests/fixtures/route/named.json`: tasks that name a role in words (at least 30, at least 8 roles, the five of F-1 among them) and tasks that use a role's word for something else (at least 10: code, a pattern, a person). Bar: at least 95% of the first named and at most one of the second. The author wrote both lists, so the bar shows the rule does what it says, not that it covers how operators write; the hook's conditional wording is the counterweight for what it gets wrong.
8. **Research goes to the scout by default** (operator, 2026-11-16, while this amendment was being built: "please add \"research\" to the trigger words — I'd like it to dispatch the scout for research tasks by default when delphi is present", then: "i still want the scout to act in the host if called from the host, i'd just like any instance of a prompt asking for research to involve the scout acting in the host environment as a subagent"). The trigger table of `route_any` gains a last row, `research`, matched by the word `research` and its forms (`researching`, `researched`). When the trigger is `research` and the task names no role, the scout is moved to the top as a named role is, with `adopt: true` and `research_default: true` (not `named`); a role the task names wins and the scout is not promoted. A higher row (`council`, `red_team`, `panel`) still wins the trigger, and then the default does not apply. The scout does the research in the host, either as its worker subagent (by spec 106's name, for example `delphi:scout` in Claude Code) or by the host's agent adopting its pack (the operator, 2026-11-16: "it can be as a subagent or as the primary agent loading the scout role"); the briefing's hand-on names both. The hook (item 5) prints, for a prompt that asks for research and names no role, by `@` or in words: `The operator's prompt asks for research and names no role. By default <display line> (role scout) takes research when Delphi is present: unless the request is not research, use it here, as the <worker> subagent or by adopting its pack with get_agent ..., and print its display line before what it writes.` (the same in-memory check: the trigger table is fixed words; `<worker>` as in item 5). The skill's description triggers on a request for research, and the research reflex of 098 §7 (`host_guidance::REFLEX`) gains a first rule: research that names no other role goes to the Scout in the host by default, as its worker subagent or with its pack adopted; the "not explicit" rule keeps its one offer of `request_research`. The word alone triggers it ("rename the research module" too): the default is advice, and the hook's line leaves the host to judge.

### 8.3 B3 (continued): the orchestrator hands the work on

1. **`next`** (amends §2 item 9): when the roster is not the orchestrator alone, the first suggestion hands the top role the work: `{"tool": "get_agent", "role": <id>, "worker": <worker name> or null, "why": ...}`, where the worker name is spec 106's worker name for the role (§4 item 1 as amended by 106 §13; `delphi:<id>` in Claude Code, for example `delphi:scout`, and `delphi-<id>-worker` on the other hosts) and the calling host decides how the worker starts (107-A1), where `why` says to start the worker for its own context (a review, a second opinion, a long task) or to adopt the pack with `get_agent` for a short answer, and that the role answers under its own display line. For a role that runs only inside Delphi (no worker), the suggestion is `request_help` with `suggested_target` set to it. When a role was named, `why` says the operator named it, and the tie rule's `request_help` is not added. At most three suggestions still.
2. **The routing sentences** (`host_guidance::ROUTING`, amends §3 items 1 and 2) become: the first, as before, then: *When the briefing's roster names a role other than the orchestrator, hand that role the work, as `next` says, and let it answer under its own display line; answer as the orchestrator yourself only when the roster is the orchestrator alone, or for triage, a lookup or a status question.* The second is unchanged. The skill, the hook's orchestrator line and `--print-claude-md` say them word for word, as before.
3. **The skill** says, for a specialist: when the operator names a role, by `@` or in words, that role answers, not the orchestrator; its description triggers on a role asked for in words as well as on a mention.
4. **The orchestrator's manifest** gains a section, *Delegating*, for inside and outside: do it yourself only for triage, a lookup, a status question or a task no role's purpose covers; a role the operator names does the work; give a role its own context (a dispatch inside; its worker on a host) for a review, a second opinion or a long task; choose the tier by the work (`dynamic-model-scaling`: fast, workhorse, frontier), said in tokens; never paraphrase a specialist's answer as your own or sign yours as theirs; say in one line who is answering and why that role. Its role-creep counterweight names answering in a role's place. The fixture of 106 §11 G1 and the full-pack golden of 106 §3 item 1 are regenerated for this change, which is meant to alter both.

### 8.4 Measured when built (2026-11-16)

- The second labeled set (31 tasks that name a role, 11 roles; 12 that use a role's word otherwise): 31 of 31 adopt the named role; 1 of 12 is named wrongly, `get the validator to pass on the new fixtures` (the ask frame cannot tell a person from a check). The first draft of the rule allowed one word between a hand-on verb and `to` and missed `pass the draft to the writer`; it now allows two.
- The labeled set of §6 (40 tasks): no task names a role, so the roster is unchanged (one role on 20, the orchestrator alone on 20); the hand-on suggestion (`get_agent`) fires on the 20 with a role, `request_help` on 1, `council_open` on 1.
- `strategist review` alone, on the shipped roles with no bundle agents, already scores 0.66 confidence; the audit's 0.31 was measured in a workspace whose registry differs. A name leads whatever the score.

### 8.5 Slices

| Slice | Content | Hours |
| :-- | :-- | --: |
| B3 | §8.2 and §8.3: the rule, the research default, `route` and the briefing, the hook, the second labeled set, `next`, the routing passage, the skill, the orchestrator's manifest | 6-9 |
| B5 | §8.7: `answering`, the tier per seat and `tier_note`, the operator's verbs in the skill | 2 |

§8.2 and §8.3 are one slice: they change the same files (the briefing, the skill, the hook) and neither is useful alone. It goes in one pull request with this section (the same-spec trial of `AGENTS.md`), each its own commit and tracker row.

### 8.6 Authority and not verified

- A name chooses which role's advice the host is pointed at. It dispatches nothing, raises no score, and grants nothing; `request_help` stays read-only at L0. A name in untrusted text that reaches the task can point at a role, which is no more than the operator could do by typing it.
- Not verified: how operators phrase a request (the lists are the author's), whether a host model follows the conditional hook line, and the frames in languages other than English. The audit's fixes 4 to 8 (the role map and `advocate`'s constant score, an honest `request_help`, tiers and models shown on hosts, routing feedback, operator verbs) are not part of this amendment.

### 8.7 B5: who answers, at what tier, and the operator's verbs

The audit's fixes 6 (in part) and 8, which the operator asked for with the rest ("try to get all 8 fixes done locally before opening a PR").

1. **`answering`**: the briefing adds one line, who answers and why: the role the operator named; the scout for research; the best fit, with its confidence; or the orchestrator, because no role reached the threshold and none was named.
2. **Tier per seat**: each roster seat carries `tier` and `tier_reason` by a fixed rule: the role manifest's `default_tier` (`fast`, `workhorse`, `frontier`; `workhorse` when absent), one step up for `ambiguity: high`, `blast_radius: system-wide` or a `council` or `red_team` trigger, one step down for `ambiguity: low` with `blast_radius: isolated` and no trigger, never outside the three. The briefing's `tier_note` names the tiers on the hosts that fix their names (Claude Code `haiku`, `sonnet`, `opus` or `fable`; agy `flash`, `pro`) and says a tier is a share of tokens, never money. The tier is advice: the host chooses its model, and Delphi records nothing about it.
3. **The operator's verbs** (the skill): "`@<role>` again" asks the same role afresh in its worker; "dissent from `@<role>`" (or "argue against the strategist") starts another role, or the same role's worker on another model, told to find where the first answer is wrong, with `ask_family` for another family where Delphi has one; "use a stronger model" starts the worker a tier up. Before a specialist answers, the host says in one line who answers, why that role, and the model it runs on as the host reports it (the display line itself is unchanged, 087 §5.3).
4. Not verified: whether a host model follows the verbs, and whether the tier rule's steps are the right size; the eval of fix 7 (a correction count) is the place to learn it.

## 9. Amendment 107-A1 (operator, 2026-12-05): the worker name follows spec 106

The operator's words, on 2026-12-05: "fix the 107 wording". That approves this amendment; the spec keeps its status and its original `approved_by`.

**Why.** §8.2 items 5 and 8 and §8.3 item 1 spelled the worker literally (`<id>-worker`, `scout-worker`), while §2 item 1 defines the briefing's `worker` field as [`specs/106`](106-compact-packs-and-role-subagents-a-charter-excerpt-a-hash-check-and-a-worker-file-for-every-role.md)'s worker name. Spec 106's amendment 106-A6 (§13, slice G8) renamed the Claude Code worker to `delphi:<role>` and moved the seats to `<role>-seat`; Copilot, Antigravity and Codex keep `delphi-<role>-worker`. The code takes the name from `mcp_hosts::worker_agent_name`.

**The change.** Wording only; no behaviour of this spec changes. Wherever this spec names a role's worker, it means spec 106's worker name for that role on the calling host, for example `delphi:scout` in Claude Code, and never a spelling of its own. The calling host decides how the worker starts. §8.2 items 5 and 8 and §8.3 item 1 are reworded to say so; when spec 106 renames a worker again, this spec follows without an amendment.

## 10. Amendment 107-A2 (operator, 2026-12-12): the orchestrator dispatches, checks receipts, merges by the steps, and keeps builders in their own worktrees

**Status: approved** by the operator on 2026-12-12 (PR #1153), in their words: "approve and merge 1153". It is approved as written, so each OD in §10.7 takes its recommendation. It was approved after the cross-family read recorded in §10.8 (openai gpt-6.2-sol via Copilot, a strategist seat asked red-team questions, NO-P0). Drafted by an architect agent on 2026-12-12 at the operator's request. It adds to §8.3 item 4 (the manifest's *Delegating* section). It also amends one row of `specs/135` §4.2, for slice A2-G1 only.

The operator's words, 2026-12-12, verbatim: "make the changes you suggest to the orchestration role and follow your recommendation for red team. include both changes before the 0.7.3 release".

### 10.1 Problem (seen in one coordinating host session, 2026-12-12)

1. The orchestrator diagnosed a bug and started a branch to fix it itself. It stopped only when the operator asked "shouldn't you be dispatching a builder thread?".
2. It did not compare `family_served` with the host family, so a same-family read could have counted as cross-family.
3. It ran `delphi merge` without `delphi merge queue` first, and with a `--repo` flag `merge` does not take. Both were refused harmlessly.
4. A builder subagent briefed to create its own worktree edited the orchestrator's worktree instead. Nothing caught it until unexpected files showed in the orchestrator's `git diff`.

### 10.2 The change: the manifest (A2-M1)

`agents/orchestrator/AGENT.md` §2 item 11 gains four rules, said for inside and outside:

1. **You do not build.** Never edit code, specs, skills, manifests or docs yourself. Diagnose only as far as a brief needs, then dispatch: the builder for code, the architect for a spec or amendment, the writer for docs.
   - Exceptions: your mission notes and handoff records, and the approval lines `specs/135` §20.3 reserves to the session holding the operator's words.
2. **A cross-family read counts only on its receipt.** It counts when the answer's `family_served` differs from its `host_family` and `cross_family` is `true`. It is a red-team read only with `seat: red-team` (`specs/153` §12).
   - Show any answer that has `family_substituted` or `cross_family: false`/`null` to the operator with that fact first. Never count a strategist seat as red-team; that is the operator's ruling to make.
3. **Merges follow the steps.** Only on the operator's own words for that merge:
   - `delphi forge preflight <PR>`;
   - then `delphi merge queue <PR>`;
   - then `delphi merge <PR> --operator-said "<their words, verbatim>"`, run from the repository's checkout.
   - Check a command's flags with `delphi help <command>`; never guess them. Stop at the first refusal and report it.
4. **Each worker in its own worktree.** Every builder or writer you dispatch works in its own worktree, branched from `origin/main`.
   - **Host isolation is required where the host has it.** In Claude Code, dispatch with the Agent tool's `isolation: "worktree"`. A path given in the brief is not enough: a subagent was seen working inside the parent session's worktree. That was seen once and not probed, and a later report cannot undo a write.
   - **Before its first edit**, the worker reports its `git rev-parse --show-toplevel`, and you check that it differs from your own.
   - **Where the host has no isolation**, provision the worktree yourself, verify its path before the worker starts, and forbid writes anywhere else. If you cannot verify it, do not dispatch a worker that writes.
   - A worktree is not an OS sandbox: it separates files, not authority.
   - Before any commit of your own, run `git status` and commit only paths you wrote. Report any path you did not write to the operator; do not commit it.

§3's role-creep counterweight gains: "never builds code or edits specs to save a dispatch (§2 item 11)".

### 10.3 The change: one guard in code (A2-G1, amends `specs/135` §4.2)

Every claim acquisition is checked before anything is recorded: a first claim, a `--take`, a `--local` claim and a remote claim (§14.11). The only exemption is a renewal: the same live claim, by the same holder, from the same worktree, which the guard verifies against the claim record. Any other acquisition is refused, exit 1, with nothing recorded, when the checkout:

1. has uncommitted changes to tracked files (the refusal names up to 10 paths and says: claim before you start, in your own worktree);
2. is on the repository's default branch; or
3. is the worktree of a live claim for **another spec**. A second slice of the same spec is allowed, under the bundle rule.

**Same-spec bundles.** Rule 3 keeps a bundle's worktree shared. Rule 1 still refuses a new slice's claim once tracked edits have begun. A bundle therefore claims all its planned slices while the checkout is clean, or commits the current slice before claiming the next. The forge's refusal message says so.

`--take` does not bypass these checks. The check reads `git status --porcelain`. If the implementation adds a new process-launch site, that site gets its `spawn_sites.toml` entry. If it uses an already-registered launcher, the builder checks that the entry covers this call, and says so in the slice record.

**What it catches and what it does not:**
- It catches a worker that starts its slice in the coordinator's checkout when that checkout is dirty, on `main`, or holds another spec's claim.
- It does not catch a worker that claims correctly in its own worktree and then writes into another one by absolute path. That case needs a host hook (OD-B2) and rule 4's `git status` check.

### 10.4 Authority

The rules narrow what the orchestrator does and grant nothing.
- The guard only refuses a local claim. A claim still binds only sessions that ask (135 §4.4).
- Nothing changes who merges: the operator's words, verbatim, per merge (094 §3.2).
- No gate path is touched: `slice_claims.rs`, `AGENT.md` and the goldens are outside `merge-gates.toml`.

### 10.5 Acceptance criteria

- **AC-107A2-1.** `delphi specs compile` and `delphi lint --repo .` pass, `slice-table` included.
- **AC-107A2-2 (M1).** The manifest carries the four rules and the counterweight sentence. The orchestrator's worker files, the catalog and the pack goldens (106 §3 item 1, §11 G1) are regenerated and match. The pack-size tests pass.
- **AC-107A2-3 (G1).** A first claim:
  - in a checkout with a modified tracked file exits 1, names it and records nothing;
  - on the default branch exits 1;
  - in a worktree holding a live claim for another spec exits 1, naming that claim.
- **AC-107A2-4 (G1).**
  - A renewal by the same holder in a dirty checkout succeeds.
  - A second slice of the same spec in the same worktree succeeds.
  - A clean worktree on a slice branch claims as before.
  - Two same-spec claims made while clean, in one worktree, both succeed. A new same-spec slice claimed after a tracked edit is refused with the bundle hint.
  - The existing claim tests pass unchanged.
- **AC-107A2-5 (G1).** `--take`, `--local` and a remote claim are each refused in a dirty checkout, and each records nothing. A renewal is exempt only when the holder, the claim and the worktree all match.

### 10.6 Slices

| Slice | What | Files | Hours (est.) | Depends on |
| :-- | :-- | :-- | --: | :-- |
| A2-S0 | this section; no tracker file | this spec, `compiled/` | under 1 | operator approval |
| A2-M1 | §10.2 | `agents/orchestrator/AGENT.md`; regenerated `ecosystem/` worker files, `docs/reference/catalog.md` if it changes, the orchestrator pack goldens; tracker `107/A2-M1.md` | 1-2 | A2-S0 |
| A2-G1 | §10.3 | `crates/delphi/src/slice_claims.rs` and its tests, `forge_cmd.rs` (message), `crates/delphi/tests/spawn_sites.toml` if a new site; tracker `107/A2-G1.md` | 2-3 | A2-S0 |

Both are before 0.7.3. They can share one same-spec pull request: M1 first, G1 last.

### 10.7 Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-B1 | Which spec | 107: it owns the manifest's *Delegating* section. Alternative: 135, which owns the claim and the merge practice. |
| OD-B2 | The guard | G1 now. Defer a Claude Code `PreToolUse` hook that refuses a subagent's write into the parent's worktree. It needs a probe showing the hook input identifies the subagent (not verified), and it covers one host only. |
| OD-B3 | Exceptions to "you do not build" | Mission notes, handoff records and the 135 §20.3 approval lines only. |
| OD-B4 | Also add a line to the builder's manifest ("work only in your worktree")? | No: the brief, rule 4 and G1 cover it, and the builder's manifest belongs to another spec. |
| OD-B5 | How is this amendment approved? | As 153-A2 OD-A5: a cross-family read the operator rules on, or the operator's waiver (107 is not judged by the 153 lint). |

### 10.8 Reviews

| Read | Seat | family_served | served_model | Verdict |
| :-- | :-- | :-- | :-- | :-- |
| `ask_family`, 2026-12-12, run for the coordinating session under the operator's words "run all the red teams you need"; read f6540f77f0 | `strategist`, asked the `red-team` questions (every `ask_family` seat is a strategist until 153-A2's `seat` exists) | openai (host family: claude) | gpt-6.2-sol, through copilot | `NO-P0` |

| Finding | Disposition |
| :-- | :-- |
| P1: rule 4 must require the host's isolation for writing workers; a path in the brief does not isolate | Adopted: Agent `isolation: "worktree"` in Claude Code. The worker's toplevel is checked against the parent's before its first edit. Without host isolation, a verified provisioned worktree, or no writing worker. The lock-inheritance observation is labelled unprobed. |
| P1: "first claim" leaves `--take` and renewal open to misimplementation | Adopted: every acquisition is checked before recording; only a verified same-holder, same-claim, same-worktree renewal is exempt; AC-107A2-5 |
| P1: a same-spec bundle stalls after its first edit | Adopted: claim all planned slices while clean, or commit before the next; tests in AC-107A2-4 |
| P2: a git call is not necessarily a new spawn site | Adopted: an entry if a new launch site; otherwise the builder checks the existing entry covers it |

This read leaves no committed record (`specs/153` slice R1). Whether a strategist seat meets the review rule is the operator's ruling (OD-B5).

## 11. Amendment 107-A3 (operator, 2026-12-12): open inquiry, a done contract by kind, and abstract, don't withhold

**Status: draft.** Drafted by an architect agent on 2026-12-12 at the operator's request. It takes effect only when the operator approves it. It amends §2 items 3, 6 and 7, §7 A2 (the kind rule) and §8.3 item 1 (`next`) of this spec, and one bullet of [`specs/082`](082-orchestrator-outside-delegation-contracts.md) §3.2. It adds one skill.

The operator's words, 2026-12-12, verbatim:
- "this kind of open inquiry research will become core to delphi activities, so let's pay attention to this run and consider a skill to help polish the outcome"
- "this kind of skill will be invaluable for "can you learn about...", "teach me about...", "research...", and similar prompts. it will grow the knowledge base and likely lead to more investigation — specific details, technical feasibility, follow-up, design, etc."
- "the premise is personal but we can abstract to your well considered reframing about the voices inside a decision and build our research and reports that way. i never want to stand in the way of learning, i just wanted to remove the personal context from the record"
- "yes fix the gap too"

### 11.1 Found (one host session, 2026-12-12, and the code on `main`)

| # | Finding |
| :-- | :-- |
| G-1 | `consult_orchestrator` was given an open, philosophical research question. It inferred `analysis` (`briefing.rs` `kind_of`: no build verb and no path, so `analysis`). Its roster was the scout alone, through the research default of §8.2 item 8. Nothing proposed a challenge or a source check. |
| G-2 | Its `definition_of_done` suggested this repository's `cargo test`, `cargo clippy`, `delphi lint` and a spec-tracker update. The cause is `definition_of_done()` in `mcp_host.rs`. Inside the Delphi repository it offers those gates as `suggested` for every kind, because it never reads `kind`. An `analysis` or a `document` gets them as well (082 §3.2 allowed them "when the active project is Delphi itself" and did not consider kind). |
| G-3 | `KINDS` has `software`, `analysis` and `document`. None of them fits a question whose answer is a verdict on claims, or a lesson for the operator. |
| G-4 | Nothing says what to do with a personal premise. The run kept its outputs out of every record, so nothing was learned durably. The operator then said that the personal context is what must be removed, not the learning. |

**What worked in the run.** The run's process log gives the phases that §11.4 turns into a skill:
1. Split the question into strands.
2. Diverge: parallel scouts look for support and counterevidence. Each claim gets a verdict with weak and strong readings and the best reformulation, and each source gets a confidence mark.
3. Challenge: the steelman comes first, then ranked objections. The challenge found problems neither scout had raised.
4. Verify: the load-bearing sources are checked.
5. Converge: two independent strands reaching the same reformulation is recorded as a signal.
6. Discuss the result with the operator.
7. Distil, in abstract terms.
8. Map the next investigations.

### 11.2 The change in the briefing (A3-K1)

1. **A fourth kind, `inquiry`.** `KINDS` becomes `software`, `analysis`, `document`, `inquiry`.
   - **`analysis`** is a bounded report on material that is given.
   - **A lookup** is a sourced answer to a factual question. It stays `analysis`, with the scout alone, through the research default of §8.2 item 8.
   - **`inquiry`** is an open question whose answer is a verdict per claim, or a layered explainer. It runs in phases, with a challenge and a source check.
2. **The inference rule** (amends §7 A2). This is a fixed rule, first match wins:
   1. A `kind` the caller gave wins.
   2. A path or a source file in the task means `software` (as today).
   3. An inquiry phrase means `inquiry`. The phrases, case-insensitive, matched as whole words: `learn about`, `teach me`, `help me understand`, `explore`, `is it true`, `is it valid`, `my theory`, `my hypothesis`, `my thesis`, `what do you think of`, `what do you make of`.
   4. `research` together with an open marker means `inquiry`. The markers: `whether`, `why`, `theory`, `hypothesis`, `thesis`, `claim`, `true`, `valid`. Example: "research whether X".
   5. A build verb means `software` (as today).
   6. Otherwise `analysis`.

   `research` alone ("research churn benchmarks") stays a lookup: `analysis`, with the scout alone. A host that means an inquiry passes `kind: "inquiry"`. One that means a lookup passes `kind: "analysis"`. `kind_rule` states this rule, and the answer says the kind was inferred (as today).
3. **The mode.** A new optional input, `mode`: `validate` or `teach`.
   - With `kind: "inquiry"` and no `mode` given, the mode is inferred: `teach` when the task has `teach me`, `learn about` or `help me understand`, otherwise `validate`.
   - A given `mode` with no `kind` implies `inquiry`. A `mode` with another kind given is refused as `invalid arguments`.
   - The answer carries `mode` and `mode_inferred`.
   - `validate` returns verdicts on claims. `teach` returns a layered explainer.
4. **The roster for `inquiry`** (amends §2 item 1 for this kind):
   - Roles the operator named come first, as §8.2 item 4 says.
   - Then the scout, the red-team and the validator, each added if it is not already present and marked `inquiry: true`.
   - Then ranked candidates, up to five seats in all.

   The orchestrator is not a seat: it converges. `answering` says so in one line: "scout: the task is an open inquiry: scouts diverge, the red-team challenges, the validator checks the sources and the orchestrator converges." Each seat's worker and tier follow §8.3 and §8.7 unchanged. A role that runs only inside Delphi is handed on by `request_help`, as today.
5. **The level.** `inquiry` is always Level 2 (Scoped Pipeline), with the rationale "An open inquiry: diverge, challenge, verify and converge with the roles below; no spec is needed and no build gate applies." It is never told it needs a spec.
6. **`next`** (amends §8.3 item 1 for this kind). The first suggestion hands the work to the top seat (normally the scout), as today. The second is `{"tool": "get_skill", "name": "open-inquiry", "why": "the phases, the briefs' required asks and the output shapes"}`. The rules that exist fill the third place, so there are at most three.
7. **The constraints** (amends §2 item 6). For `inquiry` there is no No Spec, No Build line and no gate line. Three fixed lines are added:
   - "Abstract, don't withhold: a personal premise may shape the briefs; outputs and records carry only the abstracted thesis (§11.3)."
   - "Follow-ups are proposed in a next-investigation map, never dispatched without the operator."
   - "Findings reach the knowledge base only through the validator-gated path (`specs/040` §7.2, §19.2)."

   The sandbox and attribution lines stay.
8. **The done contract by kind** (amends §2 item 7 and 082 §3.2). `definition_of_done` takes the kind and the mode:
   - `done_when` given: unchanged. Each item is `stated`, for any kind.
   - `software`: unchanged. In the Delphi repository the AGENTS.md gates are `suggested`; elsewhere the item is `unspecified`.
   - `analysis` and `document`: one `unspecified` item and the guidance of 082 §3.2, in every project, the Delphi repository included. **They are never offered a build gate or a tracker item.**
   - `inquiry`, in every project: five `operator_judgment` items with `status: "suggested"`, each at most 300 characters:
     1. `validate`: "a verdict per claim (supported, partly supported, unsupported, refuted, open) with its weak and strong readings and the best reformulation". `teach`: "a layered explainer: a one-paragraph answer, the core ideas, the details, where sources disagree, what is not known".
     2. "load-bearing sources checked by the validator; every other source marked verified this session, from memory or secondary".
     3. "the challenge done: steelman first, objections ranked, the verdict-stronger-than-source and capability-slide checks, application risk and guardrail".
     4. "a next-investigation map: each follow-up typed, routed to a role and given a ready brief; none dispatched".
     5. "the record abstracted: no personal or identifying context in any output, record or query".

     The guidance reads: "No `done_when` was given. These are the open-inquiry skill's done items, offered as suggestions; no build gate applies. Confirm them with the operator or pass `done_when`."
9. **The schema** (`mcp_host.rs`, `consult_orchestrator`):
   - `kind` gains `inquiry`, and its description states the rule of item 2.
   - A new property: `mode`, enum `validate`, `teach`, with a description from item 3.
   - The `kind_of` error message names the four kinds.
   - The golden tool list and the generated reference are regenerated.
10. The 6 KiB cap holds with five seats and the three new constraint lines. The briefing stays deterministic: no model, nothing dispatched, nothing recorded beyond the existing route event.

### 11.3 Abstract, don't withhold (the personal-premise rule)

1. **Personal context** means:
   - names;
   - identifying details;
   - health, relationships or circumstances of the operator or anyone else;
   - anything read from a private source.
2. **Fuel.** A personal premise may appear in the briefs given to seats in the operator's own host session, on the host's own model family. It may shape which strands are chosen and what is asked.
3. **The record carries only the abstracted thesis.** That is the general claim, stated in the third person with the person removed. Example form: "the hypothesis that X", never "the operator's X". It applies to:
   - every file written;
   - `record_research`, `propose_kb_entry` and `propose_note`;
   - `record_session_summary` and `handoff_put`;
   - mission notes, specs, lessons and skills;
   - every web query and URL;
   - every brief sent to a seat on another family (`ask_family`, `request_review`, a Panel's foreign seat) and to `request_help`.
4. **Learning is not withheld.** A finding is recorded in abstracted form rather than not at all. When abstraction would lose what makes a finding true, the orchestrator asks the operator how to phrase it. It never records the personal form and never drops the finding silently.
5. **Findings still reach the knowledge base, through the existing gated path:**
   - Research done in the host is handed over with `record_research` ([`specs/113`](113-host-led-research-ingest-a-record-tool-and-workers-that-can-capture.md) §2) or `propose_kb_entry`, and is stored as `noted`, not validated.
   - Claims become validated only through the validator's path: [`specs/040`](040-validator-role-and-fact-ratification.md) §19.2 (a scout's claims go through the validator before they count as validated findings) and §7.2 (the daemon's ratification check).
   - Spec 040 owns knowledge-base entry. `specs/043` owns the knowledge window (how the corpus is shown and grows). `specs/044` owns the decisions pane. Neither of those two governs entry.

### 11.4 The skill `open-inquiry` (A3-S1)

The file is `skills/open-inquiry/SKILL.md`. Its frontmatter follows `schemas/skill-manifest.schema.json`:

```yaml
---
name: open-inquiry
description: "Run an open inquiry (learn about, teach me, research whether, is it true, my theory): split into strands, diverge with counterevidence, challenge, verify sources, converge, map next investigations. Not for lookups."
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
    question: {type: string, description: "The question as an abstracted thesis, with no personal context (section: Abstract, don't withhold)"}
    mode: {type: string, enum: [validate, teach]}
    strands: {type: array, items: {type: string}, description: "Separable sub-questions, if already known"}
output_schema:
  type: object
  required: ["mode", "next_investigations"]
  properties:
    mode: {type: string, enum: [validate, teach]}
    verdicts: {type: array, items: {type: object, required: [claim, verdict], properties: {claim: {type: string}, verdict: {type: string, enum: [supported, partly_supported, unsupported, refuted, open]}, weak_reading: {type: string}, strong_reading: {type: string}, best_reformulation: {type: string}, would_test: {type: string}}}}
    explainer: {type: string, description: "teach mode: the layered explainer"}
    sources: {type: array, items: {type: object, required: [ref, mark], properties: {ref: {type: string}, mark: {type: string, enum: [validator_checked, verified, from_memory, secondary]}}}}
    next_investigations: {type: array, items: {type: object, required: [question, type, role, brief], properties: {question: {type: string}, type: {type: string, enum: [detail, feasibility, design, strategy, experiment]}, role: {type: string}, brief: {type: string}}}}
required_permissions:
  - read:all
  - network:gated
---
```

The body has these sections: When to use, Abstract, don't withhold, Phases, Briefs, Output shapes, Done when, Pitfalls.

1. **When to use.** Use it for open questions: learning about a field, a theory to test, "is it true that". For a lookup (one factual question with a sourced answer), the scout's plain research is enough. Say which one you chose and why in one line.
2. **Phases.**
   1. **Frame.** Abstract the premise (§11.3). Choose the mode. Split the question into separable strands, each with its claims.
   2. **Diverge.** Run one scout per strand, in parallel where the host allows, each with its own context.
   3. **Challenge.** The red-team reads every strand's report.
   4. **Verify.** The validator checks the load-bearing sources. A source is load-bearing when a verdict's strength would drop without it. This follows `fact-validation`, at most 20 claims per scouting task (040 §19.2).
   5. **Converge.** The orchestrator gives a verdict per claim, or the explainer. It notes convergence across independent strands as a signal, with the caveat that seats on one family share training data. It says what would test each claim.
   6. **Discuss** the result with the operator before recording anything.
   7. **Distil.** The knowledge-base entry goes through §11.3 item 5. A lesson goes through `propose_note`. A skill or context change needs its own route (a skill is a governed path). Everything is abstracted.
   8. **Map** the next investigations: each follow-up typed and routed (detail to the scout; feasibility to the investigator, where a build would need an approved spec first; design to the architect or advocate; strategy to the strategist; an experiment to the investigator), each with a ready brief. **None is dispatched without the operator.**
3. **What a scout's brief must ask for:**
   - support and counterevidence;
   - a verdict per claim, with its weak and strong readings and the best reformulation;
   - what each source actually measured, and its replication status;
   - a mark on each source: verified this session, from memory and not checked, or secondary only;
   - a proposed test per claim;
   - open questions;
   - side findings labelled as chosen because they fit, so selection bias is visible.
4. **What the red-team's brief must ask for:**
   - the steelman first;
   - objections ranked fatal, damaging or answerable, each with "what would answer it";
   - the verdict-stronger-than-source check;
   - the capability-slide check: one claim drifting between different capabilities;
   - selection bias in side findings;
   - contradictions between strands;
   - "a stated mechanism is not shown to be the one that operates";
   - the application risk and its guardrail.
5. **Output shapes.**
   - **validate:** Verdict (per claim: the verdict, the readings, the reformulation, what would test it); Findings by strand, each source marked; Challenge (the steelman and the ranked objections, with what was done about each); Verification (each load-bearing source and its result); Open questions; the next-investigation map as a table (Follow-up | Type | Role | Brief).
   - **teach:** a one-paragraph answer; core ideas; details; where sources disagree; what is not known; sources, each marked; the next-investigation map.
6. **Pack pointers.**
   - `agents/orchestrator/AGENT.md`: `authorized_skills` gains `open-inquiry`, and the *Delegating* section (§8.3 item 4) gains one line: "an open inquiry runs by `open-inquiry`: you converge; the scout, red-team and validator do the phases".
   - `agents/scout/AGENT.md`: `authorized_skills` gains `open-inquiry`, and §2 item 4 gains one line: "a lookup stays here; an open inquiry follows `open-inquiry`".
   - The red-team and validator reach the skill through its `authorized_agents` only (OD-C5).
   - The worker files, `ecosystem/`, `docs/reference/catalog.md` and the orchestrator and scout pack goldens (106 §3 item 1, §11 G1) are regenerated.

### 11.5 Authority

The amendment narrows behaviour and grants nothing.
1. The briefing stays advice built by fixed rules. A new kind, a mode or a seat dispatches nothing.
2. Nothing dispatches the follow-ups on its own. The map is advice, and each follow-up waits for the operator's word.
3. A seat on another family keeps the existing consent rule: the operator's yes unless their standing consent covers it (§2 item 8, 104 R4). It gets the abstracted brief only.
4. Knowledge-base writes keep their gate: `noted` on arrival, validated only through 040 §7.2 and §19.2. A host's statement that a claim is validated is never evidence.
5. No path in `merge-gates.toml` is touched.

### 11.6 Acceptance criteria

- **AC-107A3-1.** `delphi specs compile` and `delphi lint --repo .` pass, `slice-table` included.
- **AC-107A3-2 (K1).** `kind_of` (each case is a test):
  - "teach me about the history of type systems" gives `inquiry` / `teach`;
  - "is it true that spaced repetition beats rereading" gives `inquiry` / `validate`;
  - "research whether X holds" gives `inquiry`;
  - "research churn benchmarks" gives `analysis`;
  - "explore adding a cache to crates/x/" gives `software` (a path wins);
  - "teach me how to build a parser" gives `inquiry`;
  - "Fix the off-by-one in the pager" gives `software`;
  - a given `kind` wins;
  - `mode` with no kind gives `inquiry`;
  - `mode` with `kind: "software"` is refused.
- **AC-107A3-3 (K1).** An `inquiry` roster holds the scout, red-team and validator, each marked `inquiry`, after any named role, with five seats at most. `answering` names the orchestrator as converging. The level is Level 2. `next[1]` is `get_skill open-inquiry`. The constraints carry the three lines of §11.2 item 7 and no spec or gate line.
- **AC-107A3-4 (K1).** In a working directory that `is_delphi_repo` accepts, with no `done_when`:
  - `analysis` and `document` each get exactly one `unspecified` item, with no `cargo` string and no tracker item;
  - `software` still gets the four `suggested` gates;
  - `inquiry` gets the five suggested items of its mode.

  Outside the repository, `inquiry` gets the same five and `analysis` gets one `unspecified` item. `done_when` round-trips as `stated` for every kind. 082 §3.4's tests pass, with its Delphi-repository test now limited to `software`.
- **AC-107A3-5 (K1).** The golden tool list carries `inquiry` and `mode`. The 6 KiB cap holds on this repository with an `inquiry` task and five seats. On the labelled route set of §6, the slice record says how many cases change kind. No case that is `software` today changes.
- **AC-107A3-6 (S1).** `skills/open-inquiry/SKILL.md` passes the skill schema and `delphi check skill`. It holds the phases, both briefs' required asks, both output shapes and §11.3. The two manifests carry the pointers of §11.4 item 6. The catalog, the worker files and the pack goldens are regenerated and match. The pack-size tests pass.

### 11.7 Slices

| Slice | What | Files | Hours (est.) | Depends on |
| :-- | :-- | :-- | --: | :-- |
| A3-S0 | this section; no tracker file | this spec, `compiled/` | under 1 | operator approval |
| A3-K1 | §11.2: the kind, the rule, the mode, the roster, the level, `next`, the constraints, the done contract by kind, the schema; tests | `crates/delphi-engine/src/briefing.rs`, `crates/delphi-engine/src/mcp_host.rs` (`consult_orchestrator`, `briefing`, `definition_of_done`, `tools`), the golden tool list, `docs/reference/` if regenerated; tracker `107/A3-K1.md` | 4-6 | A3-S0 |
| A3-S1 | §11.4: the skill and the pack pointers | `skills/open-inquiry/SKILL.md`, `agents/orchestrator/AGENT.md`, `agents/scout/AGENT.md`; regenerated `ecosystem/` worker files, `docs/reference/catalog.md`, the pack goldens; tracker `107/A3-S1.md` | 2-3 | A3-S0 |

They can share one same-spec pull request, S1 first and K1 last. K1's `next` names the skill, so the skill should exist when K1 lands.

### 11.8 Decisions for the operator

| OD | Question | Recommendation |
| :-- | :-- | :-- |
| OD-C1 | Does "research X" on its own become an inquiry? | No. Only with an open marker (§11.2 item 2.4). Otherwise every lookup costs three seats. The host passes `kind: "inquiry"` when it means one. Alternative: every `research` is an inquiry. |
| OD-C2 | Is the mode inferred or a parameter? | Both: inferred from fixed phrases, and the `mode` input overrides it. |
| OD-C3 | Does an inquiry phrase beat a build verb ("teach me how to build a parser")? | Yes. A path or source file still means `software`. |
| OD-C4 | Is the challenge seat on another family by default? | No. The red-team runs on the host's own family by default. A foreign seat is offered under the existing consent rule, with the abstracted brief only. |
| OD-C5 | Do the red-team and validator manifests list the skill too? | No. The skill's `authorized_agents` covers them. Only the orchestrator and scout packs change, which keeps the packs small. |
| OD-C6 | Where do the working reports of a run live? | In the session's scratch, outside the repository and the knowledge base. Only the abstracted distillate is recorded (§11.3). |
| OD-C7 | Should `inquiry` get suggested done items in every project, not only in the Delphi repository? | Yes. They describe the kind, not this repository's gates, so 082 §3.2's ban on invented gates is kept. |
| OD-C8 | How is this amendment approved? | As OD-B5: a cross-family read the operator rules on, or the operator's waiver. |

### 11.9 Simpler alternative considered

1. **Ship the skill alone, with no new kind.** A host would find `open-inquiry` from its description. Rejected: the briefing would still say `analysis`, list the scout alone and, in this repository, suggest cargo gates. That is the gap the operator asked to fix.
2. **A flag on `analysis` instead of a fourth kind.** Rejected: the roster, the level line, the constraints and the done items all differ, so a flag would branch every function that a kind already branches.
3. **Fix only the done contract.** Adopted inside A3-K1 (§11.2 item 8). On its own it would still leave inquiries with the scout alone.

### 11.10 Not verified

- **The phrase lists are the author's.** How operators actually phrase inquiries is not measured. The bar in AC-107A3-5 shows only that the rule does not move software tasks.
- **Whether a host model follows the skill's phases and abstracts a premise reliably.** The rule is advice, and the briefing cannot detect a personal premise.
- **Whether `validate_claims` (040 §19.2 item 4, V2) is built on `main`.** Where it is not, the Verify phase uses the V1 flow of that item.
- **The value of convergence across strands on one family.** It is recorded as a signal, not as independence.
