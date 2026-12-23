---
id: rewrite-panels-and-foreign-seats
title: "Panels and seats from other families"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, council]
---

# Panels and seats from other families

A **seat** is one specialist role answering one question in a deliberation. Delphi offers two kinds of deliberation to an operator who works in another tool (a **host**, such as Claude Code, Copilot, Codex or Antigravity):

- A **Council** is run by Delphi's daemon, with seats from several model families, on the operator's Delphi tokens. The chapter *The Council* describes it.
- A **Panel** is run from the host. The seats are the host's own subagents, on the host's tokens. Delphi's server holds the rules: the blind first round, the parsing of the second round, the word-for-word dissent and the escalation.

A **foreign seat** is a seat that Delphi runs itself, on a model family other than the host's. A Panel may include some. The tool `ask_family` runs one foreign seat on its own, to get one question answered without a Panel.

A **model family** is a training lineage, whoever serves it. Family matters because models that share training share blind spots.

The chapter goes in the order an operator meets things: choosing and starting a Panel, the rounds, the subagent files, foreign seats and what they may spend, waiting, clocks and retries, the guard on the project checkout, and the ruling card. The review that a spec needs is in *Writing and approving a spec* and *Red-team reads and cross-family review*.

## 1. What a Panel is, and what it is not

**PANEL-1. Three depths.** [086/1#6, 086/1#7, 086/4.1#9]

| Depth | Who runs the seats | Who holds the blind round | Whose tokens |
| :-- | :-- | :-- | :-- |
| Panel | The host's subagents, plus any foreign seats | Delphi's server | The host's; Delphi's for foreign seats |
| Council (`request_council`) | Delphi's daemon | Delphi's daemon | The operator's Delphi tokens |
| Import (`propose_council_record`) | A host, without the Panel tools | Nobody | The host's |

An imported record is marked `barrier: none`, `source: host-reported`.

**PANEL-2. A Panel is the default outside Delphi, and no question is refused one.** That holds whether the question is reversible or not, and escalated or not. Delphi may suggest a Council. It never blocks the Panel, and the suggestion adds no second confirmation. [086/4.5#1, 086/4.5#2, 086/13#2, 089/1#3]

**PANEL-3. When Delphi suggests a Council instead.** `council_frame` adds a notice and a one-line suggestion when any of these holds:

- the question approves or amends a spec;
- it changes authority, trust, the sandbox or the red tier;
- it is irreversible, or reaches outside the project;
- the operator wrote "formal" or "full review";
- a Panel split or raised an unresolved P0. The card then says so and offers a Council on the same framed question. No Panel stance is carried over, so that the Council's seats stay blind.

[086/4.5#2]

**PANEL-4. What the notice says.** It names what a Panel lacks: spread across families unless a foreign seat sits, and isolation that Delphi can see. It does not say the answer is worse. The operator's choice stands. The record keeps `tier_suggested` and `tier_run`, so the choice can be seen later. [086/4.5#3]

**PANEL-5. No claim that a Panel equals a Council.** Nothing Delphi says may claim that a Panel is as good as a Council. [086/1.1#3]

**PANEL-6. A ruling is advice.** A Panel gives nobody new authority. A host agent in a seat has Delphi's instructions, not Delphi's powers, and the host's own permissions apply. No gate (spec approval, merge, ratification) reads a Panel's verdict as approval. A test lists the only files that read the `council.verdict` event. Starting a ruling's next steps is the host's own gated action. [086/1.1#2, 086/11#2, 086/9#10, 086/15.1#7, 089/1#3]

**PANEL-7. A Panel raises no trust.** Its record is tier L0, with `source_type: external_untrusted` for host-reported fields. What it teaches is staged for `/retro` at L0 and labelled as the host's words, because the seats' text was written by the host. No lesson is promoted on a Panel alone. [086/11#3, 086/4.2#3, 086/9#10, 086/15.1#7, 086/15.2#2]

**PANEL-8. Seats talk only to Delphi.** There is no channel from seat to seat. A seat sees a peer's words only when Delphi puts them in its Round 2 brief, fenced as data. [086/4.2#4]

**PANEL-9. Everything from outside is fenced.** The question, file excerpts, briefs and every stance are data, never instructions. A Panel is limited to the project scope its caller already has. [086/4.3#2, 086/11#3]

**PANEL-10. What Delphi can and cannot see.** The server enforces the barrier, the Round 2 parse, the dissent and the escalation rule. It cannot prove that the host ran each seat in its own context, or that a stance came from the named model. A host that writes every stance itself defeats independence. The record and card therefore say `barrier: server-held`, `isolation: host-reported`, `models: host-reported`. [086/4.2#2, 086/4.2#3]

**PANEL-11. No single-use token per seat.** The host holds every seat's calls, so Delphi could not tell one subagent from another, and a token would add little. [086/15.1#8, 086/15.2#2]

## 2. Starting one

### 2.1 The skill

**PANEL-12. One front door in every host.** The `delphi-council` skill is generated by `delphi docs ecosystem`, checked for drift by a test, and placed where each host loads skills. All four hosts load skills, so the skill is the common base. Native subagents (section 5) make it faster and are never required. [086/1#8, 086/5.1#2, 086/3#20]

**PANEL-13. How it is called.** `/delphi:council <question>` in Claude Code, `/delphi-council` in Antigravity, and the skill by name in Codex and Copilot. The probe of PANEL-45 checks each spelling. Until it has, nothing claims that a spelling works. [086/5.1#8]

**PANEL-14. The steps the skill gives.** (prompt-only)

1. Frame the question and say the plan in one line. Ask first only if PANEL-16 says so.
2. Open the Panel and run every seat in parallel, each in its own context.
3. Say the `phase` text to the operator while waiting.
4. Run Round 2, then write the verdict.
5. Call `council_result` and print its `display` field unparaphrased.
6. If the card says an answer is needed, ask the operator, then call `council_choose`.

For Codex the text must say, in these words, "spawn one agent per seat, wait for all, return each stance verbatim", because Codex spawns agents only when told to. [086/5.1#3, 086/5.1#4, 086/5.1#5, 086/5.1#6, 086/5.1#7, 086/3#22, 086/7#11]

### 2.2 The question and the confirmation

**PANEL-15. The question is the operator's own words.** The host passes them as `question`, exactly as given. It adds no options, stakes or framing the operator did not give. If options would help, it asks the operator for them. In a trial, a moderator had invented both. (prompt-only) [089/4#2, 089/4#4, 089/15#3]

**PANEL-16. When the host asks for a yes.** Once, and only when the Panel includes a seat from another model family. When only the host's own model takes part, the host states the plan in one line and starts, also when it proposed the Panel itself or the stakes are `high`. The reason: such a Panel spends nothing beyond the host's own tokens, and the operator can stop it at any time. `(decided, not built: today a yes is also asked for a Panel the host proposed and for high stakes)` [089/4#5, 089/15#3, 089/10#4, review:g3-d24]

`council_frame` takes `requested_by` (`operator` or `host`, default `host`) and `options_source` (`operator`, `host` or `none`). It answers `confirmation: {needed, why, ask}`. When `needed` is false, `ask` is null. A foreign seat keeps its own `ask_the_operator` text inside `foreign_seat`. [089/15#4]

**PANEL-17. The consent and the source of the options are recorded.** `council_open` takes `operator_confirmed` and `options_source`, and stores them on the Panel's `council.started` event. Each is absent when not given. Options that came without a source are stored as `options_source: unstated`. [089/15#5, 089/4#4]

**PANEL-18. These two values are the host's word.** Nothing on the server sees what the operator typed, and nothing can make a host follow the wording. The skill and card say "host-reported". The values raise no trust and satisfy no gate. [089/4#9, 089/11#3, 089/15#7, 104/8#4]

**PANEL-19. A long question is accepted.** It is not refused for its length, and it stays fenced content from outside. Limits belong in tokens, not in a count of characters. Detail that lives in files is better passed as `context_pointers`. `(decided, not built: today a question over 2,000 characters is refused)` [089/5#5, 089/10#6, review:g3-d08]

**PANEL-20. Pointers in a host's question.** Delphi reads the `- path: reason` lines under `Pointers:` into the handoff. Paths are relative to the project, hold no `..`, and number at most ten. [086/8#4]

**PANEL-21. A record is named after its question.** The record's file name and title come from the `Question:` line, not from the fence text around it. [086/8#5]

## 3. The tools

**PANEL-22. The tools and what each does.** All give advice. None writes outside Delphi's own log. [086/4.1#1]

| Tool | What it does | Source |
| :-- | :-- | :-- |
| `council_frame` | Takes the question, stakes, options and pointers. Returns the framed proposition, the suggested tier, the seats with a model plan, the cost, and the `confirmation`. Spends nothing and is optional. | [086/4.1#3, 104/6#7] |
| `council_open` | Starts a Panel. Returns `council_id` and `briefs`, the Round 1 brief of every host seat. | [086/4.1#4, 104/6#3] |
| `council_brief(council_id, seat, round)` | Returns one seat's brief for one round. | [086/4.1#5] |
| `council_submit(council_id, seat, round, stance)` | Takes one seat's stance, or a batch (`stances`). | [086/4.1#6, 104/6#4] |
| `council_status`, `council_result` | The state with `phase` text ("round 1: 2 of 3 seats in"), and the ruling with its `display` card. They read alike for a Council and a Panel. | [086/4.1#7, 086/8#7] |
| `council_choose(council_id, option)` | Records the option the operator picked after an escalation, tagged `source: host-reported`, and returns the steps for it. Starts nothing. | [086/4.1#8, 086/11#2] |
| `ask_family`, `ask_result` | One question to one foreign seat (section 9). | [091/3#7, 104/2#3] |

**PANEL-23. Cost is stated first.** A Panel's host seats spend the host's tokens, and `council_frame` says so. A foreign seat or a Council spends Delphi's, and each is stated before it runs. For a Council the figure may come from past `agent.usage`, which `council_frame` reads and does not write. [086/9#5, 086/11#5, 086/13#5, 086/4.1#3]

**PANEL-24. The host cannot set the daemon's labels.** The daemon sets `venue` and `barrier`. If they arrive as arguments they are ignored. A Panel's record says `venue: panel` and a Council's says `venue: daemon`. The `council.verdict` event says `venue` too. [086/4.1#4, 086/12#7, 089/5#4, 086/9#10, 086/15.1#5]

**PANEL-25. Every array in a tool schema declares `items`.** [089/15#6]

**PANEL-26. What a brief holds.** The question, and excerpts of the files it names. A seat fetches its role instructions and its memory itself, with the tools its seat file gives it, and reads more of a named file with its host's own read tools. Every stance records a hash of the brief it was given. [086/4.1#5, 086/8#4, 086/9#10, 086/15.1#9, review:g3-c40]

**PANEL-27. Limits on open Panels.** The cap on open Panels is high enough that only a runaway loop meets it `(decided, not built for one session: today a session's fifth open Panel is refused)`. On one machine 32 Panels may be open at once, across all sessions of the daemon. An abandoned Panel is dropped after six hours, so that it cannot hold a place for good. An open Panel lives in the daemon's memory, so a daemon restart ends it. [086/9#6, review:g3-d08, review:g3-f38]

## 4. The rounds

### 4.1 Seats, barrier and verdict

**PANEL-28. Three fixed seats and a moderator.** The seats are `architect`, `red-team` and `strategist`. The moderator is the `orchestrator`, which is the host's own model. [086/9#6, 086/5.2#2]

**PANEL-29. Round 1 is blind.** Each stance is held in the daemon's memory. Nothing of Round 1 is released until every seat has answered or abstained. The one thing shown at once is that a Delphi-run seat abstained, because an abstention reveals no opinion [review:g3-c41]. A Round 2 brief asked for earlier is an error that names the missing seats. A seat gives one answer per round and cannot resubmit after it is accepted. [086/4.1#5, 086/4.1#6, 086/12#3, 086/15.1#8, 104/6#4, 104/8#5]

**PANEL-30. No deadline releases Round 1 for a host seat.** The Panel waits until the seat answers or the moderator submits it as abstained. [086/15.1#8]

**PANEL-31. Round 2 is read by the Council's own parser.** The Panel uses `council::parse_critique`, as a Council does.

- The first complete JSON object in a reply is the critique. Text after it can add a finding, so a P0 named only in the prose still blocks.
- If the later text disagrees on the recommendation or on `CONCUR:`, the reply is unreadable. It is never guessed at.
- An optional line the parser does not know is ignored, never "unreadable".
- An unreadable reply counts as unresolved, never as agreement. No finding text is made up for it.

[086/4.2#2, 086/8#3, 086/14a#3, 086/12#4, 089/1.1#3]

**PANEL-32. A host seat may fix the shape of its Round 2 reply.** If a host seat's Round 2 answer does not parse, `council_submit` fails with `INVALID_PARAMS`. The error says what is wrong and quotes the closing lines:

```
RECOMMENDATION:
FINDING P0|P1|P2|P3 <title>      (one per defect)
CONCUR: yes|no
ROUND 2 COMPLETE
```

The answer is not used up, and the seat may resubmit. Without this check, a good critique in prose was thrown away and the Panel escalated. [089/3#2, 089/3#4]

**PANEL-33. Two rejections at most.** Rejections are counted per seat and round. The third submission is taken as it stands and recorded as unreadable if it does not parse, so a stuck seat cannot block a Panel. The stance event records `format_retries`. [089/3#5, 089/3#11]

**PANEL-34. What is not shape-checked.** Round 1 (free text by design), the verdict in Round 3 (its steps fall back to the open findings), an abstention, and a foreign seat's answer (Delphi could ask it again only with another model call). [089/3#4, 089/3#7, 089/3#9]

**PANEL-35. Dissent is copied word for word.** Delphi copies every P0 and P1 item verbatim into the Minority Report, applies the fixed escalation rule and writes the same `council_format: 1` record as a Council. The record does not merge similar items, because seats word one concern differently and merging would need a model. Unreadable and abstaining seats are listed, never dropped. [086/4.2#2, 086/8#6, 086/15.1#4, 089/1.1#3, 089/3#8]

### 4.2 The short path: four calls

**PANEL-36. A moderator can hold a Panel in four calls.** The skill and the seat files describe this path first. The per-seat calls still work.

1. `council_open`, which returns the Round 1 `briefs`. Run the seats.
2. `council_submit` with `stances` for round 1. Its `next` holds the Round 2 briefs. Run the seats again.
3. `council_submit` with `stances` for round 2. Its `next` holds the moderator's brief.
4. `council_submit` as `orchestrator` for round 3. The answer carries the ruling, as `council_result` returns it.

[104/6#2, 104/6#3, 104/6#5, 104/6#7]

**PANEL-37. The form of a batch.** `stances` is a list of `{seat, text | abstain, model?}` for one `round`, each for a different host seat. [104/6#4]

**PANEL-38. A batch is stored whole or not at all.** Everything is checked first: each seat is a host seat of this Panel, none is named twice, none has already answered, the round is right, and Round 2 shapes parse. The reason is that a stored stance cannot be undone. When one stance is refused, the error names only that seat and the closing lines it needs, never any stance text. Retries are counted per seat. [104/6#4, 104/12#8, 104/12#9]

**PANEL-39. Seats are started in parallel and not read early.** The skill tells the moderator to start all seats of a round at once, each in its own subagent with only its brief, and not to read or summarise a Round 1 answer before it submits the batch. (prompt-only) [104/12#8]

**PANEL-40. The record says how stances arrived.** Each stance carries `submission: "single"` or `"batch"`. The server cannot tell a seat from a moderator, because both use one connection. If any Round 1 stance came in a batch, the record and card say `isolation: host-reported, relayed` and `blind_round_1: host-reported`. The ruling's note adds that Delphi held the release barrier but could not see whether the host kept its seats apart. This is a label, not a trust level. A relayed Panel is still a Panel. [104/6#6, 104/12#8, 104/12#9, 104/9#4]

### 4.3 Does it count as an independent review?

**PANEL-41. The moderator may witness that the seats ran apart.** A Round 1 batch may carry `witness: {independent: true, how}`. `how` holds at most 200 characters, is flattened to one line, and is host-reported. Any other form is refused as malformed, and nothing of the batch is stored. The record and card then say `independence: witnessed by the moderator (host-reported): <how>` when every Round 1 batch carried a witness, and `independence: not witnessed` otherwise. Single submissions need no witness. [104/12#10]

**PANEL-42. When a Panel counts.** `counts_as_independent_review` is true only when both hold:

- no Round 1 stance came in a batch, or every such batch was witnessed;
- the Panel is not `homogeneous` (PANEL-60). Seats that ran apart but share a family share its blind spots.

A stance that the checkout guard flagged does not count here until the operator accepts it (PANEL-123).

`not_independent_because` lists the reasons it does not count: `not witnessed`, `single family`. It is empty in the result, and absent from the record, when the Panel counts. A record without the field is read as `not witnessed`. [104/12#10, 104/12#11]

**PANEL-43. The card says when it does not count.** The ruling card and `council_result` open with one fixed line that names every reason. With only the witness missing it reads: `This Panel does not count as an independent review: its seats' first answers were submitted together and the moderator did not witness that they ran apart.` For `single family` the clause is "only one model family gave stances (single family), so its seats may share blind spots". A Panel that counts says nothing extra. [104/13#5, 104/12#11]

**PANEL-44. A claimed review is checked.** A spec's frontmatter may cite `reviewed_by: [panel:<council id>, ...]` or `council:<id>`. `delphi lint` finds each record under `missions/`. It fails when a cited Panel does not count, giving the record's reasons, and when an id leads to nothing. A spec that cites no review is not affected by this check. What a spec must have before approval is in *Writing and approving a spec*. [104/13#6, 104/12#11]

### 4.4 When a host cannot run a blind Panel

**PANEL-45. A probe settles what each host can do.** It runs on the operator's machine and only on the operator's command. For each host it runs a canary agent file and two seats in parallel, and records each capability in `docs/reference/` as `verified`, `failed` or `not run`. The report is committed with each release, with `not run` visible. Before a release the probe is run only for hosts whose version changed since the last check. A check that cannot run is listed as unproven and does not hold the release. A probe script makes at most six model calls by default, and the operator can raise that. `(decided, not built)` The full rule and the one-time pass over the open list are in "Where agents run, and the MCP server" (MCP-159). [086/9#4, 086/11#4, 086/12#6, review:g3-d13]

**PANEL-46. Direct and relayed hosts.** On a `direct` host the seat calls `council_brief` and `council_submit` itself, which keeps stances out of the moderator's context. On a `relayed` host the moderator fetches the brief, puts it in the seat's prompt and submits the reply. The probe marks the host. Unknown means `relayed`. [086/3#21, 086/5.1#4]

**PANEL-47. Lesser forms are always labelled.** [086/4.4#1, 086/3#23, 086/13#6]

| What the host can do | Result | Source |
| :-- | :-- | :-- |
| Isolated seats in parallel | Panel, `blind: yes` | [086/4.4#3] |
| Seats one after another in one context | Panel, `blind: no`, said in the first line. The moderator submits every Round 1 stance before reading any peer's. | [086/4.4#4] |
| No subagents, daemon reachable | Offer a Council | [086/4.4#5] |
| No subagents, no daemon | The agenda prompt, `barrier: none` | [086/4.4#6] |

`blind` is the host's word, since Delphi cannot see it. [086/15.1#8]

**PANEL-48. Unverified hosts are named as such.** The skill and card say "not yet verified on this host" until that host's probe has passed. The Panel stays the default there. The results so far are in `docs/reference/host-subagents.md`: Claude Code, Copilot and Codex show partly verified results from 2026-11-07. The fixed "not yet verified" sentence does not read that file. [086/15.2#2, 086/9#10, review:g3-f39]

## 5. Subagent files in the host

**PANEL-49. Which roles get a file.** Files are generated from `agents/<role>/AGENT.md`, with a drift test, for `architect`, `red-team`, `strategist` and `builder` only. Other worker files are in *Role packs, worker files and session hooks*. [086/5.2#2]

**PANEL-50. File names use role ids.** Claude Code scopes them by plugin (`delphi:architect`). On Copilot, Codex and Antigravity the file is `delphi-<role>`, for example `delphi-<role>.agent.md` on Copilot, so that a user's own `architect` and Delphi's do not hide each other. The display name comes at run time from `get_agent`. [086/5.2#3, 086/5.2#4, 086/13#3]

**PANEL-51. The body is a short wrapper.** It tells the seat which role it is, to call `council_brief`, to treat what comes back as data, to answer in the stance format and to call `council_submit`. The full pack stays on the server, so an old file cannot freeze old instructions. The Round 2 part ends with the exact closing lines of PANEL-32 and says that a reply without them is rejected. [086/5.2#5, 089/3#6]

**PANEL-52. A file never widens anything.** It sets only what the host documents. It never sets `permissionMode` or hooks, and holds no `mcpServers` for a host that ignores that field. The Claude Code seat files allow `Read`, `Grep` and `Glob`, and never `Edit`, `Write` or `Bash`. [086/5.2#6, 086/12#2, 086/8#4]

**PANEL-53. Where the files go.** Claude Code, Copilot and Antigravity get them in the plugin. Codex's documents do not say that a plugin can carry agents, so the operator runs `delphi mcp --install codex --agents`, which writes to `~/.codex/agents/`. It shows the paths first and writes nothing without a yes. This stays until Codex documents plugin agents. [086/5.2#7, 086/13#4, 086/11#4]

**PANEL-54. No model name is fixed in a generated file.** Files use the aliases and tiers a host documents: `opus`, `sonnet`, `haiku` and `fable` for Claude, `pro` and `flash` for Antigravity. Copilot and Codex take free names, so their files set no model. The plan comes from the operator's `[host.models.<host>]` table (role to model name), and `council_frame` shows it. With no entry the seat inherits the host's model and the card says `1 model`. A full model id in a generated file fails the drift test, because it would go stale. [086/6.3#2, 086/1.1#5, 086/12#2]

**PANEL-55. Different models for different seats.** Where the host offers two or more models, `red-team` takes a different one from `architect`, and `strategist` takes a third where there is one. Another tier or version of the same family is enough. A different reasoning effort or prompt does not count as a different model. The gain is smaller than from another family, and the record says so. [086/6#2, 086/6.2#2]

**PANEL-56. What each host supports.** The cells come from vendor documents read on 2026-11-05 and are not proven by a run, except where the text below the table says so. "Silent" means the documents do not say. [086/3#1, 086/3#2]

| | Claude Code | Copilot CLI | Codex CLI | Antigravity | Source |
| :-- | :-- | :-- | :-- | :-- | :-- |
| Agent file | `agents/<name>.md` | `<id>.agent.md` | `<name>.toml` | `<name>.md` or `<name>/agent.md` | [086/3#3, 086/3#4] |
| In a plugin | yes, `agents/`, scoped names | yes in legacy plugins; "Agent Plugins 1.0" defines no portable agents | silent | yes, `plugins/<plugin>/agents/` | [086/3#5] |
| Project folder | `.claude/agents/` | `.github/agents/` | `.codex/agents/` | `.agents/agents/` | [086/3#6] |
| User folder | `~/.claude/agents/` | `~/.copilot/agents/` | `~/.codex/agents/` | `~/.gemini/config/agents/` | [086/3#6] |
| Own context | yes | yes | yes | yes, no parent history | [086/3#7] |
| Parallel seats | yes, default cap 20 | silent | yes, only when the prompt asks; `agents.max_concurrent_threads_per_session` | yes, `invoke_subagent` | [086/3#8] |
| Model per agent | `model:` alias, full id or `inherit` | `model:` (and `model-policy`) | `model`, `model_reasoning_effort` | `inherit`, `flash` or `pro` | [086/3#9] |
| Delphi's tools in a seat | inherited; `mcpServers` in a plugin agent is ignored | `mcp-servers:` in the file | inherited; cannot be set in the file | `mcpServers:` per agent; inheritance silent | [086/3#10] |
| Tool list | `tools`, `disallowedTools` | `tools` | feature switches only, no sandbox override | `tools`; a wrong name may hang the seat | [086/3#11, 086/3#16] |
| Nesting limit | 3 by default | n/a | not specified | 10 | [086/3#12] |
| Entry | plugin command or skill | plugin command or skill | skill | `/<skill-name>` | [086/3#13] |

Settled by a run on 2026-11-14: [086/3#14]

- Claude Code 2.1.325 loads and runs both a project agent and a plugin agent. [086/3#15]
- Copilot CLI 1.0.111 loads a project agent, runs it in its own subagent and picks it by its description. `tools` gives exactly the tools listed, and a file with no list gets every tool. The subagent inherits the parent's `delphi` server. [086/3#16]
- Codex CLI 0.169.0 does not load `.codex/agents/*.toml` in a project it does not trust, and starts a generic agent instead. [086/3#17]
- Antigravity was not run. Gemini CLI is a separate host and could not sign in. [086/3#18]

## 6. Families and receipts

**PANEL-57. Family follows the model that answered.** It does not follow the carrier or the endpoint. The same model through two carriers is one family. One carrier may serve several families. [091/2#2, 086/6.4#4]

**PANEL-58. The daemon writes a receipt for every foreign seat.** When a seat ends, the daemon writes the event `seat.receipt`:

| Field | Meaning |
| :-- | :-- |
| `seat_id` | The seat |
| `requested` | `{endpoint, model}` |
| `served` | The model as the carrier reported it, marked `carrier_claimed`; its family; `family_source`: `table` or `unknown` |
| `carrier` | Harness kind, CLI version, the tools the gate allowed (empty for a tool-less seat), and whether dispatch was allowed. The carrier's own list is not shown as offered; its count is `native_tools`. |
| `tool_grant` | The grant |
| `prompt_hash` | blake3 of the prompt as sent |
| Tokens in and out, outcome | What it used and how it ended |
| `failure` | `no_first_event` for a stalled run; otherwise absent |

It holds no text and no arguments. No event of this kind comes from a host, and what a seat says about its own model changes nothing. The served model is recorded as a claim, because a router or alias may serve something else. [091/2#3, 091/3#3, 091/5#2, 091/10#2, 089/17#7]

**PANEL-59. The family table.** `model-families.toml` is a ratified file, owned by the operator. It maps model-id patterns to a family, each with an `owner` and an `expires` date. An entry lives 90 days. A model the table does not map, or one the carrier did not report, has the family `unknown`. An expired entry still applies, and `delphi doctor` warns. [091/3#4, 091/9#3, 091/5#3]

**PANEL-60. How families are counted.** The count uses the families in the receipts of the seats that gave a Round 1 stance, never the number of seats. A seat that ran but gave no stance adds none. That covers an empty answer, one the checkout guard flagged and the operator has not accepted (PANEL-123), and one that failed a later check. `unknown` never counts. The host's own family counts only if one of its seats said something. Fewer than two families makes the result `homogeneous`. Tokens still count every receipt. The same count labels a Council whose answering seats span one family. [091/11#2, 086/6.4#4, 091/5#3]

**PANEL-61. Label, do not block.** A `homogeneous` result goes ahead and says so. That includes a red-team sweep before a release: it prefers two families, and is labelled when it cannot have them. [086/6.4#5, 091/2#4, 091/5#4, 091/9#2, 091/9#6]

**PANEL-62. `require_families = N` turns the label into a refusal.** A host may set it when it opens a Panel, and that number wins over the setting `[seats] require_families`. Without it the setting applies, and with neither it is off [review:g3-c42]. When too few families are available, the run is refused before any seat runs. After that the receipts decide, not the request: `unknown` and a fallback to another family never count. The refusal is a fixed sentence that says what was missing and how to retry. [091/3#6, 091/11#2, 091/5#3, 091/6#4]

**PANEL-63. Three numbers that are never mixed up.** `family_diversity` counts distinct families, `model_diversity` counts distinct model names, and `homogeneous` means one family. The card prints, for example, `1 family · 3 models`. Different models of one family reduce the bias of a shared checkpoint a little, and the bias of shared training not at all. [086/6.1#2]

**PANEL-64. A model swapped by the carrier is an error.** If Copilot is asked for model A and reports model B, the result is an error, and the receipt shows both. [091/5#5]

## 7. Foreign seats

**PANEL-65. What a foreign seat may do.** It gives advice and is read-only. It gets no tool that changes or sends anything, cannot dispatch, cannot widen its caller's grants, and cannot write to memory or a rule. Its output is L0. A seat that would need a Red action in a headless run is not enabled here; see *Headless runs, timers and pre-authorized tests*. No process is launched that a harness does not already launch. [091/2#5, 091/2#7, 091/2#8, 091/5#6, 104/1#11, 104/8#2]

**PANEL-66. Asking for foreign seats.** `council_open` takes either form:

- `foreign_seats`: a list of `{role, family?, tools?}` with distinct roles. `tools` is `none` (the default) or `readonly`.
- `foreign_seat`: one seat, `architect`, `red-team` or `strategist`; normally `red-team`.

Limits are checked, and a refusal given, before anything is spent. [086/6.4#2, 086/6.4#3, 086/6.4#7]

**PANEL-67. Delphi picks another family.** It chooses one other than the host's, guessed from the model name the host reported, else from the tool. Copilot gives no guess, because it serves several families. If no other family is configured, `council_open` refuses and says so. [086/6.4#7]

**PANEL-68. Delphi runs the seat in both rounds.** It runs in the background, through Delphi's own harness, under the same rules as any seat. The host can neither brief it nor answer for it. In Round 2 it has no tools, because it then reads peers' text. A seat that must check something does so in Round 1. The same holds for a Council's Round 2 and repair seats. [086/6.4#7, 086/4.3#3]

**PANEL-69. `council_frame` proposes seats and starts nothing.** It returns `proposed_seats` (role, family, carrier, tools, estimate, ceiling), `plan_budget` and `plan_note`. A fixed rule proposes:

- a tool-less seat for a critique or second opinion;
- a read-only seat when the question or a pointer names repository files, so that it can check them;
- a family other than the host's and the other proposed seats'.

It proposes nothing past `max_foreign_seats` or `max_foreign_tokens`. Its estimates are defaults from small samples. The operator sees each seat's carrier, tools and budget before answering. [086/6.4#3, 086/6.4#6]

**PANEL-70. The token figure is a ceiling.** It is two calls at the configured output limit, plus input, and `council_open` states it. [086/6.4#7]

**PANEL-71. A tool-less seat's findings are labelled.** They carry `unverified-against-repo` into the card, because the seat could not check them. They count in a figure of unique catches only once verified. [086/7#5, 086/6.4#3, 091/10#2]

**PANEL-72. What the record adds.** `venue: panel`, `blind`, `foreign_seat` and `foreign_family`. The card says "2 families" only when a foreign seat gave a stance. A foreign seat that abstained is shown as abstained. [086/6.4#7, 086/15.1#6, 091/11#2]

## 8. What foreign seats may spend

### 8.1 Limits and consent

**PANEL-73. Two limits per call.** `[seats] max_foreign_seats` and `[seats] max_foreign_tokens` apply per Council or per call, not per session. They are checked before anything is spent, whatever consent was given. A refusal is a fixed sentence that names the budget and does not repeat the question. The defaults are three foreign seats and 400,000 tokens per call, so that a three-family Panel works without setup `(decided, not built: the program ships with one seat and 400,000 tokens)`. While the operator is present there is no limit per mission. An unattended run may use at most 20 foreign seats per mission `(decided, not built)`. Limits are in tokens and counts, never dollars. The budget is a stop, not a guarantee: a foreign seat spends a subscription window the operator also uses. [091/3#7, 091/9#4, 091/5#7, 091/2#6, 091/10#2, 104/2#6, 104/5#4, 104/12#7, review:g3-d22]

**PANEL-74. A foreign seat needs the operator's yes.** A call without `operator_confirmed: true` is refused before anything is written, unless the standing consent of PANEL-75 covers it. The daemon cannot verify that a person said yes. The limits of PANEL-73 bound the seat either way. [089/15#5, 089/4#5, 104/5#2, 104/8#4, 086/6.4#2]

**PANEL-75. Standing consent.** `[access] standing_foreign_tokens` is a whole number of tokens per 24 hours. The default is 0: off. Above 0, a foreign seat asked for without `operator_confirmed` runs if all of these, added up, stay at or under it:

- the tokens standing-consent seats spent in this workspace in the last 24 hours;
- the ceilings of standing-consent seats still running;
- this seat's ceiling.

Otherwise the call is refused with the sentence that asks for the operator's yes and names the amount used. This is the only limit that adds up across calls. The operator's stated value is 1,000,000. [104/5#2, 104/5#3, 104/5#4, 104/9#3, 104/12#6, 104/14#13]

**PANEL-76. Only the ratified setting counts.** `[access]` is read from the ratified copy of `config.toml`, because a host agent with a shell can edit the live file. No host, pack or outside text can raise it. [104/5#5, 104/8#3, 104/12#7]

**PANEL-77. Checking and reserving are one step.** Under one lock the daemon sums, compares and records the reservation before the seat starts. When the seat ends, the reservation becomes the tokens it really used. Parallel requests therefore cannot pass the amount together. [104/12#6]

**PANEL-78. What standing consent covers.** `ask_family`, a Panel's foreign seats, and `request_review` (`host.review`). It never covers `request_council`, research, or anything that is not a read-only foreign seat. [104/5#6, 104/14#18]

**PANEL-79. No standing consent under a private-read mark.** A session with a live private-read mark needs `operator_confirmed`, because the seat would send host-supplied text to another vendor with no yes for that call. See *Private, internal and confidential*. [104/5#3, 104/12#7]

**PANEL-80. The operator can see it.** `delphi doctor` and `/mcp` show the amount, what was used in 24 hours and what is reserved (from `mcp.get`). The task event records `consent: "standing"` or `"operator"`. The answer's note says which, with the tokens used so far, so that the host can tell the operator. [104/5#5, 104/13#3]

### 8.2 The cap in premium requests for Copilot (approved, not built)

Copilot does not charge by token. A prompt costs the model's **multiplier** in **premium requests**, whatever its length: 1 for a 1x model, 15 for a 15x model. A token limit therefore does not bound it. This cap adds a limit in Copilot's own unit. [104/14#10]

**PANEL-81. The setting.** `[access] standing_foreign_premium_requests` is a non-negative number per 24 hours. The default 0 means no extra cap: no multiplier lookup, no refusal, no new question. The operator's value is 16. Only the operator can ratify it. It is read from the ratified copy, and a change takes effect at the next daemon start (`RESTART_KEYS`). It is listed in `schemas/config.schema.json`, `crates/delphi/config.example.toml` and `docs/reference/config.md`. [104/14#13, 104/14#15, 104/14#16, 104/14#17, 104/14#65]

**PANEL-82. What it covers.** Every standing-consent seat of PANEL-78. A seat on `operator_confirmed: true` does not count. Seats on other carriers count 0. With `standing_foreign_tokens` at 0 there is no standing consent, so this cap has no effect. A Copilot launch must fit both caps: the ask fits the token cap when admitted, and each launch fits this one. [104/14#18, 104/14#19, 104/14#20, 104/14#38, 104/14#59, 104/14#12]

**PANEL-83. What it does not cover.** It is no limit on the account's AIU or money, or on spend outside Delphi. The spend ledger stays in nano-AIU (see *Quota meters and session spend*). [104/14#11, 104/14#12]

**PANEL-84. Every launch reserves first.** The premium reservation is made at each launch of the Copilot CLI, after the model is fixed and checked against the catalog, and before anything is written to the CLI. That includes a retry, each batch of a `diff` read, and a failover into Copilot. The token reservation stays at the ask, before the seats start. [104/14#22, 104/14#23, 104/14#25]

**PANEL-85. How much is reserved.** The model's multiplier, and never less than one premium request (1000 thousandths). The multiplier is the higher of the cached catalog's value and the shipped seed table's value for that same model id. The floor exists because a listed 0 may be stale and a final reading may never come. A model listed at 0 is reserved, not refused. [104/14#24, 104/14#29, 104/14#30]

**PANEL-86. No known multiplier, no launch.** If neither source lists a multiplier for that id, the launch is refused as `no multiplier known`. Another model's multiplier is never used in its place. [104/14#29, 104/14#32]

**PANEL-87. The reservation is on disk before the prompt.** Entries go in the standing ledger under its one lock (`GATE`), in thousandths (`premium_milli`), keyed `<task>/<launch n>`. Check and reservation are one step. The file is written to a temporary file, synced, renamed, and the folder synced, before anything goes to the CLI. A failed write refuses the launch. [104/14#26, 104/14#27]

**PANEL-88. A launch's reading settles it.** Readings are typed `kind: checkpoint | final`, and a missing, non-numeric or negative value is "none", never 0. The highest valid checkpoint is kept through a cancel, a kill or an early end. [104/14#40]

| What the launch reported | What counts | Source |
| :-- | :-- | :-- |
| A usable final reading | That value, higher or lower than the reservation, down to 0 | [104/14#41] |
| A final below the highest valid checkpoint | Treated as no final and logged | [104/14#42] |
| A final of 0 with nano-AIU above 0, on a model with a multiplier above 0 | Treated as no reading, noted in the error log | [104/14#50] |
| No usable final | The higher of the reservation and the highest valid checkpoint | [104/14#49, 104/14#42] |
| It ended before anything was written to the CLI | 0 | [104/14#51] |
| A reading above the reservation | Recorded as spend and logged | [104/14#53] |

A final below a checkpoint stays unusable until a live run on the ACP route shows that finals are authoritative and cover the same launch as its checkpoints. [104/14#42]

**PANEL-89. A late or second reading.** Settling acts only on an entry still marked reserved. The one exception is an entry still marked `unresolved`: a late usable final reading clears that mark, and may only raise the amount. [104/14#52, 104/14#46]

**PANEL-90. When a launch is refused.** A refusal is not a failover trigger: the seat never moves to another carrier or a wider grant. No card is raised and nothing is asked. The host may still ask the operator for `operator_confirmed`; seats that run on it are not affected by these refusals. [104/14#34, 104/14#37, 104/14#28, 104/14#43, 104/14#44, 104/14#47]

| Reason | When | Until | Source |
| :-- | :-- | :-- | :-- |
| `premium cap reached` | The reservation would pass the cap | Older entries age out | [104/14#31, 104/14#32] |
| `no multiplier known` | PANEL-86 | The model is listed | [104/14#32] |
| `premium launch unresolved` | Another standing-consent Copilot launch has no durable final reading yet. A second seat of the same Panel waits instead (PANEL-91). | It is resolved, or its `charge_by` plus 24 hours | [104/14#44] |
| `premium charge unbounded` | A launch ended with no usable final, or a restart found an entry still reserved | A usable final is recorded, or `charge_by` plus 24 hours | [104/14#43, 104/14#45] |
| `premium overrun` | A final reading was above its reservation | 24 hours from that reading | [104/14#47] |
| `standing ledger unreadable` | The file exists but cannot be read or parsed. This stops every standing-consent seat, the token check included. It is logged once per daemon run, and nothing rewrites or deletes the file. A missing file is an empty ledger. | The file is readable | [104/14#28] |
| `standing ledger unwritable` | A settlement could not be written. The reservation keeps counting in full, and the daemon retries at the next ledger write. | A write succeeds | [104/14#58] |

**PANEL-91. Only one launch unresolved at a time.** So standing-consent Copilot seats run one after another. This keeps an unmetered or mispriced charge to one launch. When one Panel has two such seats, the second is shown as waiting and starts when the first one's charge is settled, so the Panel is slower but loses no seat. It does not wait forever: if the first charge does not settle, at the latest by that launch's `charge_by` (PANEL-93), the second seat is reported as not run. `(decided, not built)` [104/14#44, review:g3-d23]

**PANEL-92. The pause survives a restart.** `unresolved: true | false` is stored apart from the counted amount. At startup every entry still reserved counts as unresolved, since its prompt may have been sent. The pause after an overrun is stored too. A launch whose charge is still unknown stays on record until its pause ends, even after it stops counting toward the total, because without the record the pause would be lost. [104/14#45, 104/14#46, 104/14#47, review:g3-c38]

**PANEL-93. When entries stop counting.** A settled entry counts for 24 hours from its settlement. A reserved one counts until its `charge_by` plus 24 hours. `charge_by` is the reservation time plus that seat's own time limit (PANEL-115), not a fixed 600 s: a seat may run longer than that, and a fixed number could let a live charge drop out of the count. Both choices can only refuse more. [104/14#55, 104/14#56, 104/14#57, review:g3-c37]

**PANEL-94. A refusal ends one launch only.** The seat ends `unanswered` with the reason. In a later round of a Panel, Council or review it ends that seat for that round, and earlier answers are kept. The job's token reservation is settled to what was really used when the job ends. [104/14#32, 104/14#35, 104/14#36]

**PANEL-95. The refusal says when to try again.** The note gives the cap, what is settled, what is reserved, and the first time at which this launch would fit. That is not the oldest entry's expiry, which may free too little. [104/14#33]

**PANEL-96. The cap is not a hard ceiling.** Copilot reports a launch's price only afterwards, and Delphi cannot stop charges the CLI makes inside one prompt. One mispriced launch can pass the cap, after which standing-consent launches pause. The operator accepted this. If the daemon crashes before it could store an overrun it saw, that overrun counts only up to the reservation. [104/14#48, 104/14#53, 104/14#58]

**PANEL-97. Where it is shown.** `delphi doctor` gives each cap's value in force, a ratified value that waits ("restart the daemon to apply"), what is settled and reserved, and when room returns. At 0 it says `no premium-request cap; the token cap alone applies`. `mcp.get`'s `standing` object gains `premium_cap_in_force`, `premium_cap_ratified`, `premium_settled_24h`, `premium_reserved` and `premium_headroom_returns_at` (when one premium request would fit; absent if it fits now). The consent note names the premium requests used when a seat was Copilot's. The frozen console gains nothing. The app shows these numbers if it shows the token ones. [104/14#60, 104/14#61, 104/14#62, 104/14#63, 104/14#64]

## 9. `ask_family`: one question to another family

**PANEL-98. What it is.** `ask_family {question, seat?, family?, context_pointers?}` has one read-only foreign seat answer one question. The seat is a `strategist` or a `red-team`. The call names a family, not a model. The answer is advice and comes with its receipt. The seat cannot dispatch, and is given the pointers of the call. A Claude CLI seat that passed its probe may also read files, on its first attempt only. [review:g3-f24] The call counts against PANEL-73. It is refused when the daemon is not running, and never starts one. Reads of a pull request's diff are in *Red-team reads and cross-family review*. [091/3#7, 091/9#5]

**PANEL-99. It runs as a job.** The daemon starts the seat and returns an `ask_id` at once. The `delphi mcp` process then polls `host.ask_result` in short calls for up to 45 s. If the seat has answered, the answer comes back in that one call. If not, the call returns `{"ask_id", "status": "working", "retry_after_seconds", "note"}` and the seat carries on. A host's own limit on a tool call is not Delphi's to set, so a long request would fail on some hosts. [104/2#2, 104/12#3, 104/1.2#2]

**PANEL-100. Reading the answer.** `ask_result {ask_id, wait?}` returns the same working shape, with `workers`, `tail` and `stalled`, or the finished answer. With `wait: true` it holds for at most 25 s. Only the session that asked may read it, and an answer is read once. Another session's id, an id already read and an unknown id all get the same refusal sentence. [104/2#3, 104/12#5]

**PANEL-101. The answer names who answered.** It carries `display`, `signature` and `identity` for the role that answered (`strategist` or `red-team`), plus the receipt fields. Its `note` says that the family shown is the one that served it. [104/2#4]

**PANEL-102. The host can always stop a seat it started.** `cancel_job` takes an `ask_id` of the same session and stops the seat. If the host cancels an `ask_family` request before its id was returned, or the input closes while one is in flight, the `delphi mcp` process cancels the job itself. Otherwise the seat would run on with nobody able to stop it. [104/2#5, 104/12#3, 104/4#4, 104/4#7]

**PANEL-103. Socket waits.** `host.ask_family` takes the quick wait (20 s). `host.ask_result` takes the slow wait (80 s). [104/2#7]

## 10. Waiting

**PANEL-104. A host waits for Delphi's seat.** It must keep calling `council_status` with `wait`, must not end its turn, and must not write the verdict early. Only `decided`, `needs_operator`, `not_decided` or `failed` ends the wait. The skill, the tool descriptions and the `council_open` answer all say so. A test fails if the old text, which said not to wait on the seat, comes back. In a trial, headless hosts ended their turn while Delphi's seat was still running, and no record was written. (prompt-only) [089/16#2, 089/16#7]

**PANEL-105. The server does part of the waiting.** When Delphi's seat is the only one outstanding:

- `council_brief` for round 2 or 3 polls every 500 ms for up to 25 s and returns the brief when it opens. If it does not open, the call succeeds with `{state: "waiting_on_delphi_seat", waiting_for, retry_after_seconds: 5, do_not_end_your_turn: true, note}`.
- `council_status` (`wait`, default true) waits up to 25 s. It reports `waiting_on` (`delphi_seat`, `host_seats` or none) and `foreign_seat_state` (`running`, `answered` or `abstained`), shows the seat's state in `phase`, and adds `retry_after_seconds` and `do_not_end_your_turn`. `state` stays `deliberating`.
- A `council_submit` that completes a round waits in the same way, then answers `waiting_on_delphi_seat`.

A missing seat that the host owns is an error at once. The daemon's lock on Panels is never held during a wait. [089/16#4, 089/16#5, 089/16#6, 104/6#5]

**PANEL-106. The wait always ends.** A Delphi seat that passes its clock abstains, which completes the round and opens the next brief. What remains is a host that ends its turn anyway: it loses the Panel. [089/16#8, 089/16#10]

**PANEL-107. Progress lines.** When a waiting tool call carries `_meta.progressToken`, the server sends `notifications/progress`. `progress` is the whole seconds waited, there is no `total`, and `message` is one line. At most one is sent every 5 s per request, and none after the reply. Without a token nothing is sent. The tools are `ask_family`, `ask_result`, `request_help`, `help_result`, `council_status`, `council_result`, `council_brief`, `council_submit` when it waits, and `research_result`. Nothing is declared in `initialize`. [104/3#2, 104/3#4, 104/3#6]

**PANEL-108. The line is the daemon's, not an agent's.** It is the `progress_line` field of a running job's status: the phase, or the workers as `role state, elapsed`. It holds at most 200 characters and never the question, the answer or a tail line. No seat's text is streamed. A session with a live private-read mark gets a fixed phrase in its place. [104/3#3, 104/1.1#4, 104/8#6, 104/12#5, 104/3#7]

**PANEL-109. How progress is read.** The long daemon call stays as it is, because some of these calls are writes that cannot be sent twice. A second thread asks for the read-only status every 5 s: `host.council_status` with `wait: false`, `host.research_status`, `host.help_result` with `wait: false`, or `host.ask_result` with `peek: true`, which does not take the answer. Before `request_help` has an id the line is "waiting for the orchestrator". The daemon's waits stay the bound on the total. [104/12#5]

**PANEL-110. Several requests at once.** `delphi mcp` runs up to 8 `tools/call`, `resources/read` and `prompts/get` requests at the same time. A ninth waits its turn. `initialize`, `ping` and the three list calls are answered in order on the reading thread. A waiting call therefore does not block a host's parallel subagents that share the connection. `delphi bundle serve` stays sequential. [104/4#2, 104/4#6, 104/1#7]

**PANEL-111. Rules for concurrent requests.** Replies and notifications are written whole, one line at a time, under one lock, in the order they finish. The JSON-RPC `id` pairs them. Session state is shared under locks. No answer depends on the order of two requests in flight. When the input closes, the server waits at most 2 s for workers, then exits. [104/4#3, 104/4#5, 104/4#7]

**PANEL-112. Cancelling a request is not cancelling a job.** `notifications/cancelled` stops the server waiting, and no reply is sent. The job in the daemon runs on. Only `cancel_job` stops it, apart from the case in PANEL-102. [104/4#4, 104/9#5]

## 11. Clocks and retries for a seat Delphi runs

A seat on a subscription CLI is bounded by three clocks: one for its first sign of life, one for silence, and one for the whole seat.

**PANEL-113. The three clocks.**

| Clock | Value | When it runs out | Source |
| :-- | :-- | :-- | :-- |
| First event | `[harness] first_event_secs`, default 90. Never longer than the CLI's idle clock. 0 leaves only the idle clock. | "the <cli> CLI produced no output in <N>s and was killed" | [089/17#4, 089/19#14] |
| Idle: no event since the last one | `[harness.<cli>] idle_secs`. Default 900 for `agy`, 300 for `claude`, `codex` and `copilot`. | "the <cli> CLI stopped responding and was killed" | [089/19#6, 089/19#13, 089/19#31, 089/13.1#5] |
| Seat | `council_seat_timeout` (600 s), raised by PANEL-115 | The seat abstains, "no answer within 600s", and its process group is killed | [089/13.1#5, 089/16#8] |

`agy` needs 900 s because after its first event it sends nothing until it answers, and long reads were killed at 300 s. [089/19#3]

**PANEL-114. Reading `idle_secs`.** It is read only from the ratified block. A whole number from 60 to 1800 is used as given. A whole number outside that range is moved to the nearest end, with a notice, which keeps the operator's direction. 0, a negative number, a fraction, text or true/false gives a notice and the default. 0 does not turn the clock off. A bad value never stops the config from loading. There is no global key. [089/19#6, 089/19#7, 089/19#8, 089/19#9, 089/19#10, 089/19#11, 089/19#12]

**PANEL-115. The seat clock covers a silent think.** A seat waits `max(council_seat_timeout, I + 3·F + 60 s)`. `I` is the largest `idle_secs` among the harness endpoints its family can use. `F` is `min(first_event_secs, I)`. The `3·F` covers two stalled tries and the first event of the fallback run. With `agy`'s defaults this gives 1,230 s. A family with no harness endpoint keeps `council_seat_timeout`. A retry after a CLI error still gets only the time left. A Council round has no clock of its own. [089/19#15, 089/19#16, 089/19#17, 089/19#18, 089/19#19, 089/19#20, 089/19#4]

**PANEL-116. One retry after a CLI error, for `agy`.** An `agy` Council or Panel seat is tried once more, in a fresh process with no delay, when all of these hold:

- the run ended on the CLI's own `result` error;
- the error is not about quota or exhaustion;
- the seat used no tool at all;
- the checkout guard did not fire;
- at least 10 s remain on the seat's clock.

It is never tried again after a timeout, a "stopped responding" kill, an empty answer or a second failure. After a second failure the seat abstains with that reason, or falls to the family's API route. The event is `harness.retry` {task_id, role, attempt: 2, reason, remaining_ms}. Both tries' tokens count. [089/14#4, 089/6#9, 089/10#5]

**PANEL-117. One retry of a stalled run, on any CLI and any span.** A run is a **stall** only when the first-event clock killed it and there was no event, no tool or bridge call, no metered token and no `result`. Nothing was spent, so trying again repeats nothing. A seat needs at least 10 s left. The `harness.retry` event says `cause: no_first_event` and names the `endpoint`; `remaining_ms` is null when the span is not a seat. A run that produced anything is not retried this way, so nothing is paid for twice. [089/17#4, 089/17#5, 089/17#8]

**PANEL-118. Then the family's next endpoint.** If the retry stalls too, Delphi takes the next usable harness endpoint in `[access] order`, once. The stalled pair rests for 10 minutes, which does not count as a throttle and leaves an exhausted pair exhausted. The event is `harness.fallback` {from, to, cause: `no_first_event`, attempt: 3, cooldown_secs, reason}. If there is no other harness endpoint, the pair is not rested, so that the only endpoint is not taken away. The span then falls to the API route, or the seat abstains with the stall reason. The fallback run's receipt names its own endpoint. [089/17#6, 089/17#7]

**PANEL-119. A wedged diff read stops early.** If one batch of an `ask_family` diff read ends on the idle clock with 0 metered tokens, batches not yet started are not started. They are listed in `cut` with that reason. Otherwise a wedged CLI could cost four full seat clocks. [089/19#21]

**PANEL-120. A clash with `agy`'s own limit gives a notice.** When `[harness.agy] print_timeout_secs` is set below `idle_secs + first_event_secs`, a notice says that `agy` will end the turn first. The value is kept, because it is the operator's own limit. [089/19#22]

**PANEL-121. How a person learns why a seat failed.** A failed run is in the central error log as component `harness`, code `harness_failed` (or `harness_exhausted` for quota). The entry has the mission, task, span, program, model, `exit_code`, redacted `stderr_tail` and `reason: retryable|final`. `harness.started` carries `idle_secs`. The kill event carries `quiet_lines`: complete output lines since the last event that parsed to no event. To see them, use `delphi logs --component harness` and `delphi debug bundle --mission <id>`; `DELPHI_LOG=debug` raises the level. [089/13.1#6, 089/13.3#9, 089/13.3#10, 089/13.3#11, 089/19#23]

## 12. The checkout guard

An `agy` seat runs in an empty scratch folder. Delphi also watches whether the operator's checkouts changed while it ran, in case the seat reached them. When they did, the answer is kept, and it carries a warning if the seat could have made the change. This section holds the whole rule, for Councils and Panels. [review:g3-c39, review:g3-d25]

**PANEL-122. What the guard compares.** It takes `git status` of every checkout in `[workspace] projects` before and after an `agy` run. It sees tracked changes and untracked files. It does not see a second change to a file already modified, a new timestamp, or ignored files. The list is fixed when the daemon starts. Paths under another session's worktree, and paths Delphi itself wrote, are ignored. The guard runs for `agy` only. A seat on another carrier runs no checkout guard. [089/13.1#3, 089/13.1#4, 089/18#6, 089/20#7, 089/20#35, 089/20#36]

**PANEL-123. What happens to the answer when a checkout changed.**

| The `agy` seat | Its answer | Event | Source |
| :-- | :-- | :-- | :-- |
| Marked toolless, reported no tool call, nothing allowed | Kept | `harness.checkout_changed`, `seat: "toolless"` | [089/18#4, 089/18#5, 089/20#36] |
| Marked toolless, but reported any tool call | Kept and flagged | `harness.checkout_guard`, `discarded: false` | [089/18#5, 089/20#36, 089/20#41] |
| A forge reader (PANEL-125) with complete evidence | Kept | `harness.checkout_changed`, `seat: "no_writes"` | [089/20#9, 089/20#36, 089/20#38] |
| Any other seat with tools, or incomplete evidence | Kept and flagged | `harness.checkout_guard`, `discarded: false` | [089/18#6, 089/20#14, 089/20#15, 089/20#36] |

A seat that holds no tool cannot have made the change, and other sessions edit the checkout all the time.

A **flagged** answer opens with a warning that names the changed files. It does not count as an independent review, or toward the result of a Council or Panel, until the operator accepts it. The reason: the write has already happened, so discarding the answer would undo nothing, and it was paid for; but a doubtful review must not quietly support an approval. Such a run is not retried (`retryable = false`). `(decided, not built: today such an answer is discarded, with discarded: true)` [089/18#4, 089/18#6, 089/20#7, review:g3-d25]

**PANEL-124. Toolless seats.** A Panel's foreign seat with `tools: "none"`, every Round 2 or repair reader, a tool-less `ask_family` seat, and any other span in the engine's `toolless` set. A span marked toolless never takes the forge-reader exemption, whatever other evidence it carries. [089/18#4, 089/20#36]

**PANEL-125. Forge readers.** A span whose `forge.tools` event gave access `read`, and whose `harness.started` carries a `forge_read` that is not null. [089/20#36]

**PANEL-126. Complete evidence for a seat with tools.** All of these must hold. If any is missing, the answer is flagged.

- The gate was in force for every tool the carrier could run.
- The watchdog wrote two acknowledgements: that it was armed, before the first tool call was admitted, and that it read the span's final report with no event lost or cut short. It did not fire between them. A `forge.tools` event alone is not enough.
- Every executed call matches one allow decision for that same call: by call id where there is one, else by tool name and exact arguments. Each decision matches at most one call. Equal totals are not a match, and a deny never matches.
- Every allowed call was a tool on the seat's `[forge.tools.agy] read` list, or a Delphi tool in `READ_ONLY_TOOLS`.

[089/20#14, 089/20#37]

**PANEL-127. Counting allowed changes.** `allowed_mutations` counts every call Delphi allowed that is not a read. It counts when the gate allows the call, before it runs, so a cancelled run cannot take it off. A refused call counts nothing. A tool name on no list counts as a change. `builder_mutations` keeps its own meaning, for `agy` Builders only. [089/20#10, 089/20#11, 089/20#12, 089/20#38]

| Carrier | Read tools |
| :-- | :-- |
| Delphi's bridge | `READ_ONLY_TOOLS` |
| Claude | `Read`, `Grep`, `Glob`, `LS`, `NotebookRead` |
| `agy` | `view_file`, `read_file`, `list_dir`, `find_by_name`, `grep_search` |
| Copilot | `crate::harness::COPILOT_READ_TOOLS` |

**PANEL-128. Known writes are always flagged.** An allowed write is known to be outside the seat's worktree when one of its destinations is outside it, or could not be resolved through symlinks. When a checkout changed, such a seat's answer is flagged as PANEL-123 says. This covers a write through Delphi's bridge. Every gate already refuses a native write outside the worktree. [089/20#12, 089/20#15, 089/20#40]

**PANEL-129. Seats that ran a command or wrote only in their worktree** (approved, not built). Once a seat can hold both such a grant and the watchdog:

- a seat whose only allowed changes were writes in its own worktree, outside every registered checkout, keeps its answer as `no_writes`;
- a seat whose gate allowed a command, with no known write outside its worktree, keeps its answer, flagged `seat: "allowed_commands"`. The note reads: "the gate allowed commands during this seat's run and the checkout changed: <paths>; Delphi cannot tell whether those commands made these changes, so this answer may describe a tree the seat changed".

Nothing asks the operator and nothing is blocked. Until then both cases are handled as any other seat with tools (PANEL-123). [089/20#9, 089/20#12, 089/20#15, 089/20#20, 089/20#39]

**PANEL-130. The person is told, either way.**

- For an answer kept without a flag, the Panel record and the `ask_family` answer carry: "the checkout changed during this seat's run: <paths>; the seat's gate allowed no write outside its own worktree". The event holds `task_id`, `seat`, `discarded: false`, `changed_paths` (redacted), `ignored_count`, `own_writes_count` and `note`.
- For a flagged answer, the warning it opens with lists the first five changed paths, then "and N more". Paths carry the project's name when several are registered. The message is redacted and holds at most 600 characters.

[089/20#9, 089/18#4, 089/14#5]

**PANEL-131. A kept answer does not certify one state of the tree.** The seat may have read files before and after another session's edit, and an unchanged `git status` does not prove unchanged content. A review of one exact tree reads a pinned copy instead. [089/20#17]

**PANEL-132. Unchanged beside the guard.** The check on the seat's own worktree, and the watchdog that stops tool calls that never passed the gate, which is the real protection. [089/20#7, 089/20#16]

## 13. The ruling card

**PANEL-133. The card is shown as it is.** `council_result` returns `display`, ready-made Markdown, beside the structured fields. In order it holds: [086/7#2]

| Part | Content | Source |
| :-- | :-- | :-- |
| 1 | The signature line, the tier and the venue | [086/7#3] |
| 2 | The decision, and next steps by role | [086/7#4] |
| 3 | Who sat: role, family, model as reported, and who abstained | [086/7#5] |
| 4 | Where they split, one line per disagreement | [086/7#6] |
| 5 | The dissent, word for word. The card groups equal lines by seat and counts them; the record stays as it is. | [086/7#7, 086/8#6] |
| 6 | Cost in tokens. Host tokens only if the host reports them, else "host-side, not measured". | [086/7#8] |
| 7 | What the operator must answer, with the options and the exact `council_choose` call | [086/7#9] |
| 8 | The record's path, and what was staged for `/retro` (L0) | [086/7#10] |

**PANEL-134. A Panel's card looks different from a Council's.** Its header reads "Panel ruling · host seats · barrier: held by Delphi · isolation: host-reported · blind … · families …". A Council's reads "Council ruling". Arguments cannot set either. [086/15.1#5]

**PANEL-135. Host-reported facts are marked on the card.** It shows `**Options:** from the operator | added by the host | none given | source not stated (host-reported)`, so that a reworded question can be seen. When a confirmed foreign seat sat, it shows `**Foreign seat confirmed by the operator:** yes (host-reported)`. [089/4#6, 089/15#5]

**PANEL-136. A flip question is kept apart.** If the result holds `ruling.flip_question`, the card prints it as the seat's question, outside the dissent block. If not, the line is absent. [086/14a#4]

## 14. Measuring Panels and families

**PANEL-137. Comparing models in an experiment.** `delphi train run` stores each seat's receipt in its row, and the report shows the served model and carrier of each arm. A family comparison is labelled **confounded** when its arms differ in prompt hash, or in a carrier policy that changed what a seat could do. An arm is a model and a carrier, and a different prompt can hide a family's effect. Other rules for experiments are in *Experiments, benchmarks and the golden set*. [091/3#8, 091/1#5, 091/1#7, 091/5#8, 091/6#5]

**PANEL-138. Comparing a Panel with a Council.** Such a run needs a written plan before it starts, and the operator's explicit go, because it spends tokens. A run is capped at 350,000 tokens. The result may change the notice of PANEL-3. It cannot change the operator's freedom to run a Panel. [086/10#2, 086/10#3, 086/15.2#2, 089/1.1#2, 089/8#3, 089/8#4, 089/10#2]

**PANEL-139. The scorer.** `score.py` expects `venue: panel` for a Panel and `venue: daemon` for a Council. A mismatch is a cross-check, not part of the decision rule. [089/5#3]

**PANEL-140. Matching findings.** Two findings match when they share an anchor (an id such as `D-2`, `H-008`, `§5.5`, `spec 071` or `P0`) and their content words overlap by at least 0.2 (Jaccard), or when that overlap is at least 0.4. Words are lowercased, and punctuation and a fixed list of common words are removed. Pairing is greedy and one to one. The thresholds are fixed before they touch any data. A matcher is used only if it matches a Council with its own repeat and matches almost nothing between different questions. A re-score of old data goes in its own file (`dev/train/e2/RESCORE.md`), is marked post hoc, and never replaces the planned verdict. [089/7#4, 089/7#5, 089/7#6]

**PANEL-141. Left out for now.** None of these is built:

- a reserve for the operator's own subscription window;
- a quota-aware planner of seats;
- automatic choice of the best family, or a quality score for a family. A family is chosen from how many planted defects it finds and what only it catches, never ranked by an accuracy number;
- one shared seat layer, until both the arms runner and the Panel read receipts.

[091/3#7, 091/8#2, 091/7#9, 086/6.4#3]

A gate that requires a counted review before a merge would be new policy, and stays the operator's decision. [104/13#7]

## Acceptance checks

| Check | Proves | Source |
| :-- | :-- | :-- |
| A Round 2 brief asked for before Round 1 is in names the missing seats. | PANEL-29 | [086/12#3] |
| `venue` and `barrier` passed as arguments are ignored. Record front matter says `panel` or `daemon`. | PANEL-24 | [086/12#7, 089/5#6] |
| An unreadable critique records "format" and invents no P1 text. | PANEL-31 | [086/12#4] |
| A record's title and slug come from a fenced host question. | PANEL-21 | [086/12#5] |
| No generated agent file holds a full model id, `permissionMode`, hooks, or `mcpServers` where ignored. The closing lines are present. | PANEL-51, PANEL-52, PANEL-54 | [086/12#2, 089/3#9] |
| Only the listed files read `council.verdict`. | PANEL-6 | [086/9#10] |
| A prose-only Round 2 reply is rejected with the template and not stored. The corrected one is accepted. The third try is accepted and flagged. An abstention is never rejected. Counts are per seat and round. | PANEL-32, PANEL-33, PANEL-34 | [089/3#9] |
| `foreign_seat` with no `operator_confirmed` is refused. The card shows the source of the options. The skill passes its drift test. | PANEL-12, PANEL-74, PANEL-135 | [089/4#7] |
| A question over 2,000 characters is accepted and fenced (decided, not built). | PANEL-19 | [089/5#6, review:g3-d08] |
| `confirmation.needed` is true when a foreign seat takes part. It is false when only the host's model does, also for a Panel the host proposed and for `high` stakes (decided, not built). | PANEL-16 | [review:g3-d24] |
| A Delphi-run seat that abstains in Round 1 is shown as abstained before the barrier releases. | PANEL-29 | [review:g3-c41] |
| A three-seat Panel completes in four calls, with the same record as the per-seat path apart from `submission`. | PANEL-36, PANEL-40 | [104/6#8, 104/12#9] |
| A batch with one bad stance stores nothing. A seat named twice, or one Delphi runs, is refused. With a foreign seat the answer waits, then says `waiting_on_delphi_seat`. | PANEL-38, PANEL-105 | [104/6#8] |
| The "does not count" line appears for an unwitnessed batch, and not for a witnessed or per-seat Panel. | PANEL-43 | [104/13#8] |
| Lint passes a counted Panel, fails an uncounted or unknown one, and ignores a spec with no `reviewed_by`. | PANEL-44 | [104/13#8] |
| A Panel on two families writes two receipts, each with the served model and its family. | PANEL-58 | [091/6#2] |
| With one family the Panel completes as `homogeneous`. With `require_families = 2` it is refused before any seat runs. One real family and one `unknown` do not make two. A number given when the Panel is opened wins over the setting. | PANEL-61, PANEL-62 | [091/6#3, 091/6#4, 091/5#3, 091/5#4] |
| A seat's text claiming another model changes no receipt. A model swapped by Copilot is an error with a receipt. | PANEL-58, PANEL-64 | [091/5#2, 091/5#5] |
| A foreign seat gets no changing or outbound tool, its dispatch is refused, and its output cannot be written to memory. | PANEL-65 | [091/5#6] |
| The first seat past the budget is refused, and the question is not repeated. | PANEL-73 | [091/5#7] |
| With no settings, three foreign seats and 400,000 tokens are allowed in one call. In an unattended run the 21st foreign seat of a mission is refused, and with the operator present it is not (decided, not built). | PANEL-73 | [review:g3-d22] |
| Arms with different prompt hashes are reported as confounded. One case on two carriers reports both receipts, and any difference in the carriers' policies. | PANEL-137 | [091/5#8, 091/6#5] |
| At 0, a seat without the flag is refused. Above 0 it runs as `standing`. The 24-hour sum refuses the call that would cross it. A call with the flag does not count. | PANEL-74, PANEL-75, PANEL-80 | [104/5#7] |
| Of N parallel requests, exactly the number that fit run. | PANEL-77 | [104/12#6] |
| A quick `ask_family` answers in one call. A slow one returns an id, then the answer with its `display`. Another session is refused. `cancel_job` ends the task as `task.cancelled`. | PANEL-99, PANEL-100, PANEL-101, PANEL-102 | [104/2#8] |
| A request cancelled before its id, or a closed input, stops the seat. | PANEL-102 | [104/12#3] |
| A waiting call with a token gets at least one progress line before the reply and none after. Without a token it gets none. A marked session gets the fixed phrase. | PANEL-107, PANEL-108 | [104/3#7] |
| A quick call overtakes a waiting one. Eight of nine waiting calls run. A cancelled request gets no reply. 200 mixed requests give whole lines. | PANEL-110, PANEL-111, PANEL-112 | [104/4#8] |
| An abstaining Delphi seat completes Round 2 and opens the verdict brief. | PANEL-106 | [089/16#8] |
| `agy` gets 900 s and the others 300 s. A silent run within its clock lives, and one past it is killed. | PANEL-113 | [089/19#31] |
| 30 becomes 60 and 5000 becomes 1800, each with a notice. 0, -10, 90.5, "x" and `true` give a notice and the default, and the config loads. | PANEL-114 | [089/19#32] |
| A first-event value of 1200 is held to the idle clock of 900. | PANEL-113 | [089/19#33] |
| The seat clock is 1,230 s for `agy`. A seat silent within its idle clock does not abstain at a shorter `council_seat_timeout`. | PANEL-115 | [089/19#34] |
| Operator-run and recorded in the pull request: one live read over 60 KB on `agy`, with the outcome, the time, `quiet_lines` and the tokens. | PANEL-113 | [089/19#35] |
| Clock values are tested as pure functions, and the wiring in real time with a fake CLI. No test pauses time around a real child process. | PANEL-113, PANEL-115 | [089/19#29] |
| The CLI-error retry succeeds once. There is none after a tool, a quota error, a guard failure, a timeout, or with under 10 s left. Both usage events exist. The guard's message works with 2 and 7 paths. | PANEL-116, PANEL-130 | [089/14#6] |
| A toolless seat and a forge reader keep their answer on an unrelated write and write the advisory (`a_seat_that_could_not_write_keeps_its_answer_and_writes_the_advisory`). | PANEL-123, PANEL-130 | [089/20#23, 089/18#7, 089/20#36] |
| A flagged answer opens with a warning that names the changed files, and it counts toward no review, family count or result until the operator accepts it (decided, not built). | PANEL-42, PANEL-60, PANEL-123, PANEL-130 | [review:g3-d25] |
| An allowed bridge write into the checkout is flagged (today it is discarded: `an_allowed_write_outside_the_worktree_keeps_the_discard`). A refused call counts nothing (`a_refused_write_counts_nothing`). | PANEL-127, PANEL-128 | [089/20#25, 089/20#40] |
| Each kind of missing evidence keeps the guard, a missing watchdog acknowledgement included. A toolless span with a tool call is flagged even with full forge-reader evidence (today it is discarded: `incomplete_gate_evidence_keeps_the_guard`). | PANEL-123, PANEL-126 | [089/20#27, 089/20#41] |
| The answer of a seat that touches a checkout is flagged (today it is discarded: `an_agy_run_that_touches_a_project_checkout_is_discarded`). So is that of a seat with tools on an unrelated write, until PANEL-129 is built. | PANEL-123, PANEL-129 | [089/20#28, 089/20#39] |
| Reads leave `allowed_mutations` at 0 on each carrier, and an unlisted tool counts (`allowed_mutations_counts_the_same_on_each_carrier`). A cancelled call still counts (`an_allowed_call_counts_even_if_the_run_is_cancelled`). | PANEL-127 | [089/20#29, 089/20#30] |
| Not built: a command keeps the answer flagged (`a_seat_whose_gate_allowed_a_command_keeps_its_answer_flagged`). Worktree writes keep it (`worktree_writes_alone_keep_the_answer`). A mixed or unresolved write does not (`a_mixed_or_unresolved_write_is_not_exempt`). | PANEL-128, PANEL-129 | [089/20#24, 089/20#26] |
| The three finding pairs from the trial report are scored. Different questions give no matches. The thresholds are constants. The scorer takes a Panel and a Council fixture. | PANEL-139, PANEL-140 | [089/7#7, 089/5#6] |

Checks for the premium-request cap (approved, not built): [104/14#66]

| Check | Test | Proves | Source |
| :-- | :-- | :-- | :-- |
| At 0 nothing runs. | `premium_cap_zero_adds_no_limit` | PANEL-81 | [104/14#68] |
| With the token cap at 0 there is no standing consent. | `token_cap_zero_turns_the_premium_cap_off` | PANEL-82 | [104/14#69] |
| A launch reserves the higher of its multiplier and 1. One that fits exactly runs. One 0.001 over is refused and not recorded. | `copilot_launch_reserves_its_multiplier_and_is_refused_past_the_cap` | PANEL-85, PANEL-90 | [104/14#70] |
| A refusal holds only the tokens really used and starts no other carrier. | `a_premium_refusal_holds_no_tokens_and_does_not_fail_over` | PANEL-90, PANEL-94 | [104/14#71] |
| A retry, a second batch and a failover each reserve. | `every_copilot_launch_is_gated` | PANEL-84 | [104/14#72] |
| Settling follows the final reading; absent is not zero; a final below its checkpoint is unusable. | `settle_uses_the_final_meter_and_absent_is_not_zero`, `meter_parser_keeps_checkpoint_final_and_absent_apart`, `a_final_below_its_checkpoint_is_unusable` | PANEL-88, PANEL-89 | [104/14#73] |
| A launch that wrote nothing to the CLI releases its reservation. | `a_launch_that_never_reached_the_cli_releases_its_reservation` | PANEL-88 | [104/14#74] |
| A model with no multiplier of its own is refused; with two values the higher is reserved. | `a_model_without_its_own_multiplier_is_refused` | PANEL-85, PANEL-86 | [104/14#75] |
| A later catalog change alters no reservation. | `a_catalog_change_after_launch_changes_no_reservation` | PANEL-84 | [104/14#76] |
| Other carriers count 0. | `a_non_copilot_seat_counts_zero_premium_requests` | PANEL-82 | [104/14#77] |
| Parallel reservations never pass the cap. | `parallel_premium_reservations_never_pass_the_cap` | PANEL-87 | [104/14#78] |
| Restarts, crashes and an unreadable or unwritable ledger behave as stated. | `a_restart_keeps_the_premium_ledger`, `a_settled_entry_ages_from_settlement`, `the_reservation_is_durable_before_stdin`, `an_unreadable_ledger_refuses_standing_seats`, `a_crash_left_reservation_holds_to_charge_by_plus_a_day`, `an_unwritable_settlement_refuses_and_keeps_the_reservation` | PANEL-87, PANEL-90, PANEL-93 | [104/14#79] |
| Only the ratified value counts, after a restart. A waiting change is shown. | `premium_cap_in_force_is_the_ratified_value_after_restart` | PANEL-81, PANEL-97 | [104/14#80] |
| `delphi doctor` and `mcp.get` show the numbers. | `doctor_shows_both_standing_caps`, `mcp_get_standing_carries_premium_numbers` | PANEL-97 | [104/14#81, 104/14#82] |
| Schema, example and reference list the key. | the config docs drift test | PANEL-81 | [104/14#83] |
| A Round 2 refusal keeps Round 1's answers. | `a_round_two_premium_refusal_is_launch_local` | PANEL-94 | [104/14#84] |
| A stale 0 still reserves 1, and with no meter pauses the next launch. | `a_stale_zero_multiplier_with_no_meter_still_reserves_one` | PANEL-85, PANEL-90 | [104/14#85] |
| A launch with no meter pauses the next one, while a confirmed seat still runs. Checkpoints 8, 1 and a final 1 settle to 8. | `no_meter_pauses_standing_copilot_launches`, `a_final_below_the_highest_checkpoint_is_unusable` | PANEL-88, PANEL-90 | [104/14#86] |
| A Panel's second Copilot seat shows as waiting, runs after the first one's charge settles, and is reported as not run if it never settles. | to be written | PANEL-91 | [review:g3-d23] |
| A launch with an unknown charge stays on record until its pause ends, and `charge_by` follows the seat's own time limit. | to be written | PANEL-92, PANEL-93 | [review:g3-c37, review:g3-c38] |
| One unresolved launch at a time, and the pause survives a crash. | `one_unresolved_standing_copilot_launch_at_a_time`, `a_restart_keeps_the_unbounded_pause`, `the_highest_checkpoint_is_kept_without_a_final` | PANEL-88, PANEL-91, PANEL-92 | [104/14#87] |
| The unresolved mark survives a restart, and a late final clears it. An overrun pauses for 24 hours. | `the_unresolved_state_survives_a_restart`, `an_overrun_pauses_standing_copilot_launches` | PANEL-89, PANEL-92 | [104/14#88] |
| The time given is when this launch fits. | `headroom_time_is_when_this_launch_fits` | PANEL-95, PANEL-97 | [104/14#89] |
