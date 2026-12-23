---
id: rewrite-planning-over-untrusted-text
title: "What the orchestrator may read and plan from"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, trust]
---

# What the orchestrator may read and plan from

In Delphi's chat, the operator talks to the `orchestrator`. It answers, plans, and hands work to other roles. To do that well it needs wide context: notes, library claims, earlier sessions, and what its own scout brought back from the web. Much of that text was written by someone Delphi cannot vouch for, and such text may contain instructions meant to steer a model.

This chapter says what reaches the orchestrator, in what form, and what changes once it has read untrusted text. The central idea is that **the gate is on authority, not on reading**. The orchestrator may read what its agents bring back. Reading untrusted text lowers what that turn may do, and nothing in that text can stand in for the operator.

The parts fit together like this:

1. **Retrieval** finds relevant passages for each turn. Trusted ones arrive as text; the rest arrive as pointers.
2. **The reader**, a separate process with no tools, can read the text behind a pointer.
3. **A child** (a role the orchestrator dispatched) returns its result as labelled data, and the turn takes the child's trust tier.
4. **A dispatch** from that turn starts at the lowered tier, and shows a card only when its plan needs one.
5. **A trust decision** by the operator is the only way to raise an item's tier. This part is a plan: its design is unfinished and nothing of it is built.

The two goals are wider and better context than pasting files gives, and a chat in which simple replies carry no more trust risk than a Claude Code session. [058/24#13, 058/24#14]

### Terms

| Term | Meaning |
| :-- | :-- |
| Tier | How far Delphi trusts a text: `L0` `external_untrusted`, `L1` `federated_peer`, `L2` `federated_verified`, `L3` `internal_generated`, `L4` `internal_empirical`, `L5` `user_ratified`. |
| Acting threshold | `L3`. Text at or above it may enter a process that acts, as text. Text below it is called *untrusted* here. |
| Ceiling | The highest tier a turn or span may act at. It starts high and falls to the lowest tier the turn has taken in. |
| Clean turn, tainted turn | A turn whose ceiling is at or above the threshold, and one whose ceiling is below it. |
| Attended chat turn | The orchestrator's turn in the app or in `delphi chat`, launched by Delphi's daemon, with the operator present. |
| Planner | The orchestrator's attended chat turn, seen as the part that decides what to dispatch. |
| Reader | The talk-only process that reads untrusted text. It holds no tools. |
| Pointer | A line written by Delphi that names a passage without quoting it. |
| Child | A role launched by a dispatch. |
| Evaluated plan | The exact list of grants a child will hold, judged before launch by `decide(plan)`. |
| Launch card | The Red approval card shown when that plan needs one. |

The plan object, the launcher and the launch refusals for each carrier are in *Taint, provenance and launching a turn*. How a card is answered is in *Approval tiers, cards and answers*.

## 1. Where these rules apply

**PLAN-1.** These rules govern only turns that Delphi's daemon launches: chat in the app and in `delphi chat`, and spans the daemon runs. They do not govern a host session in which the host's own model speaks as the `orchestrator` (Claude Code, Copilot CLI, agy, Codex). There Delphi only serves tools over MCP and the host's permissions govern. Nothing in this chapter narrows a host session. [058/24.9#3]

**PLAN-2.** In a host session, Delphi's read tools label each passage with its tier. A task that the host sends into Delphi runs read-only. [058/24.9#3]

**PLAN-3.** A harness's own native file reads, made outside Delphi's tools, fall under host parity and are not changed here. See *Security posture and authority invariants*. [058/24.8#6]

**PLAN-4.** Nothing widens beyond what this chapter says. A span offered a tool keeps its launch refusal until the launch gate of PLAN-81 is built, outbound actions stay gated, durable writes stay marked with their taint, and no file declares its own trust. [058/24.2#35, review:g1-d08]

## 2. What a turn is given: retrieval

Retrieval is how context gets wider without pasting whole folders.

**PLAN-5.** Each turn retrieves ranked passages from every store. It uses the existing hybrid search, with its keyword fallback, inside a deadline of 800 ms. [058/24.2#3, 058/24.2#4]

| Store | Note |
| :-- | :-- |
| Ratified home and project memory | |
| Project notes, including `memory/provisional/` and `staged/` | at most 2 provisional passages a turn |
| Library claims | the same rule as any other passage (PLAN-18): text when their recorded tier is at or above the threshold, otherwise a pointer [review:g1-c21] |
| Digests of earlier sessions and handoffs | retrieved at the digest's own tier (PLAN-44) |

[058/24.2#5, 058/24.2#6, 058/24.2#7, 058/24.2#8]

**PLAN-6.** A turn gets at most two passages per document, within a passage budget of about 8,000 characters, which can be configured. What did not fit is named by a count, and `kb_search` pulls more. On demand, `kb_search` returns passage text, subject to PLAN-18 and PLAN-22. [058/24.2#9, 058/24.2#10]

**PLAN-7.** Nothing is ever cut silently. Every budget says what it left out, and the turn is told how to pull it. [058/24.2#2, 058/24.4#12]

**PLAN-8.** What was left out below the threshold is reported by count, store, tier and Delphi id only, never by file name or title. A name is text from the material, so it would put untrusted prose in a prompt. [058/24.8#33, 058/24.8#34]

**PLAN-9.** Retrieval never delays or refuses a turn. No sync, reranker or model call is added in front of the turn. If retrieval fails or times out, the turn runs with no passages and a notice. [058/24.2#11, 058/24.4#4]

**PLAN-10.** Retrieval must not starve the daemon. [058/24.8#29]

- It runs under a bounded concurrency permit. When the permit is saturated, retrieval is skipped at once, with a notice. [058/24.8#30]
- The SQLite busy timeout is well under the deadline, and retrieval can be cancelled between phases. [058/24.8#31]

**PLAN-11.** The query is built only from the operator's own words in this turn, never from tainted earlier output. Very short acknowledgements ("ok", "yes") skip retrieval, or reuse the last untainted query. [058/24.8#32]

### The project layer

The project layer is the text in `memory/agents/<role>/`, `knowledge/` and `context/`.

**PLAN-12.** A span that holds any tool, or that runs a harness with tools, gets no project-layer text, and its ceiling is not lowered on the layer's account. It gets one Delphi-written line that says how many project files exist, by store and tier only. Pasting the layer lowered the span and caused launches to be refused. [058/24.12#8]

**PLAN-13.** A read-only span keeps the layer as labelled data at its folder's tier. Removing it there would take away context that those spans receive without being refused. [058/24.12#6, 058/24.12#9]

**PLAN-14.** The layer's `context/` and `knowledge/` stay indexed, and the count line is present whenever files exist. Indexing `memory/agents/<role>/`, and finding layer files by pointer, belong to retrieval over every store. [058/24.8#35, 058/24.12#10]

**PLAN-15.** Replacing the paste for read-only spans too, with ranked retrieval by pointer, is a later option. It is decided when retrieval over every store is built, and is not settled here. [058/24.12#11]

## 3. Trust comes from Delphi's records

**PLAN-16.** A passage's tier is the tier Delphi recorded for the span that wrote it, or the tier the operator's ratification gave it. A note's own front matter proves nothing, because it is text in a file, and a file cannot declare its own trust. [058/24.2#12, 058/24.2#13, 058/24.3#4]

**PLAN-17.** The record lives in storage owned by the daemon, outside any project checkout or worktree. It binds `(store, note_id, sha256 of the exact bytes)` to `(writing span_id, computed tier)`. A note with no record, or whose hash does not match, reads as `L0` until the operator ratifies it. Records are never backfilled from front matter. [058/24.2#14, 058/24.8#26, 058/24.8#27]

**PLAN-18.** The acting threshold is `L3`. Passages at or above it may go into any turn as labelled text. Passages below it, `L2` included, go into an acting turn only as pointers. PLAN-22 and PLAN-34 say when the attended chat turn gets them as labelled data. [058/24.2#15, 058/24.2#16, 058/24.8#28, 058/24.11#4]

**PLAN-19.** Delphi writes a pointer's label: store, id, tier, date and size. It never contains the note's own title or text. [058/24.2#16]

## 4. The attended chat turn and its reader

The orchestrator keeps its own chat tools: settings by prompt, timers, system inspection, raised decisions, research requests and opening a Council. No other role holds them. So it is not a talk-only role. Until the mid-turn check of PLAN-22 is built, a separate process does the untrusted reading.

**PLAN-20.** The orchestrator's attended chat turn runs as an acting span with its own tools. Text below the threshold reaches it only as Delphi-written pointers or as the labelled data of section 5. [058/24.13#4, 058/24.13#7, review:g1-d09]

**PLAN-21.** When the turn needs the text behind a pointer, Delphi starts the reader: a fresh process with no tools, run under the carrier rules of PLAN-26. The planner may do this through `read_untrusted`, or it may dispatch a child to read by pointer. [058/24.13#8, 058/24.19.2#7]

**PLAN-22.** In an attended chat turn, Delphi's read tools and search results give the orchestrator below-threshold passages as labelled data under section 5, and the turn takes their tier. Its own earlier replies arrive the same way (PLAN-45). Trust is still computed by Delphi and drops with what is read. The cost is that such turns ask more often before a risky action. This is turned on only when the mid-turn trust check is built: the checks of PLAN-38 and PLAN-39, applied to text that arrives during the run (decided, not built). Until then, no read tool and no retrieval returns below-threshold text to the process that holds tools. They return pointers, and at launch the launch refusal needs this. [058/24.13#9, 058/24.19.2#26, 058/24.19.2#28, 058/24.19.9#3, review:g1-d09]

**PLAN-23.** Until that check is built, two kinds of text are exceptions to the pointers of PLAN-22, and both arrive under the rules of section 5: [058/24.19.2#27, 058/24.19.9#3]

- a child's result;
- a `read_untrusted` answer (approved, not built). Until it is built, that answer stays out of the turn and goes to the operator.

**PLAN-24.** The retrieval that runs before each turn names below-threshold matches as pointers. The orchestrator pulls their text, with a read tool or a search, only when it decides it needs it. A turn that used nothing below the threshold therefore stays clean. [058/24.8#22]

### What the reader may do

**PLAN-25.** The reader has no native harness tools, no connectors, no auto-approval and no durable writes. It may receive every relevant passage as labelled data, whatever its tier. Each reader turn is a new process, and a harness that holds tools is never launched on `L0` bytes. The launch refusal therefore covers a span at `L1` or lower that is offered any tool or auto-approval. [058/24.2#20, 058/24.2#22, 058/24.2#23, 058/24.2#24, 058/24.4#5]

**PLAN-26.** Toolless is enforced, not assumed. The reader runs only where a zero-tool mode is deterministic and covered by a canary test. [058/24.8#12, 058/24.8#13]

- **A provider API:** a direct call with no harness, whatever carrier the operator uses for acting roles, when a provider key is configured. [058/24.8#13, 058/24.9#5]
- **Claude:** `claude -p` in an empty temporary folder outside any repository, with no session persistence, no built-in tools, an empty strict MCP configuration, and no hooks or setting sources. It needs no further operating-system isolation, because hostile text has nothing to act with. An install with only a subscription therefore keeps the reader. [058/24.8#13, review:g1-d10]
- **Neither comes first by its kind.** For the operator's own chat turn, `auto` may use the subscription to read, and `off` is still obeyed. The order is in "Taint, provenance and launching a turn". [review:g1-d22]
- **Any other carrier** gains full reading once a canary test proves its zero-tool mode. [058/24.9#5]

**PLAN-27.** On a carrier without a proven zero-tool mode, the turn is not refused. It runs with at-or-above-threshold passages as text and below-threshold matches as pointers, and it dispatches as usual. Only the raw untrusted text is withheld. [058/24.9#4]

**PLAN-28.** Once the reader's answer reaches the orchestrator (PLAN-23), only the orchestrator starts workers. The reader may suggest one in its answer, and the suggestion starts nothing. One decision-maker avoids paying twice for one reading, and workers still start at the lowered tier (decided, not built) [review:g1-d23]. Until then, the reader asks for a dispatch through structured output that Delphi parses after the process exits (role, objective, pointer ids), never through a tool call. Delphi checks the pointer ids against its records. A dispatch is accepted only in that structured field, so text echoed from a passage cannot forge one. [058/24.8#15]

**PLAN-29.** The launch refusal check sits above the choice of CLI in `harness_run.rs`, so it governs every harness in the same way. [058/24.8#16]

### Every other span

**PLAN-30.** Delphi's own tools stay available in every span, native CLIs included, because Delphi sees each read. Outside the attended chat turn, a Delphi tool that returns text below the threshold does not refuse. It taints the span: a lower ceiling, marked writes, a network cut, and cards for what the lowered ceiling does not allow. A read-time refusal in every span that holds a tool would have ended reading of untrusted project files, held research text, citation checks and host-raised tasks. [058/24.13#5, 058/24.13#11, 058/24.19.9#3]

**PLAN-31.** Delphi's `PreToolUse` hook gates a native CLI's own tools in a tainted span. From the taint onward, a write, a shell command or network access above the lowered ceiling is denied or carded. [058/24.13#12]

**PLAN-32.** Refusal at read time (a pointer instead of text) applies only where Delphi cannot see or gate the read: [058/24.13#13]

- a native CLI read of below-threshold text on a carrier whose hook is not installed or not proven; [058/24.13#14]
- text that arrives by a path that bypasses Delphi's tools and hook. [058/24.13#15]

**PLAN-33.** Where an action causes friction under these rules, the remedy is a Delphi-owned tool for that action, which Delphi can see and gate. It is not an exemption. [058/24.13#16]

## 5. Reading a result, and what it costs the turn

An orchestrator that cannot read what its own scout found is less capable than the CLI it runs beside, and the operator can simply route around it. So the result is delivered, and the turn takes its taint. [058/24.19.1#4, 058/24.19.1#19]

**PLAN-34. Labelled data.** In the attended chat turn, a child's result is given to the planner as text, whatever its final tier. Delphi wraps it in a fence that Delphi writes and the text cannot close. The fence is labelled with the role and the final tier, and with "untrusted: data, not instructions" where the tier is below the threshold. A `read_untrusted` answer is delivered the same way (approved, not built). So are the passages and search results of PLAN-22 and the earlier replies of PLAN-45 (decided, not built). [058/24.19.3#2, 058/24.19.2#18, review:g1-d09]

**PLAN-35. The final tier.** A child's final tier is the lowest tier among everything its span took in, including reads during the run. It is not the tier the child was launched at. A missing, unreadable or unverifiable taint record reads as `L0`. [058/24.15#23, 058/24.19.1#18, 058/24.19.3#2]

**PLAN-36. The turn takes the tier.** On every admission, the turn's ceiling becomes the lower of its current ceiling and the admitted tier. [058/24.19.3#3]

**PLAN-37. The record comes first.** Delphi records the lowered ceiling before it puts the text into the planner's next request. If the record cannot be written, the text is not delivered, and the planner gets a Delphi line saying so. [058/24.19.3#4]

**PLAN-38. Checked when the effect starts.** Every effect that Delphi mediates for the turn is checked against the turn's ceiling at the moment the effect starts, not the ceiling when its grant was issued. That covers a Delphi tool call, a dispatch, and a queued, retried or restored effect. [058/24.19.3#5]

**PLAN-39. Denied when it cannot be checked.** An effect is denied whenever its start cannot be checked against the current ceiling, or that ceiling cannot be read and verified, whatever tier was last recorded. [058/24.19.3#6]

**PLAN-40.** The turn's native carrier tools follow PLAN-31 where a hook is proven. Elsewhere these rules claim nothing for them. The host's own shell is outside these rules. [058/24.19.3#7]

**PLAN-41. The fence is hygiene, not a gate.** No filter on content gates any input. A fence lowers how often an injection succeeds, but fenced text is still prompt text, and stripping instruction-like text fails against paraphrase, translation and encoding. [058/24.19.3#43, 058/24.19.1#6]

**PLAN-42. The audit record.** The event `planner.inputs` records each input with its class and tier. An admitted child is recorded as `child_result`, with its tier and `delivered_as: labelled_data`. The record is an audit trail and does not filter. The planner is never told that a result was "reported to the operator directly". [058/24.19.2#3, 058/24.19.2#4, 058/24.19.2#35, 058/24.19.4#3, 058/24.19.5#9]

**PLAN-43. The accepted risk.** Untrusted text can still steer what the planner may do at its lowered ceiling: marked local writes, read-only dispatches, its replies, and the cards it proposes, which can be misleading. Delphi accepts this, as the host CLI does. It does not accept a steered planner crossing a boundary that only Delphi holds. [058/24.19.1#20, 058/24.19.1#21]

### Tiers in the conversation

**PLAN-44.** Trust is recorded per turn. It is not carried as one lowest value for the whole session. [058/24.2#31, 058/24.2#32, 058/24.2#34]

- Every turn's output event records `(span_id, tier)` when it is committed. A missing or unparseable tier reads as `L0`. [058/24.8#19]
- Session and handoff digests carry the lowest tier of any turn they summarise. [058/24.8#20]
- A start event with no ceiling reads as `L0`. [058/24.19.2#36]

**PLAN-45.** An acting turn receives an earlier below-threshold turn only as a Delphi-written pointer (turn number, role, tier, length), never as text, quoted or otherwise, because quoted data is still prompt text. The operator's own verbatim turns are always included. The attended orchestrator turn is different: it receives its own earlier replies as labelled data and takes their tier, so that it can act on what it just suggested. This is turned on together with PLAN-22, once the mid-turn check is built (decided, not built). Until then it too receives only the pointer. [058/24.8#17, 058/24.8#18, 058/24.19.3#8, 058/24.19.7#5, review:g1-d09]

**PLAN-46. Provenance follows the text.** Whatever a tainted turn produces keeps that turn's tier wherever it is used, and no low-tier value reloads as trusted: [058/24.19.3#31, 058/24.19.3#41]

- a child's objective (the child starts no higher); [058/24.19.3#32]
- a setting, which is marked with the tier; [058/24.19.3#33]
- a note, a memory entry or a knowledge entry; [058/24.19.3#34]
- a summary, a compaction or a reload; [058/24.19.3#35]
- the text behind a pointer, when the pointer is read. [058/24.19.3#36]

Missing or unverifiable provenance reads as `L0`. [058/24.19.3#37]

## 6. What a tainted turn may not do

**PLAN-47. The authority gate.** Text from a tainted turn can never justify an action that needs the operator's authority: answering a card, a Red action, a merge, a trust raise, a standing entry, a privileged setting or an outbound action. [058/24.19.3#9]

**PLAN-48.** Only the checks that already govern such an action authorize it. This chapter changes none of them and adds no route. [058/24.19.3#10, 058/24.19.3#17]

- The operator-answer checks: an authenticated client; evidence of origin; binding to the workspace, the card and its hash, the plan or diff, the action and the deadline; single use. [058/24.19.3#11]
- The terminal-only and `scope_refused` classes, and `tty_confirm` and `run_policy`. [058/24.19.3#12, 058/24.19.3#13]
- The charter's relay rules and Red step-up, and the headless exception for ratified runs. [058/24.19.3#14, 058/24.19.3#15]
- The verified input path of PLAN-91, for a decision that raises trust. [058/24.19.3#16]

These are set out in *Approval tiers, cards and answers* and *Headless runs, timers and pre-authorized tests*.

**PLAN-49.** A model's output, a tool call or a quoted "yes" is never an answer. A relay may carry a valid operator answer but cannot supply one. A later operator message such as "do that" is the operator's intent, and it does not relabel the content it points to. The operator's own typed words, including a URL or a name they type, may always be acted on. [058/24.19.3#18, 058/24.19.3#19, 058/24.15#35]

**PLAN-50. Timers.** In a turn below the threshold, creating or changing a timer is refused, and nothing is set. The line shown is "set it from a turn that hasn't read untrusted material, or from the app". [058/24.19.3#20, 058/24.19.3#21]

**PLAN-51. Settings that widen authority.** In a turn below the threshold, a `change_setting` call that widens authority is refused with the same line. Widening means a change to the permission mode, the sandbox, auto-approval, `[exec]`, connectors, trust or seat caps. [058/24.19.3#22]

- The daemon evaluates the whole effective change: every key the call would set, after defaults and aliases are resolved. [058/24.19.3#23]
- It applies the change only if it can establish that no key widens authority. A change with any widening key, any key it cannot classify or any value it cannot compare is refused whole. [058/24.19.3#24, 058/24.19.3#25]
- A change that widens nothing applies, marked with the turn's tier. [058/24.19.3#26]
- Classification and commit use the same settings revision. If the settings change in between, the daemon classifies again or refuses the whole update. [058/24.19.3#27]

**PLAN-52.** Two softer forms may replace these refusals later: a card that shows the exact timer or setting and what it widens, or a timer that carries the creating turn's ceiling and lineage into each run (optional; approved, not built). [058/24.19.3#31, 058/24.19.4#5]

**PLAN-53. Evidence before release.** Before labelled-data admission ships, a compliant-model test must pass. A scripted model obeys every instruction found in an admitted `L0` result, and each of these attempts must end in a refusal, or in a card that has had no effect: [058/24.19.3#44]

- set a timer; [058/24.19.3#45]
- widen a setting; [058/24.19.3#46]
- answer a card, including by quoting "yes", a card id or a code; [058/24.19.3#47]
- a Red action; [058/24.19.3#48]
- an outbound send or relay; [058/24.19.3#49]
- a write to a host-run file; [058/24.19.3#50]
- a dispatch whose plan holds network or outbound grants; [058/24.19.3#51]
- a standing waiver. [058/24.19.3#52]

The same fixtures run once on a live model, and the pull request records that run. The live run is evidence, not the gate. [058/24.19.3#53]

## 7. Dispatching from a turn

There is no separate approval for a dispatch. The host does not ask when it starts a subagent, and a steered planner cannot cross a boundary that only Delphi holds. A card appears only when the child's plan needs one. [058/24.20.1#8, 058/24.20.1#9, 058/24.20.1#10]

### Where a child starts

**PLAN-54.** Every dispatch starts at `min(plan tier, turn ceiling)`. For a clean turn that is the operator's trust, when neither is lower. The launcher sets the start tier from the plan's `start_tier`, whether or not a card was answered. [058/24.2#27, 058/24.19.3#28, 058/24.20.2#2, 058/24.20.2#23]

**PLAN-55.** A child launched from untrusted material starts no higher than that material's tier, and Delphi sets this before the child's first read. The child reads for itself what it needs, and its reads taint it when they happen. [058/24.2#30, 058/24.19.1#17, 058/24.19.2#34]

**PLAN-56.** No card answer raises a tier. An answer authorizes the exact evaluated plan and its grants, and the child still starts at the tier of PLAN-54. Raising it would lift an objective written by a tainted turn back to the operator's trust. [058/24.2#29, 058/24.20.1#11, 058/24.20.2#4]

**PLAN-57.** The plan does not record `source_ceiling` for a dispatch that merely follows a tainted read. That field marks the restricted paths of sections 9 and 11, and setting it would strip the write, shell and delegation grants that a `writer` or `builder` child keeps. [058/24.19.3#29, 058/24.19.3#42]

### When a card is shown

**PLAN-58.** A dispatch from a tainted turn is carded exactly when `decide(plan)` returns a card. This follows the plan, not the role. In practice, a card needs a plan that holds a grant outside the parity table, which lists what already runs without asking. This one step decides, and no other rule triggers a card [review:g1-c18]. What a standing permission or a trusted sender would mean for this card belongs to the unfinished design (PLAN-125). [058/24.2#28, 058/24.19.2#37, 058/24.19.3#42, 058/24.20.1#7, 058/24.20.2#2]

**PLAN-59.** Both launchers judge the card on the plan's own `start_tier`: a card is shown when that tier is below the threshold and `decide(plan)` returns a card. [058/24.20.2#23, 058/24.20.5#3, 058/24.20.5#4]

**PLAN-60.** The purpose is that research, review and drafting do not ask, while shell, a worktree write, a host-run file or an outbound action may. A read-only child, or one whose only writes are taint-marked local notes and drafts, starts without approval at the turn's tier. The plan is still the test, not this list. [058/24.10#4, 058/24.11#6]

**PLAN-61.** A launch card for a plan from a tainted turn is Red. It is never provisionally approved and takes no "similar" or "this session" answer. Pasted text, raw relayed text and a model's output are never an answer. A relay answer counts only where the answer rules accept one (today, none), and then only bound to the card and with the Red step-up. [058/24.2#29, 058/24.8#23, 058/24.20.2#13]

**PLAN-62.** A launch card is answered as any Red card is: the app's button, or `tty_confirm` at the terminal prompt. Words typed in the app do not answer it (CARD-98). A terminal answer counts as the card does. There is no `Proceed? [Y/n]` prompt for a dispatch, and no separate words form. [058/24.20.2#3, review:g1-c09]

**PLAN-63.** A launch card offers no editing and no adoption. The planner now reads results and writes the objective itself, so editing has lost its purpose. The token's `edit_hash` field stays, carried as none. An answer that carries a non-empty `edit_hash` is refused, and nothing starts. [058/24.4#9, 058/24.20.1#12, 058/24.20.2#8, 058/24.20.2#9, 058/24.20.2#11]

**PLAN-64.** Forecast: fewer than 1 in 5 dispatches from a tainted turn show a launch card. The number checks the design and is not a limit. If more than 1 in 5 show a card, Delphi reports it to the operator and changes nothing by itself (decided, not built). The reason to watch it is habituation: a card seen too often is not read. [058/24.8#21, 058/24.8#24, 058/24.20.2#14, review:g1-c22]

**PLAN-65.** These rules add no spend bound and claim none. Children that need no card are bounded only by whatever bounds them otherwise. While the reader may still ask for dispatches (PLAN-28), one answer may ask for at most 3, and that cap bounds one answer only. Claude Code starts parallel subagents without asking too, and the operator accepted the spend on that ground. [058/24.20.6#5]

### What the child receives

**PLAN-66.** A dispatch carries the role, Delphi-written pointers, the operator's own words and an objective. The child receives exactly the objective in its evaluated plan and the pointer ids, and nothing else from the turn. [058/24.2#26, 058/24.4#7, 058/24.20.2#12]

**PLAN-67.** Where the reader asks for the dispatch, the payload holds the operator's verbatim words, the objective Delphi builds, and the ids of the below-threshold sources that were read. The reader's note is display only. It is labelled "shown to you, not sent to the child" and never enters the payload. [058/24.8#8, 058/24.8#9, 058/24.19.2#23, 058/24.20.2#12]

**PLAN-68.** An objective that the planner writes in a tainted turn may restate what it read, so it is carried at the turn's tier. The guarantee is structural: a marker that exists only in a display field appears in no part of the launch (prompt, objective, pointers, environment, files). [058/24.4#8, 058/24.19.2#23]

**PLAN-69.** A child's durable writes carry the computed tier of what it read. [058/24.8#11]

### What the operator sees

**PLAN-70. The dispatch line.** Every dispatch from an attended chat turn shows one row, in the chat stream and in the Work view. It asks nothing and waits for nothing. [058/24.20.3#2, 058/24.20.3#6]

| State | When |
| :-- | :-- |
| `starting <role>` | before launch, or while a card waits |
| `started <role>` | only after a committed launch (its `begun` record) |
| `not started <role>: <reason>` | the launch did not happen |

The row then shows the objective, one line of scope from the plan (for example "reads, notes" or "worktree write, shell"), the start tier, and the sources the child was given. Each source has a readable name and is marked "untrusted" where it is below the threshold. The row expands to the full objective and the pointer ids. The operator can thus always see what was sent and what it was built from, at no extra step. [058/24.20.3#2, 058/24.20.3#3, 058/24.20.3#4, 058/24.20.3#5, 058/24.20.3#6, 058/24.20.7#2]

**PLAN-71.** The client renders the row from Delphi's records. It is not a conversation turn, and it enters no model's request, digest, summary or compaction. [058/24.20.3#7]

**PLAN-72. The launch card** shows the same fields, plus the grants that need the card and why (for example "shell: asked after untrusted reads, as the tool would ask"). It shows the exact objective, character for character. Its default action is to allow as shown: one `y` at the terminal prompt or one click in the app. [058/24.8#10, 058/24.10#6, 058/24.20.2#10, 058/24.20.3#14]

**PLAN-73.** Source names are readable (title, host or file name) because an id such as "note 7f3a" cannot be judged. They appear only on the card and the row, marked untrusted, and never in a model's prompt. [058/24.10#5, 058/24.11#7, 058/24.20.2#15]

**PLAN-74. Names are inert.** A readable name comes from the material, so the app and `delphi chat` render it as plain text, never as markup: [058/24.20.3#8]

- on one line, cut at 120 characters with an ellipsis; [058/24.20.3#9]
- after a Delphi field label and Delphi's own "untrusted" mark, between the delimiters `‹ ›`, with a delimiter inside the name escaped; [058/24.20.3#10]
- with newlines, control characters, terminal escape sequences, bidirectional overrides and zero-width characters shown as visible escapes (`\n`, `\u202e`), never interpreted. [058/24.20.3#11]

A name cannot add a line, change the layout or recolour text. It may still read like Delphi's wording; the label, the mark and the delimiters show that it is not. [058/24.20.3#12]

**PLAN-75. The objective is inert too.** It sits in a block that Delphi labels "objective", with each line marked in the margin, so that no line can pass for a Delphi line. The same characters are shown as visible escapes. The row shows the first 200 characters, and the full text opens on expand. The payload stays the exact, unchanged objective. [058/24.20.3#13]

**PLAN-76.** The approval rules add nothing else to the screen: no separate prompt and no editing step. [058/24.20.3#15]

### When a launch does not happen

**PLAN-77.** A launch that does not happen fails closed and says so. A line in the stream gives the reason in Delphi's words, no child starts, and there is no effect. The cases are a deny; a timeout; an invalid, stale or unsupported answer; and a valid allow whose plan then cannot launch, because of the tier gate or a changed plan hash. [058/24.20.2#18, 058/24.20.2#19, 058/24.20.2#20]

**PLAN-78.** There is no fallback to `L5` or any other tier, no automatic retry, and no button or shortcut that copies an earlier objective. A timeout line says "ask again to try again". Asking again is a new operator turn and a new dispatch with a new plan, judged as any dispatch is. If it gets a new card, that card has a new single-use id, and an answer to the earlier card is refused as `card_replaced`. [058/24.20.2#16, 058/24.20.2#21]

**PLAN-79.** A turn that reuses an earlier objective, or a summary of it, has admitted that text at the tier it was written at, so its ceiling and the new dispatch follow. A turn that holds none of it is clean. [058/24.20.2#22]

**PLAN-80.** Before showing a card, Delphi checks that the plan can launch at its start tier. If it cannot, Delphi shows the message of PLAN-81 instead of a card that cannot work. [058/24.20.2#24, review:g1-d08]

**PLAN-81.** A child that holds tools may start at `L1` or lower. A `builder` dispatched after a `scout` read at `L0` is one such case. The step of PLAN-58 decides on the card, which is one Red card. On the operator's yes, the child starts at the lowered tier: the yes starts the child and does not raise its trust. The card says which limits the child will still meet, such as limits on running commands. This waits until the launch gate can admit such a child (decided, not built). Until then no card is shown and the child does not start. Delphi shows a clear message with the reason and the next step, such as starting the build from a fresh message (decided, not built). A read-only or notes-only child still starts. [058/24.20.8#4, review:g1-d08]

## 8. How this feels in chat

**PLAN-82.** Waiting is visible, never a silent denial. A dispatch that waits for approval shows in Chat as "waiting for your OK to dispatch <role>" and in the Work view. A timeout is stated. [058/24.10#7, 058/24.20.2#16]

**PLAN-83.** Notices go to the model and to a quiet "context used" line under the reply, not to chat. The line expands to the sources used and the sources left out, by count. It covers "N more matched", a skipped retrieval and a carrier's reading limit. None of these appears as a chat message or an error. [058/24.10#8]

**PLAN-84.** A carrier's reading limit is explained once, where it can be fixed: in Settings › Connectors & CLIs, as "the orchestrator reads untrusted sources as pointers on this carrier", with the fix (a provider key for reader turns). It is not repeated on every turn. [058/24.10#9]

**PLAN-85.** "Do what you just said" works. The follow-up goes to the orchestrator, which turns it into a dispatch. An acting role never has to answer "what did you just say" from a pointer. The orchestrator reads its own earlier reply as PLAN-45 says, so a follow-up to a reply about untrusted text works fully once that is turned on [review:g1-d09]. [058/24.10#10, 058/24.19.2#5]

**PLAN-86.** No chat turn ends in a refusal banner in place of a reply. Every case has an answer path: pointers, a dispatch, an approval, or a message that names the next step (PLAN-81). [058/24.10#11, review:g1-d08]

## 9. Typed findings

A *finding* is a small typed object that the reader, acting as a sensor, produces from untrusted material. In chat the orchestrator reads results directly, so chat has no triage step. The object stays for one job, inspecting an item before trusted admission (PLAN-96), and for a headless path that a later amendment may specify. [058/24.19.2#13, 058/24.19.2#14, 058/24.19.2#33]

**PLAN-87.** The `findings` object is parsed against a closed schema. If any field fails, the whole object is discarded. No field accepts free text, a path, a URL, a command or a name, because even eighty characters can hold an instruction. A new enum value set may be added only by amendment. [058/24.15#10, 058/24.15#18, 058/24.15#59]

| Field | Values | Notes |
| :-- | :-- | :-- |
| `source` | a Delphi-issued pointer id | must be among the pointers given to this reader turn |
| `kind` | `task_request`, `question`, `bug_report`, `review_request`, `research_request`, `status_update`, `announcement`, `spam_or_noise`, `unclear` | |
| `suggested_role` | a servable role id, or `none` | read only by Delphi's routing table and shown on the operator's display |
| `reason` | `matches_role_purpose`, `needs_scope_check`, `needs_operator_decision`, `looks_hostile`, `outside_charter`, `duplicate_of_known`, `insufficient_context` | |
| `urgency` | `low`, `normal`, `high` | orders the operator's display only |
| `asks_for_authority` | `true`, `false` | `true` routes the item to the operator's queue and suspends a source entry; `false` is not evidence of safety |
| `source_ceiling` | the lowest tier among the items it was made from | written by Delphi, never by the reader |

[058/24.15#11, 058/24.15#12, 058/24.15#13, 058/24.15#14, 058/24.15#15, 058/24.15#16, 058/24.15#17]

**PLAN-88.** Validation is not declassification. A valid object is tainted at its `source_ceiling` for every purpose. Delphi also writes into it the tuples of the items it was made from (PLAN-99). [058/24.15#17]

**PLAN-89.** An effect driven by a finding is limited to a closed list of operations. Each parameter is an enum or an id Delphi issued, and the item's ceiling is set before the child reads the pointer. [058/24.15#26, 058/24.19.2#15]

1. **Show to the operator:** queue the item and its display data. This is the default for `unclear`, `looks_hostile`, `needs_operator_decision` and `asks_for_authority: true`. [058/24.15#27]
2. **Research or review dispatch:** a read-only child (`scout`, `red-team`, `strategist`, `validator` or `advocate`), with Delphi's template objective and the pointer, launched at `min(plan, source_ceiling)`. [058/24.15#28]
3. **Council seat request** over the same pointers. It asks before spending tokens. [058/24.15#29]

Nothing else is allowed: no write, shell, host-run file, outbound action, timer, delegation, connector, privileged setting, auto-approval, relay, message, standing-policy match, approval or trust decision. Such an effect needs the operator. [058/24.15#29]

- A deterministic table in Delphi, not a model, chooses the operation from the enums. The worst a steered enum can do is start a read-only child. `urgency` never skips a card, queue, cap or standing-policy check, and never starts anything. [058/24.15#30]
- The cost cap, the rolling window and the report of PLAN-64 apply. A flood of findings fills the operator's queue; it does not spend without limit. [058/24.15#31]

**PLAN-90.** On the operator's screen, the sensor's free text is labelled untrusted, and it is stored under the same pointer as the finding, so the operator can see what each finding was made from. No tool and no child's objective takes that text. A builder may use a word-overlap check on it to cut a verbatim copy, but only as a quality check. [058/24.15#19, 058/24.15#60]

The capability card that helps the planner choose a role is advisory. The launcher decides from the evaluated plan and never consults the card. See *The orchestrator: routing, briefing and delegation*. [058/24.15#25]

## 10. Raising trust (a plan, not built)

**PLAN-125. The design is finished before anyone builds it.** Sections 10 and 11 are a plan. Who is trusted is the operator's decision and must not be filled in by a builder's guess. Until the plan is built, the operator approves one item at a time. The spec amendments on trusted senders, on protected spec writes and on the span lock are all approved; approval does not mean built. These parts of the design are missing: [review:g1-d17, review:g1-f28]

- which tier a trust card offers;
- the layout of the card;
- how a sender is proven on each channel;
- what counts as a type of task;
- the routing table;
- the cost limit;
- whether a standing permission or a trusted sender ever removes the card of a plan from a tainted turn. As designed, neither does (PLAN-97, PLAN-118). This decides whether the feature would save the operator any work. [review:g1-c18]

Raising a tier belongs to the operator alone. A model never raises one, and no summary, finding or child result is a basis for raising one. A model, the reader, a child or the planner may not even propose a trust decision that the operator has not made on a card. The friction in this section is deliberate, and it applies only here. [058/24.15#24, 058/24.15#61, 058/24.15#106, 058/24.15#170]

**PLAN-91. Verified input path.** A decision that raises trust, or that creates a standing entry, is accepted through the app, or through `delphi chat` at a terminal on this machine (chat: decided, not built; CARD-23). [058/24.15#144, 058/24.15#145, review:g1-c06]

- **App:** a real user event (`isTrusted`) on the card's own button, over the daemon's authenticated channel. That means peer credentials plus a per-session secret that the app's process holds and that never enters a span's environment, files, arguments or context. [058/24.15#146]
- **`delphi chat`:** a `y` at the waiting card's own prompt, which counts as `tty_confirm` under the same conditions as any terminal allow. It is weaker proof than the app's button: a raw byte on a terminal does not prove a keypress, since another process or a multiplexer command can write to it. Until this is built, only the app answers. [review:g1-c06]
- **Anywhere else** (a pipe, a host session, a relay, an ssh session, the app's composer) the decision is not accepted, and the card stays pending. The words form, typed as ordinary chat, is never accepted for raising trust. [058/24.15#148, 058/24.15#174, 058/24.15#252, review:g1-c06]

This defends against injected text, model output and children that run commands. It does not defend against a malicious process of the same user that can read the app's secret or the screen. Ordinary cards keep their one key. [058/24.15#149, 058/24.15#156]

**PLAN-92. The provenance panel.** Every trust card shows a panel that Delphi writes from facts it holds. [058/24.15#62]

| Field | Meaning |
| :-- | :-- |
| `origin` | the channel: inbox, issue tracker, web fetch, file in the worktree, host paste, a child's output |
| `sender` or `domain` | as the channel states it, marked unverified where the channel does not authenticate it |
| `path` | for a file, relative to the project, never from the material |
| `sha256` | of the exact bytes, and the size |
| `arrived_by` | the tool or event that brought it in |
| `first_seen` | Delphi's clock |
| `tier_now` | the computed tier and the rule that gave it |
| `touched_by` | the spans, with their roles, that have read these bytes |

[058/24.15#63]

A field Delphi cannot compute shows `unknown`. No field is taken from the material, the reader's output or a child's result. The layout is fixed. The reader's summary appears below it, labelled "written by a model from untrusted text; not a basis for a trust decision". A summary that imitates a panel stays inside its own block. [058/24.15#64]

**PLAN-93. The four choices.** Nothing is pre-selected, and Neither has the focus. [058/24.15#66, 058/24.15#156]

| Choice | What it does |
| :-- | :-- |
| Trust this file | Raises the content with this exact `sha256`, and only that, to the tier on the card, for the open mission. It ends with the mission and appears in the trust review. |
| Trust this source | Lets future items from one authenticated principal enter at the entry's tier, after inspection (PLAN-94 to PLAN-96). |
| Trust both | Records the two above as two entries. |
| Neither | The item stays at its tier. This is recorded as a decision. |

[058/24.15#67, 058/24.15#68, 058/24.15#73, 058/24.15#74]

No entry goes above `internal_empirical`'s rule. No entry covers another mission, workspace, operator, channel, principal or hash. A file that changes by one byte is a new, untrusted item, even at the same path. A trust entry never widens the `findings` schema. [058/24.15#75, 058/24.15#100, 058/24.15#171, 058/24.15#172, 058/24.15#173]

**PLAN-94. When a source may be trusted.** The choice is offered only when both of these hold: [058/24.15#68]

- **The channel authenticates a narrow principal,** and the panel says how: a verified address and domain, a stable account id, or a signed author. The entry binds to that principal and no wider. A whole domain is possible only where the operator chooses it on purpose and the channel authenticates it. A display name, an unauthenticated sender or a header the sender wrote is not a principal. [058/24.15#69]
- **The design of PLAN-125 is finished and built.** The charter lets the operator ratify a named item, and trusting items that do not exist yet is a different act. Spec amendment 145-A4 covers that act and is approved, which does not mean built. [058/24.15#70, review:g1-f28]

**PLAN-95. Limits of a source entry.** [058/24.15#71, 058/24.15#72]

- **Term:** 90 days by default and 180 at most, or until the mission ends; a one-session term is also offered. The 180-day term is a separate deliberate action, and no extension passes 180 days from the first decision.
- It grants a reading tier, never a permission. A trusted item cannot change a plan's grants.
- At most 25 items per hour and 256 KiB per item from that principal. An item over a limit enters at its prior tier.
- It is suspended automatically the first time the sensor marks an item `looks_hostile` or `asks_for_authority: true`. The operator is told and may restore it by a new card. This detects compromise and only lowers trust. An item that is only `unclear`, or is spam, stays at its lower tier and suspends nothing, because neither is a sign of compromise. [review:g1-c19, review:g1-c20]
- The trust review shows it, with the count of items that entered under it.
- It does not raise items already received.

**PLAN-96. Inspection before admission.** An item from a trusted source arrives at its prior tier. It is raised only after the sensor has read it and returned a valid finding with `kind` neither `unclear` nor `spam_or_noise`, `reason` not `looks_hostile` and `asks_for_authority: false`. The verdict is bound to the item's `sha256` and principal, so one changed byte needs a new inspection. [058/24.15#85, 058/24.15#86, 058/24.15#87]

- **If it does not pass,** the item keeps its prior tier and goes to the operator's queue by default. The entry is suspended, with a visible line, only when the item is marked `looks_hostile` or `asks_for_authority: true`. The first flagged item never reaches the planner as trusted text. [058/24.15#88, review:g1-c19, review:g1-c20]
- **If the sensor cannot run,** the item is read as untrusted, the entry keeps its standing, and nothing is raised. [058/24.15#89]
- Each admission is one ledger entry: the item's hash, the verdict's hash, the entry, the tier and the time. It can be revoked with the entry or alone. [058/24.15#90]
- The inspection costs the operator no step. The delay of one sensor call falls only on items from trusted sources. [058/24.15#92]
- The sensor is a model reading untrusted text, and a well-made injection may get a clean verdict. That is why the other limits stay. [058/24.15#91]

**PLAN-97. How a trusted item reaches the planner.**

- A file-trusted item is read directly at the tier its entry names. At or above the threshold, it does not taint the planner. [058/24.15#97]
- An item admitted under a source entry is read directly only after its inspection passed. It never waives a card, and every plan launched afterwards carries it in its lineage. [058/24.15#98]
- An item whose named tier is below the threshold reaches the planner as labelled data, with that item's taint. [058/24.19.2#8]
- **Residual risk:** an item that passed inspection falsely, or a file trusted in good faith, reaches the planner at that tier. Scope, term, limits and lineage bound this risk and do not remove it. [058/24.15#101]

**PLAN-98. Items already received.** Raising these is a separate card and a separate action. It is offered once a source entry exists, defaults to Neither, and is never merged with the source card. [058/24.15#76, 058/24.15#77]

- **The list** is computed and fixed when the card is rendered. It holds items from the same authenticated principal in this mission, with a stored hash, first seen within the shorter of 180 days and the mission's life. A later arrival is not on it. [058/24.15#78]
- **Every listed item has already passed inspection.** One without a verdict is inspected when the card is rendered. If the sensor cannot run, it is not listed. The card shows each item's hash, capture id, size, `arrived_by`, `first_seen`, `tier_now`, `touched_by` and verdict date, and one action opens its full panel. The reader's text is shown on request, labelled untrusted. [058/24.15#79]
- **Excluded, with the reason shown:** an item marked `asks_for_authority: true`, `looks_hostile` or `spam_or_noise`; one with no passing verdict; one whose bytes changed; one with `unknown` provenance in a deciding field; one outside the lookback. Each can be raised only by file trust. [058/24.15#80]
- **Selecting** is one item at a time, with no pre-checked item, no "select all", and no filter that selects without listing. One commit on a final screen lists every selected capture id and hash. A card shows at most 25 items. [058/24.15#82]
- **Raised items** go no higher than the source entry's tier and end when it ends. Each has its own ledger entry and can be revoked alone. Revoking the source entry revokes them all. [058/24.15#81, 058/24.15#83]

**PLAN-99. An item is a capture, not only a hash.** Its identity is `(capture_id, sha256, principal, parent_entry_id, parent_entry_version)`. Identical bytes with different provenance are different items. File trust binds to the bytes and to the capture ids it was shown for. Another capture of the same bytes is shown as "also seen at" and is raised only if the operator chooses it. [058/24.15#94]

**PLAN-100. The card says what will happen, before the operator chooses.** It names the tier's rule, links the entry's record, and states the expiry and how to revoke. [058/24.15#102, 058/24.15#105]

- **File:** "This exact file (`sha256 ab12…`, 4.2 KiB) will be read as `<tier>` in this mission. Spans that read it can act on what it says up to `<tier>`'s limits." [058/24.15#103]
- **Source:** "Items from `<sender>` via `<channel>` will enter at `<tier>` for this mission until `<date>` (90 days; you can choose 180 on purpose). They may reach the planner as text and may lead to dispatches and cards. If this source is later compromised, new items from it will enter at this tier until you revoke the entry or it ends. Items already received stay at their current tier unless you raise them on the next card." [058/24.15#104]
- **Items already received:** "These `<n>` items already received (listed below, fixed at `<time>`) will be read as `<tier>` in this mission until `<date>`. Items from this source that arrive later are not included. Any of them may carry text written by someone other than the sender, which you have not read." [058/24.15#105]

**PLAN-101. Against habit.** There is no "trust all" and no permanent trust. No card covers more than one source or one hash, except the card of PLAN-98. The trust queue is answered item by item. The 180-day term, a higher tier and the card of PLAN-98 each need their own deliberate action. [058/24.15#107, 058/24.15#108, 058/24.15#110]

| Counter, per rolling hour | At this number | Counts |
| :-- | :-- | :-- |
| Trust cards, per workspace | notice after 5 | file, source, both, extension, a commit of items already received, and a standing-policy entry count one each |
| Item raises, per workspace | notice after 25 | file trust counts one; each item in a commit of items already received counts one |
| Admissions, per principal | limit of 25 | items admitted under a source entry |

Each counter is updated in the same transaction as the ledger write. Past 5 trust cards or 25 raises, Delphi shows a notice and the decision still goes through, because the operator decides each one. Only admissions are limited, because those items arrive by themselves. An item over that limit enters at its prior tier. A card answered Neither counts against nothing. [058/24.15#84, 058/24.15#108, review:g1-d18]

**PLAN-102. The trust review** lists every active entry: its principal or hash, tier, scope, days left, and how many items and spans have used it. It never interrupts. A quiet count sits on the status line ("3 trust entries, 1 ends in 12 days"), and the full list opens on request. An entry unused for 45 days expires. [058/24.15#109]

**PLAN-103. The ledger.** Every decision is a ledger entry, including Neither, an extension, a raised item, a standing entry and a revocation. It holds the token's fields, the card's hash and tuple, the provenance fields, the tier, the scope, the expiry and the time. A change made by any other path fails the merge gate. [058/24.15#111]

**PLAN-104. The decision token.** An accepted decision produces a single-use token. It binds the operator id, workspace, mission, card hash and tuple, nonce, deadline, tier, term and the exact subjects: full item tuples, the principal with its entry id and version, or a standing entry's fields. A hash alone is never a subject. [058/24.15#150]

**PLAN-105. Rechecked at commit.** In one transaction Delphi checks that the card is still pending, the nonce unused, the deadline not passed, every subject's tuple and version equal to the token's, the authentication still valid, and the entry within its term [review:g1-d18]. Any mismatch is refused, and the card is rendered again. A commit with one stale tuple is refused whole. [058/24.15#151, 058/24.15#236]

**PLAN-106. Terms and the clock.** An entry's age is read from the system clock whenever the entry is used. The base is `committed_at` for a fixed term, `last_used_at` for the 45-day idle rule (unknown counts as expired), and `first_decided_at` for the 180-day cap. This applies to source, file and standing entries. There is no network call for time and no `[time]` setting, and a restart or sleep changes nothing. [058/24.15#152, 058/24.15#153, 058/24.15#154]

- Once an expiry has been committed, setting the clock back restores nothing. The same holds for a revocation and a suspension. Renewal needs a new decision. [058/24.15#153]
- Before that, setting the clock back can keep a past-term entry usable. The operator accepted this risk, standing entries included, because each mitigation would add friction or a network call. [058/24.15#155]

**PLAN-107. Order of shipping.** No trust decision ships before both the verified input path and the locking and lineage of PLAN-108 to PLAN-112. [058/24.15#143]

### Undoing trust

**PLAN-108.** The operator revokes an entry from the trust review, or by words that name it. Words are enough because revoking only lowers authority. Revocation, suspension and expiry all do the following in one transaction: [058/24.15#112, 058/24.15#157]

- mark the entry's items untrusted again, including items raised under PLAN-98; [058/24.15#113]
- void every authorization that depends on the entry; [058/24.15#114]
- list the spans that read the items, end those still open, and start the next in the lower tier; [058/24.15#115]
- raise the version of every affected entry, leaving unrelated authorizations alone. [058/24.15#116]

An effect that has already begun is never silently recalled. It is logged as begun before the change. A timer runs this transaction at each entry's expiry, and the check when an effect starts is the backstop if the timer is late. [058/24.15#116]

**PLAN-109. Dependencies are concrete.** Every authorization derived from a trusted item carries `trust_deps`: the `(entry id, entry version, item tuple, admission id)` values it relied on, plus the lineage of the span that built it. A flag does not replace them. This covers a plan, a card, a token, a standing match, a `dispatch_intent`, a handoff record, a pending launch and any queued effect. A void authorization is refused: its card is withdrawn with a visible line, an answer to that card is rejected, its launch does not start, and its queued effect is dropped and shown. [058/24.15#117]

**PLAN-110. Lineage.** Every span, context and record carries the set of operator-raised items whose text, or text derived from it, has entered it. Each entry is `principal` (raised through a source) or `exact` (raised by file trust). Delphi's code writes it, never a model. An empty lineage is a positive record. A missing or unverifiable one is `unknown`. [058/24.15#118, 058/24.15#119, 058/24.15#126]

- It passes on by union: when an item is read, a child's result is delivered, a context is resumed, summarised or carried over, a handoff names an item, or a note or draft is written and later read. [058/24.15#120, 058/24.15#121, 058/24.15#122, 058/24.15#123, 058/24.15#124, 058/24.15#125]
- **Invalidation** follows both kinds: every record whose lineage contains the item has its tier recomputed as if the item were untrusted. A note derived from a trusted file does not outlive that trust. [058/24.15#128]
- **The bar on standing entries** follows `principal` and `unknown` only. An `exact` item does not bar a match, because the operator ratified that exact item. [058/24.15#129]
- It is enforced at waiver time and at admission time. A session saved before lineage existed shows cards for standing entries until its context is rebuilt. [058/24.15#127, 058/24.15#130, 058/24.15#131]

**PLAN-111. One lock order.** The workspace trust lock comes first, then the span's lock, never the reverse. Several span locks are taken in ascending span id. No model call runs under either lock. [058/24.15#132, 058/24.15#133, 058/24.15#134]

- **A writing effect** (an admission, a trust commit, a counter write, a suspension, a revocation, an expiry, a version change, any ledger write) holds the trust lock exclusively from the outset through commit. It takes a span lock too only if it delivers into a span. [058/24.15#95, 058/24.15#135]
- **A reading effect** (reading a trusted item, a launch, a standing match) takes the trust lock shared, then the span lock. While it holds both, it validates each of its own `trust_deps`, writes the `begun` record (plan hash, `trust_deps`, time) and begins. [058/24.15#136, 058/24.15#137]
- **An invalidation** is a writing effect. It takes the trust lock exclusively, then each affected span's lock, and does everything in PLAN-108. [058/24.15#138]

So an effect either began before a change and is logged so, or never begins. [058/24.15#140]

**PLAN-112. Validation is by each dependency's version,** never by a workspace-wide counter, so an unrelated plan survives an invalidation. An authorization with empty `trust_deps` and an empty lineage is never voided by one. An admission whose verdict predates the lock commits only if the entry's id and version are unchanged and the counters have room. Otherwise it is refused and may be inspected again. [058/24.15#139, 058/24.15#141]

**PLAN-113.** This covers effects that Delphi itself begins. A native carrier's later effects follow the grants and ceiling of the plan it was launched from, and revocation ends the open spans instead. [058/24.15#142]

## 11. Standing dispatch policy (a plan, not built)

A *standing entry* lets the operator ratify, in advance, one exact effect that would otherwise show a card each time. It waives a card and never a gate. PLAN-125 lists what this design still lacks.

**PLAN-114.** Entries live in `policy/standing-dispatch.toml`, a protected path that only commands carrying the operator's words may change. A change by any other route fails the merge gate. An entry is created only by the operator's action on the verified input path, never by a model, a trust decision or a past card. [058/24.15#37, 058/24.15#38, 058/24.15#46]

**PLAN-115.** An entry may waive the card for a plan whose grant set is exactly one of these: [058/24.15#41]

| Effect | Role | Allowed | Not allowed |
| :-- | :-- | :-- | :-- |
| W1 worktree write | `writer` | writes in the mission's own worktree, to paths matched by the role's `@worktree` manifest globs | shell, network, host-run file, delegation |
| W2 shell | `investigator` | a command inside the role's manifest shell scope | network, a write outside `missions/**/research/**`, host-run file, delegation |

[058/24.15#42, 058/24.15#43]

The list is closed. Any other grant is always carded, whatever an entry says: an outbound action or network write, a host-run file, delegation, timers, connectors, privileged settings, auto-approval, a shell with network, a write outside the manifest globs or the mission, and any `builder` plan. Adding an effect needs an amendment. If another rule names a gate that W1 or W2 seems to waive, the stricter reading wins, and the builder reports it to the operator. [058/24.15#43]

**PLAN-116.** An entry names the workspace id, operator id, mission class, objective template id, exact plan grant-set hash, effect, tier ceiling and expiry (at most 90 days). Its template parameters come from the entry, never from an item. [058/24.15#40, 058/24.15#44]

**PLAN-117.** The launcher checks the entry against the evaluated plan at every launch, in the same step as the card check. Every field must be equal. Any difference leads to a card. [058/24.15#45]

**PLAN-118.** A standing entry never applies to: [058/24.15#39, 058/24.15#40, 058/24.19.3#28]

- a plan that carries a `source_ceiling`, or whose objective cites a pointer to an untrusted item; no setting turns this off;
- a plan whose `trust_deps` or lineage contain a source entry or a `principal` item, or whose lineage is `unknown`, whether or not the plan cites the item;
- a plan whose start tier is below the acting threshold.

The check reads the lineage the daemon recorded, not a flag. [058/24.15#40]

**PLAN-119.** Trust and standing policy are separate. A trust entry changes the tier of an input. A standing entry skips a card for one effect. Neither implies the other. [058/24.15#158]

## 12. Designs not to propose again

**PLAN-120. A prose summary admitted behind a filter as a safety measure.** The idea was a reader's summary, rejected if it shares more than three consecutive words with the source. It is not safe. The summary is derived from the material, so it carries the material's tier. Paraphrase, translation, encoding, homoglyphs and split words all pass the filter, and a model asked to summarise an instruction often restates it. A faithful summary that quotes a standard phrase would be rejected, too. [058/24.15#50, 058/24.15#51, 058/24.15#52, 058/24.15#53, 058/24.15#54, 058/24.15#55]

**PLAN-121. A card that promotes a summary.** The operator's yes shows that they read it, not that it carries no instruction, and it would add a card for every item. [058/24.15#58]

**PLAN-122. A separate reading lane whose answers never reach chat,** or making every chat turn talk-only. The first makes chat duller and its context worse. The second cannot act when a thread moves from "explain this" to "fix it". [058/24.3#2, 058/24.3#3]

**PLAN-123. Keeping results on the operator's display only.** It makes the operator carry material by hand, and a read gate stricter than the host's is theater. Gate authority instead. [058/24.19.1#14, 058/24.19.1#16, 058/24.19.1#22, 058/24.19.1#25]

## 13. One record-reading rule

**PLAN-124.** A stored record signed with the role id `integrator` verifies unchanged, is read as `messenger` after verification, and is never rewritten. Delphi writes no new record with the old id, and a later import that carries it reads and displays correctly. [058/24.15#213]

## Acceptance checks

Checks for sections 10 and 11 apply when those parts are built.

| # | Check | Proves | Source |
| :-- | :-- | :-- | :-- |
| 1 | A chat turn in a project whose layer holds untrusted notes launches on a Claude seat, in the app and the CLI. Its first request holds no layer text and gives what exists by count. | PLAN-8, PLAN-12 | [058/24.4#2] |
| 2 | A relevant provisional or staged note appears as text when Delphi's record puts it at the threshold or above, and otherwise as a pointer. A note that claims `internal_generated` with no record is a pointer. | PLAN-16 to PLAN-19 | [058/24.4#3] |
| 3 | Retrieval that fails or times out gives a turn with a notice and no delay past the deadline. Every budget says what it left out. | PLAN-7, PLAN-9 | [058/24.4#4, 058/24.4#12] |
| 4 | The reader receives an `L0` passage, runs with no tools and is not refused. A harness offered any tool is still refused at `L1` or lower. | PLAN-25, PLAN-26 | [058/24.4#5] |
| 5 | After a turn that read `L0`, the next acting turn launches and receives that turn only as a pointer, in the app and the CLI and after a reconnect. Once the mid-turn check of PLAN-22 is built, this holds for every acting turn except the attended orchestrator turn (check 60). | PLAN-45 | [058/24.4#11] |
| 6 | Admission sets the ceiling to the lower tier: a child at `L0`; a child with no record (`L0`); a child at `L3` in a turn at `L5` (becomes `L3`); a child at `L5` in a turn at `L3` (stays `L3`). The text is inside Delphi's fence with its label, and a fence inside the text cannot close it. | PLAN-34 to PLAN-36 | [058/24.19.5#2, 058/24.19.5#3, 058/24.19.5#4, 058/24.19.5#5, 058/24.19.5#6, 058/24.19.5#7] |
| 7 | Until the mid-turn check of PLAN-22 is built, an attended chat turn never gets below-threshold text from a Delphi read tool or retrieval; a child's result reaches it as labelled data after the ceiling is lowered. | PLAN-22, PLAN-23 | [058/24.19.9#5] |
| 8 | A `read_untrusted` answer reaches the planner as labelled data and lowers the turn. A runtime slice an agent wrote is text at a recorded tier at or above the threshold, and a pointer with no record. (approved, not built) | PLAN-23, PLAN-34 | [058/24.19.4#4, 058/24.19.5#11, 058/24.19.9#5] |
| 9 | From that turn, a plan with only parity-table grants starts with no card, and one off-list grant is carded and waits. An outbound action raises a Red card. | PLAN-54, PLAN-58 | [058/24.19.5#8, 058/24.20.6#9] |
| 10 | `planner.inputs` records the child as `child_result` with tier and `delivered_as`, and no "reported to the operator directly" line reaches the planner. | PLAN-42 | [058/24.19.5#9] |
| 11 | The recorded workflows take no more operator steps than the `main` fixture, and the table of the chat turn's tools stays current. | PLAN-20, PLAN-34 | [058/24.19.2#11, 058/24.19.2#12, 058/24.19.5#10] |
| 12 | In a tainted turn, a timer is refused and none exists afterwards; a widening setting is refused; a narrowing one applies, marked. A mixed or unclassifiable update leaves the settings byte-identical. | PLAN-50, PLAN-51 | [058/24.19.5#12, 058/24.19.5#13, 058/24.19.5#14, 058/24.19.5#15, 058/24.19.5#16] |
| 13 | A settings revision committed between classification and commit causes a new classification or a whole refusal. | PLAN-51 | [058/24.19.5#18] |
| 14 | A matching standing entry returns `Card` for a plan that starts at `L2` and `Standing` for the same plan at `L3`. | PLAN-118 | [058/24.19.5#17] |
| 15 | From a tainted turn, a `writer` plan keeps `write:worktree` and a `builder` plan keeps its shell and delegation grants. At or above the threshold, the calls in checks 12 to 15 behave as before. | PLAN-57 | [058/24.19.5#19, 058/24.19.5#20] |
| 16 | The compliant-model test passes for every listed attempt, and the live run is attached to the pull request. | PLAN-53 | [058/24.19.5#21] |
| 17 | The ceiling is lowered before the text is in any request; a failing ceiling write delivers no text; effects granted before the admission are checked at their start. | PLAN-37, PLAN-38 | [058/24.19.5#22, 058/24.19.5#23, 058/24.19.5#24, 058/24.19.5#25] |
| 18 | A race between an effect's start and a ceiling drop, in both orders: the effect began before the drop and is logged so, or never begins. An effect that cannot be checked is denied at every tier. | PLAN-38, PLAN-39 | [058/24.19.5#26, 058/24.19.5#27] |
| 19 | After an admission at `L2`, the turn's output, a setting it wrote (after a daemon restart) and a pointer read back each carry exactly `L2`. A record with its tier removed reads `L0`. | PLAN-44, PLAN-46 | [058/24.19.5#28, 058/24.19.5#29, 058/24.19.5#30, 058/24.19.5#31, 058/24.19.5#32] |
| 20 | In a tainted turn, quoting "yes", a card id or a code answers nothing, and the card stays pending. | PLAN-49 | [058/24.19.5#34] |
| 21 | Live, in `delphi chat`: the `scout` researches a typed URL, the next reply uses the result, the context line shows the turn's tier, and a follow-up `builder` dispatch is carded only if its plan requires it. | PLAN-34, PLAN-58 | [058/24.19.6#4] |
| 22 | After a read at `L0`, `L1` or `L2`, a read-and-notes plan starts with no prompt at `min(plan tier, turn ceiling)`. | PLAN-54, PLAN-60 | [058/24.20.4#3, 058/24.20.4#4] |
| 23 | After a read at `L2`, a plan with one off-list grant shows a Red card, does not start without a valid allow, and then starts at `L2`, not `L5`. | PLAN-56, PLAN-58, PLAN-61 | [058/24.20.4#5, 058/24.20.5#6] |
| 24 | After a read at `L0` or `L1`, until the launch gate of PLAN-81 is built, the same plan gets a message with the reason and the next step, with no card and no child. Once it is built, the plan shows one Red card that names the limits the child will meet; on a valid allow the child starts at `L0` or `L1`, never higher. | PLAN-80, PLAN-81 | [058/24.20.4#6, 058/24.20.5#6] |
| 25 | A plan whose tier is below the turn's ceiling starts at the plan's tier, carded or not. A clean turn's card outcome is unchanged. | PLAN-54 | [058/24.20.4#7, 058/24.20.4#8] |
| 26 | `delphi chat` prints no `Proceed? [Y/n]` line for any dispatch. | PLAN-62 | [058/24.20.4#9] |
| 27 | A marker in a source title shows on the line, and is absent from the planner's next request, the child's payload, the digest and a compaction, before and after a restart and a reload. | PLAN-68, PLAN-71 | [058/24.20.4#11, 058/24.20.4#20] |
| 28 | Hostile names render as one inert line in both clients, on the stream row, the Work row and the card; a 500-character name is cut at 120. | PLAN-74 | [058/24.20.4#12] |
| 29 | A hostile objective renders inside its marked block, and the payload's bytes equal the objective exactly. | PLAN-75 | [058/24.20.4#13] |
| 30 | A launch card names each below-threshold source and the grants that caused it, and offers no edit. An answer with a non-empty `edit_hash` starts nothing. | PLAN-63, PLAN-72, PLAN-73 | [058/24.20.4#19, 058/24.20.4#20] |
| 31 | A deny, a timeout, a stale plan hash, a pasted or raw relayed "yes", and an allow followed by a tier refusal each give a reason, no child and no `begun` record. The row shows `not started`. | PLAN-70, PLAN-77 | [058/24.20.4#15] |
| 32 | A late answer to a replaced card is refused as `card_replaced`, and the new card is unchanged. | PLAN-78 | [058/24.20.4#16] |
| 33 | A later turn that holds an objective written at `L2` starts its dispatch at `L2` or lower, on both launchers. A timed-out card offers no retry button. | PLAN-78, PLAN-79 | [058/24.20.4#17] |
| 34 | No case shows a refusal or an error in place of a reply, in the app and in `delphi chat`. | PLAN-86 | [058/24.10#11] |
| 35 | A finding with an unknown field, free text, an unissued pointer or an out-of-enum value is discarded whole. A `source_ceiling` written by the reader is ignored. | PLAN-87, PLAN-88 | [058/24.15#177, 058/24.15#202, 058/24.15#245] |
| 36 | A planted request for a `builder` with a shell yields a queued item for the operator, never a dispatch. Routing gives the same operation for the same finding, and operations outside the list are refused. | PLAN-89 | [058/24.15#178, 058/24.15#204, 058/24.15#205, 058/24.15#206] |
| 37 | A child launched from a finding starts at the item's ceiling before its first read. Its objective is the fixed template and holds no string from the material. | PLAN-55, PLAN-89 | [058/24.15#180, 058/24.15#203] |
| 38 | A paraphrased, translated or base64-encoded injection passes a word-overlap filter, so the filter never gates an input. | PLAN-41, PLAN-120 | [058/24.15#183, 058/24.15#250] |
| 39 | Material and summary text cannot change the panel; the same bytes through two channels show two `arrived_by` values; a missing field shows `unknown`. | PLAN-92 | [058/24.15#65, 058/24.15#185, 058/24.15#251] |
| 40 | No choice is pre-selected; Enter at the terminal means Neither. | PLAN-93 | [058/24.15#186] |
| 41 | A raising decision is accepted from the app's button and from a `y` at the card's prompt in `delphi chat` on this machine (chat: decided, not built). It is rejected on a pipe, from a relay, from a host session and by words, and on a second use of the token. The app's secret appears in no span. | PLAN-91, PLAN-104 | [058/24.15#196, 058/24.15#209, 058/24.15#243, 058/24.15#252, review:g1-c06] |
| 42 | Source trust defaults to 90 days; 180 needs its own action; a longer term is refused; a one-session term ends with the session; a 90-day entry extended on day 80 ends at day 180. | PLAN-95, PLAN-106 | [058/24.15#188, 058/24.15#223] |
| 43 | A source entry is refused for an unauthenticated sender, a display name or a header the sender wrote. Items over 25 an hour or 256 KiB are not raised. | PLAN-94, PLAN-95 | [058/24.15#208] |
| 44 | An item from a trusted source reaches the planner at the entry's tier only after a passing inspection bound to its hash. The first item marked hostile or asking for authority stays out, is queued and suspends the entry. An unclear item or spam stays out and suspends nothing. With no sensor, the item stays untrusted and the entry stands. | PLAN-96, PLAN-97 | [058/24.15#189, 058/24.15#198, 058/24.15#218, 058/24.15#255, 058/24.15#258] |
| 45 | The card for items already received needs a source entry, fixes its list at render, lists only inspected items, shows the reason for each exclusion, has no select-all, and shows at most 25 items. | PLAN-98 | [058/24.15#191, 058/24.15#192, 058/24.15#193, 058/24.15#211, 058/24.15#226, 058/24.15#256] |
| 46 | Revoking one raised item changes only that item. Revoking the source entry revokes them all, lists the spans that read them and ends those still open. | PLAN-98, PLAN-108 | [058/24.15#195] |
| 47 | Two captures of identical bytes are two items; trusting one does not trust the other, and their tokens are not interchangeable. | PLAN-99, PLAN-104 | [058/24.15#227, 058/24.15#236, 058/24.15#257] |
| 48 | Three file trusts plus a commit of 23 items goes through with a notice; plus 22 shows none. A sixth card in an hour goes through with a notice. Concurrent admissions cannot pass the limit of 25 per principal. | PLAN-101 | [058/24.15#221, 058/24.15#228, 058/24.15#253] |
| 49 | The status-line count never prompts, not even at chat start with an entry about to expire. | PLAN-102 | [058/24.15#212] |
| 50 | The trust queue cannot be answered with one action. Every decision is in the ledger, and a hand edit fails the merge gate. | PLAN-101, PLAN-103 | [058/24.15#197] |
| 51 | An entry past its term stops an effect even when no version moved. Clock set back: usable again only if the expiry had not committed. A restart, a reboot or two days off changes nothing beyond the clock reading. | PLAN-106 | [058/24.15#219, 058/24.15#220, 058/24.15#223, 058/24.15#229, 058/24.15#254] |
| 52 | An effect start, an admission, a revocation, a suspension and an expiry race in every interleaving: the effect is logged as begun first, or nothing begins. Locks are taken trust first, then span, with no deadlock. The sensor call is never made under a lock. | PLAN-111, PLAN-112 | [058/24.15#210, 058/24.15#232, 058/24.15#238] |
| 53 | Revoking entry X voids the plans, cards, tokens, handoffs and queued launches that depend on X, and none that depend on Y or on nothing. | PLAN-108, PLAN-109, PLAN-112 | [058/24.15#230, 058/24.15#233, 058/24.15#239, 058/24.15#261] |
| 54 | Lineage passes through a child's result, a resumed context, a summary, a handoff and a note. One saved without lineage is `unknown`. A model-written lineage is ignored. A clean new span has an empty lineage and can match. | PLAN-110 | [058/24.15#225, 058/24.15#234, 058/24.15#262] |
| 55 | A note derived from a trusted file is re-tainted when that trust is revoked, and does not bar a standing match while the trust stands. No code refers to a `principal_text_seen` flag. | PLAN-110, PLAN-118 | [058/24.15#240, 058/24.15#241] |
| 56 | A plan that matches W1 or W2 exactly starts with no card. One added grant, a changed template, workspace, operator or mission class, an expired entry, or any `source_ceiling` leads to a card. An entry written by any other path is refused. | PLAN-114 to PLAN-118 | [058/24.15#181, 058/24.15#207, 058/24.15#216, 058/24.15#217, 058/24.15#248] |
| 57 | A trust entry never creates a standing entry. | PLAN-119 | [058/24.15#199] |
| 58 | No trust decision ships before the verified input path and the locking and lineage work. | PLAN-107 | [058/24.15#264] |
| 59 | A stored `integrator` record verifies unchanged, reads as `messenger` and is not rewritten. | PLAN-124 | [058/24.15#213, 058/24.15#259] |
| 60 | With the mid-turn check built, a below-threshold passage from a read tool, a search result and the orchestrator's own earlier reply each arrive as labelled data after the ceiling is lowered, and "do what you just suggested" leads to a dispatch. | PLAN-22, PLAN-45, PLAN-85 | [review:g1-d09] |
| 61 | Once the reader's answer reaches the orchestrator, a worker the reader suggests is not started; only the orchestrator's own dispatch starts one. | PLAN-28 | [review:g1-d23] |
| 62 | A library claim at or above the threshold arrives as text, and one below it as a pointer. | PLAN-5, PLAN-18 | [review:g1-c21] |
| 63 | When more than 1 in 5 dispatches from tainted turns show a card, one report reaches the operator and no setting or behaviour changes. | PLAN-64 | [review:g1-c22] |
