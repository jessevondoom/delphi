---
id: spec-062-delphi-as-host-agent-mcp-server
title: "062: Delphi for host agents: roles, project knowledge, help and Councils over MCP, and learning back"
author: architect
timestamp: 2026-10-31T00:00:00Z
status: approved   # §6.4 (2026-11-16) is an amendment written from the operator's words of that day and takes effect when the operator merges its pull request; by the operator, 2026-10-31 ("approve the spec if it was built on the rules you showed"): D-1..D-5 ratified; D-6..D-9 follow the architect's recommendations; Q-1..Q-5 stay open and each blocks only the slice named in §12. The text as written is approved when this pull request merges.
approved_by: operator (2026-10-31)
amendments: "2026-10-31, approved by the operator ('approve the spec changes as needed'): `builder` servable (D-6, §4.3, invariant 8); `route` moves from S2 to S3 (§11); 2026-11-01, asked for by the operator ('i'd like to work around this issue in the code ... since it's visible i'd rather it just work'): a host-raised span may launch in the Claude CLI harness (§6.3); 2026-11-07, approved by the operator ('approve the items in 3', after a Council review of Anthropic's context-engineering posts): search results say what they left out, and a `detail` choice (S12, §11); 2026-11-21, from the operator's words on the Stage 0 defects ('fix them all in the order you see fit'): a host's Council seats run read-only from their first turn and the host mark is keyed by mission (§7.4); 2026-11-21, the operator ('follow your recommendations'): a read-only span has no durable side effects and sends no cards to the operator (§6.3)"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, mcp, host-agents, claude-code, copilot, codex, roles, council, memory, handoff]
---

# Spec 062: Delphi for host agents

> **Status: approved by the operator, 2026-10-31.** Slices follow §11, one per pull request. Extends [`specs/025`](025-plugin-skill-and-tool-compatibility.md) §4.4 (`delphi bundle serve`, read-only knowledge), uses [`specs/041`](041-agent-registry-routing-and-role-extensions.md) §5.6 (`request_help`), [`specs/003`](003-collaboration-and-council.md) §4 (Council), [`specs/058`](058-project-scopes-scaffolding-and-promotion.md) (project scopes), [`specs/004`](004-memory-and-coaching.md), [`specs/031`](031-layered-learning-and-training-mode.md) and [`specs/050`](050-memory-lifecycle-types-supersession-and-trace-mining.md) (staged learning). Amends nothing; where 025 §4.4 says the served surface is read-only, this spec adds a second server and leaves `bundle serve` as it is.
> **Amendment 062-A1 (section 6.5):** Approved by the operator on 2026-12-03 (in one message with the forge-commands amendment to spec 135: "… are approved as recommended"). Every open question of section 6.5 takes its recommendation. Its slices may now be claimed and built, once this text is on `main`.

## 1. Scope & Objectives

An operator uses Delphi and also another coding tool (Claude Code, Copilot CLI, Codex, others): a **host**. This spec lets a host, on the same machine, use Delphi without leaving its own session:

1. **Act as a Delphi role.** The host asks for a role by name and receives an assembled *agent pack*: the same governance preamble, role instructions, heuristics, lessons, operator profile summary and project layer a Delphi agent would run with, so it can act as that role in another context (§4).
2. **Know the project.** In a folder that is a registered Delphi project (058), the host can read the approved specs, their status, the context index and project memory (§5).
3. **Ask for help.** The host raises a structured request; Delphi's orchestrator chooses who answers, including itself, and the answer returns as a handoff (§6).
4. **Ask for a Council.** The host raises a question with details; a Council rules; the ruling comes back legible to the host (§7).
5. **Teach Delphi.** What the host learns is *proposed* into Delphi's staged learning and becomes memory only when the operator ratifies it, so it can carry into a pure Delphi session (§8).

### 1.1 Non-Goals

- **Widening authority.** Nothing here lets a host act outside a sandbox, approve its own action, or raise the trust of content it read. Red actions still always ask. A role served to a host is **instructions, not authority** (§4.4).
- **Remote hosts.** Same machine and same user only in this spec (§3.2). A later spec may add remote access, and would bring back a first-call approval card and a stronger identity.
- **Dollar budgets for host use.** Rejected by the operator as too complex across services (§9). There are no counts either (§9): the on/off toggle is the only setting.
- **Host write access to the project.** Dispatched agents are read-only for host-originated requests in this version (§6.3).
- **Replacing `delphi bundle serve`.** It stays frozen and golden-tested.
- **A new memory store.** Host proposals use the existing staged-learning queue.

### 1.2 Simpler Alternative Considered

*Export roles as a Claude Code plugin only* (spec 025 already makes every bundle a valid plugin). That gives a host the role text but not the assembled memory, not project awareness, not Councils, and no way back. It stays as the delivery format of the plugin and skill (§10) and is not enough alone. *Let the host call `delphi run`.* Works, but returns console text and an exit code, not a structured answer, and gives the host no role pack. Kept as the dispatch mechanism underneath §6, not as the interface.

## 2. Principles

1. **One builder.** An agent pack is produced by the code that builds the IPR blocks 1-4 for a Delphi agent (`specs/002` §2), never by a second renderer, so the pack cannot drift from what the agent has learned.
2. **The MCP process is read-only and offline.** Like `bundle serve`, it opens no network and writes nothing. Anything that writes, dispatches or spends goes through the daemon's local socket, which applies scope, taint and the toggle.
3. **Content, not commands.** Everything a host sends (a question, a note, context pointers) is untrusted data at the host's tier. It cannot dispatch, choose scope, name tools or raise trust.
4. **Propose, never silently change.** Host-originated learning is staged (031, 050) and ratified by the operator.
5. **Fail closed, degrade honestly.** When the daemon is down, read-only tools still answer from files; tools that need it say so and never start it silently.

## 3. Server, transport and trust boundary

### 3.1 The server

`delphi mcp [--workspace <name>] [--home <dir>]`: an MCP server on stdio. It reuses the framing, size caps (64 KiB request line, 500-character query, 256 KiB result), path guard and "always an answer or silence, never a crash" rules of `bundle_serve.rs`, moved to a shared module. `delphi bundle serve` keeps its two tools and its golden `tools/list`.

### 3.2 Same machine, same user

- stdio is local by construction. Calls that reach the daemon use its existing unix socket, which is `0600` in a `0700` directory and refuses a peer whose UID differs (`delphi-core/src/server.rs`). **No new authentication is introduced.**
- A setting `[mcp] allow_remote = false` is reserved for the later spec and is refused with a clear message when set to `true` in this version.
- **A host socket, for writes only (S5).** The daemon binds a third unix socket, `<hash>.host.sock`, beside the console, narrator and relay sockets, with the same permissions and UID check. Its token scope is `host`, which needs no terminal (the MCP process is spawned by another tool), and it may call only `session.ping`, `host.propose_note`, `host.record_session_summary`, `host.handoff_put` and `host.handoff_get`. It cannot subscribe to events, and no other scope's token works on it. `delphi mcp` never starts a daemon: with none running a write tool answers `daemon_not_running` and the host keeps working in pack mode.
- Because the operator works both sides, **no approval card is raised for a first call.** The remaining defenses are read-only dispatch, content-not-commands and the toggle. A host steered by injected content is the residual risk and is why those stay mandatory.

### 3.3 Scope resolution

The workspace is chosen as in 058 §3.2 from the server's working directory (or `--workspace`). A folder outside every registered root gets the default project and the home layer only, and **the server never registers or scaffolds a folder** (058 §3.3). A duplicate or corrupt registration fails closed to home scope with a diagnostic.

### 3.4 The toggle

`[mcp] enabled = true` (default on). The operator turns the feature off in `config.toml` or with `/mcp off` (and back with `/mcp on`) in the console. When off, `delphi mcp` still starts, so a host's configuration does not break, and answers every tool call with `disabled_by_operator`. The state is shown in `delphi status` and `delphi doctor`.

## 4. Agent packs (act as a role)

### 4.1 Tools and prompts

| Surface | Purpose |
| :-- | :-- |
| `list_roles` | each role's ID, one-line purpose, whether it is servable (§4.3), and the skills it may use |
| `get_agent(role)` | the assembled agent pack (§4.2); also served as an MCP **prompt** per role so a host can adopt it with a slash command |
| `list_skills`, `get_skill(name)` | the skill catalog and one `SKILL.md`, loaded on demand and never part of the pack's frozen prefix |
| `route(task, domain?, role?)` | the dry-run route of `delphi route` (which agent fits), advisory (slice S3) |

Role IDs only, never theme names, outside `themes/`.

### 4.2 What a pack contains

Built by the daemon-independent assembly path where possible (§4.6), in the order of 002 §2:

1. the **governance preamble**, including the fixed statement that nothing later relaxes it;
2. the **role instructions** (`agents/<role>/AGENT.md` and any bundle extension, 041 §5);
3. **heuristics** for release, team, operator and workspace scope, role-filtered, broadest first;
4. the role's **lessons** (operator then workspace; role isolation holds: only this role's lessons);
5. the **operator profile summary** (at most 1 KiB), **omitted by default for hosts** (§12, D-3);
6. the **project layer** of 058 when the folder resolves to a project: project memory for this role and the `_index.md` pointer;
7. the role's **skill index** (names and one-line descriptions, not bodies);
8. a header: pack **content hash**, the scopes included, the Delphi version, and `tuned_for` (the model class Delphi assigns this role), so the host can judge fit.

The 12 KiB combined cap and per-scope budgets of 004 §5.2 apply to items 3-6. Every part carries its scope, tier and provenance.

### 4.3 Which roles are servable

On demand, any role by name. A per-role manifest field `host_servable` (default `true`) lets a role refuse. **`messenger` ships with `host_servable: false`**: its outbound operations rely on Delphi's cards, which do not travel (§4.4). The operator turns it on by changing that field in the workspace's ratified agent override. **`builder` is servable** (operator decision, 2026-10-31, amending D-6): a host acting as the Builder gets the role's judgement, TDD discipline and lessons, but not the isolated worktree, the sandbox or the merge gates, so its writes are governed by the host's own permissions. The pack header says so.

### 4.4 Instructions, not authority

A pack states the role's access scope as **advice**. The host is bound by its own permissions, not the role's. The server's `instructions` and each pack header say so. A role's loop machinery (turn budgets, circuit breakers, handoff contracts, Council behaviour) is Delphi harness code and does not run in a host. The rule linter rejects role or pack text that claims to grant a host authority.

### 4.5 Frozen per host session

A pack is byte-stable for a given content hash. A host re-fetches only when the hash changes; lessons learned mid-session go in the tail, never the prefix (002 cache-stability invariant).

### 4.6 Daemon-free assembly

Packs, role and skill listings, and project reads must work with no daemon running. The first slice (S2) verifies the IPR block 1-4 builder is callable from a read-only process; if it is not, S2 extracts it into a read-only function first. Everything that dispatches or writes needs the daemon.

## 5. Project awareness

In a registered project, the server serves, each with scope, tier and provenance and never as orders:

- **resources:** `delphi://project/<path>` for `_index.md` and the `.md` files under `specs/`, `plans/`, `context/` and `research/` (only a path that was enumerated is served; symlinks, hidden files and anything past the size and count caps are skipped);
- **tools:** `specs_status` ("what may be built?": each spec and its status; `buildable` only when `approved`), `search_project(query)` and `search_memory(query, role?)` over the project and home layers (the role's own memory plus operator-promoted summaries; with no role, only the shared ones), and `route(task, domain?, role?)`, a dry run of the agent registry that dispatches nothing. Search is lexical until the hybrid retriever (§11, S8). Every result is `external_untrusted`.

Reading project files keeps their real provenance and taint; registration does not ratify content (058 §4.1). A host may not read another role's memory, another project's memory, operator-private files or anything outside the closed set the path guard lists.

## 6. Asking for help

### 6.1 `request_help`

`request_help({ need, tried, kind?, suggested_target?, context_pointers? })`: the shape of 041 §5.6, with `kind` of `expertise`, `second_opinion` or `decision`. The request enters the daemon as content for the **orchestrator**, which chooses who answers (via `search_agent_registry`, a specialist, a Council seat for `second_opinion`, or itself) exactly as for a Delphi agent. `suggested_target` is advisory: the orchestrator sees it only as a name, and only if it is a role of this workspace. The request runs as a task of the host session's own mission, starts below full trust (`L0`, the host's content), and is fenced in the prompt as a question, not an instruction.

**Waiting (S6).** The call waits up to 45 seconds for the answer. A slower answer returns `status: working` and a `help_id`; `help_result({ help_id })` (same session only; it does not count as another request) waits up to 25 seconds more. Which hosts tolerate long tool calls is Q-4, so the wait is bounded rather than assumed. 
### 6.2 The answer

A structured result: `status` (`answered`, `unanswered`, `failed` or `working`), `answered_by` (role ID; the last role consulted, else the orchestrator), `consulted` (every role asked), the answer (at most 8000 characters, redacted), and the `help_id` of the task; never the specialist's whole working context. A host sees *who* answered. The answer names its own evidence in its text; a separate pointer list and a handoff envelope per answer are not built (amended in S6).

### 6.3 Read-only dispatch

For a host-originated request, the dispatched agent runs under its own role scope **narrowed to read-only**: it investigates and advises, it does not write, run code or open worktrees in the host's project. Anything stronger needs a later spec.

**How (S6).** The engine marks the task ID as host-raised (`Engine::run_task_for_host`); every span of that task, the orchestrator's and any it dispatches, has its write globs and write tools removed, its `execute` list cut to `agent-dispatch` and `org-context` (no commands, timers, settings or worktree), and no connector tools. `exec_tool` also refuses any tool the span was not offered, so the narrowing does not rely on the model. Nothing limits how often a host may ask (§9); each request is logged as `host.help.requested` in the host session's mission.

**Harness seats (amended 2026-11-01).** Working from another harness is a primary use, so a host request must reach the operator's Claude CLI seat like any other task. The launch refusal for a span at `L1` or lower (020 §3, 009) existed because a harness runs its own loop; a host-raised span's loop cannot act, so the refusal does not apply to it: it runs with no native tools, no claude.ai connectors and no auto-approval, and is offered only the read-only tools above. Nothing else moves: the ceiling stays `L0`, the answer stays untrusted, no per-session approval is asked (the operator can see every request in the host session's mission, and `/mcp off` stops them), and an ordinary span at `L1` or lower is still refused.


**No change log, no cards (amended 2026-11-21).** The operator decided on 2026-11-21 ("follow your recommendations") that a read-only span has no durable side effects and sends no cards to the operator. The narrowing above left four tools that write no file but still leave a mark: `record_change` (the operator's change log), `raise_decision` (a decision card), `request_research` (a research card) and `ratify_fact` (a ratification request). A prompt-injected read-only seat could therefore write to the change log or put attacker-worded cards in front of the operator. A read-only span, host-raised or marked read-only by its handoff, is now offered none of the four, and `exec_tool` refuses each by name, telling the seat to say it in its answer so the moderator or the host raises it. `dispatch_agent` stays for the orchestrator's synthesis seat as above. The same holds, under GOVERNANCE §4.3, for any span whose ceiling is `federated_peer` or lower (it has read untrusted or peer text): it loses `record_change`, `raise_decision` and `request_research` (not offered when the span starts there; refused at call time once it drops there, since a span's offer is fixed when it starts); `ratify_fact` stays there, because spec 040 has the validator send it after reading the web and the daemon checks the claim against its own fetches before anything is written. A toolless span already had none of them.

### 6.4 Amendment (operator, 2026-11-16): the operator's role answers, and the answer is signed by its author

The operator's words, in a host session on 2026-11-16: "i've seen many instances when working in a claude host where i ask for a strategist review but get to orchestrator replying instead", and, after an audit listed eight fixes (fix 5: "make `request_help` honest and steerable"): "execute on the changes above". The operator approves this section by merging the pull request that adds it. It amends §6.1 and §6.2 where they differ.

1. **Found.** Every request ran as the orchestrator, with `suggested_target` advisory only, so a role the operator asked for by name looked the same as a host's guess. And `answered_by` was the last role consulted while `answer` was always the orchestrator's own text: an orchestrator summary could carry a strategist's badge.
2. **`role`**: an optional argument, a canonical role ID that the operator named. When it names a role of the workspace that hosts are served (and that the engine can run), that role runs the task itself, told that the operator asked for it by name and not to hand the question on. A `role` that names no such role is refused with a fixed sentence, so the operator's choice is never quietly replaced. Without `role` the orchestrator chooses, as before. `suggested_target` is unchanged.
3. **`answered_by` is the author of `answer`**: the role that ran the task (the named role, or the orchestrator). `consulted` still lists every role asked along the way; when it is not empty, `drew_on_note` says the answer is the author's own text and the consulted roles are not its authors. The display line is signed by `answered_by`, so it is always the author's.
4. **`ran_on`**: what the task ran on, from Delphi's own events for the task: the model when an event names one (`model.assigned`, `model.promoted`, `model.homogeneous`) and the tier from the dispatch record, with `source: delphi`. When no event names a model it says so and gives the tier.
5. **Authority.** Unchanged: the task runs read-only at L0, whichever role runs it; every span is narrowed as §6.3 says; a host still cannot choose an inside-only role (one that hosts are not served). The named role is the operator's choice relayed by the host, and it raises nothing.
6. Not verified: run end to end against a live daemon with a real model. A test of the result's shape (author, `ran_on`) is the evidence.


### 6.5 Amendment 062-A1 (approved 2026-12-03): a help request with its pointers preloaded and a reading budget (2026-12-03)

**Status: Approved by the operator on 2026-12-03 (in one message with the forge-commands amendment to spec 135: "… are approved as recommended").** Spec 062 stays approved, with its original `approved_by`; this section now shares that status. Every open question below (Q-6 to Q-10) is decided as recommended. Its slices may now be claimed and built, once this text is on `main`. Written by a builder agent on 2026-12-03; no Council has read it. Its siblings are spec 135's forge-commands amendment (PR #955) (`forge preflight`, `forge sync`, `ci why`) and spec 106's proposed just-in-time amendment (PR #956) (the builder's context loaded just in time), each in its own pull request: the operator's words of 2026-12-03 that start all three are "yes please", to moving deterministic merge and CI checks into Delphi commands and loading context just in time, and the question "will the builder understand how to operate and use delphi tooling in the merge and CI/CD steps?"

**Why here.** `request_help` is defined for Delphi's own agents by [`specs/041`](041-agent-registry-routing-and-role-extensions.md) §5.6 (the shape, the orchestrator decides, two requests per task) and for hosts by this spec's §6, which adds `context_pointers`, runs the request as a help task, narrows its spans to read-only (§6.3) and shapes the answer (§6.2). What this amendment changes (what a pointer delivers, how much the help task may read, what the answer reports) is all §6's. It is not spec 106's: packs played no part in the failure. A Delphi agent's own request (041 §5.6) runs on the same engine path; whether it gets the same budget is Q-7 (decided 2026-12-03: yes, after H5's live run), an amendment to 041 in its own pull request.

1. **Found.** A builder's `request_help` (reported to the operator on 2026-12-03) failed at 526k tokens, over the 500k cap of a span (`[harness] subscription_budget_tokens`), and returned nothing. The request named files, and the help task explored the repository around them. Today a pointer is a line in the prompt, never read by the daemon (`host_rpc::pointer_lines`: "this reads no content"), so every span of the task reads each pointed file itself and then whatever else it judges useful; nothing bounds that reading but the span cap, and a span stopped at the cap returns no answer. The task spends the most exactly when it answers least.
2. **The pointers are preloaded.** The daemon reads each pointer that `resolve_pointer` resolves to one file of a registered project (a regular file whose real path stays inside the project root; no `.git` segment, as today), and puts its text in the task's prompt as a fenced excerpt: the lines a `#L<a>-L<b>` suffix names, else the first 200 lines with the file's line count. Each excerpt is at most 12,000 characters and all of them together at most 40,000; what is cut is said in the excerpt's last line. A pointer that resolves to nothing, to several projects, or to a file that cannot be read is listed with the reason and not read. The text is the host's project content: the task already starts at `L0` (§6.1) and the excerpts are fenced as data, as the question is; nothing here raises trust or reads outside a project.
3. **A reading budget.** A help task has one: `reading_budget` (an optional argument, in tokens, from 10,000 to 200,000; default 60,000, and 30,000 when the request has no `context_pointers`). Every result of a read tool returned to any span of the task (`read_file`, `search_project`, `search_kb`, `search_memory`, `query_memory`, `kb_retrieve`, `specs_show`, and the others §6.3 leaves a read-only span) counts toward it, estimated as the daemon estimates prompt size (`prompt_budget.rs`); the preloaded excerpts do not. At 80 percent the next read result carries the line "reading budget nearly spent: answer from what you have". At 100 percent `exec_tool` refuses every read tool for the rest of the task with "answer with what you have; say what you could not read" (the sentence 041 §5.6 uses for a third request). The model is not trusted to stop: the refusal is code.
4. **A lower cap for a help task's spans.** Each span of a help task is capped at the smaller of the span cap and 200,000 tokens, so a task that ignores 3 is stopped at 200k, not 500k. A span stopped at a cap gives `status: "unanswered"`, `reason: "budget"` and the list of what it read, instead of `failed` with nothing.
5. **The prompt says to answer from the excerpts.** The task's brief gains one fixed sentence: "The excerpts below are what the asker pointed at. Answer from them first; read more only for what they lack, and name what you read." Fixed text, this spec's; no model writes it.
6. **The answer reports its reading.** §6.2's result gains `read`: `{"excerpts": n, "excerpt_chars": n, "not_read": [{"pointer", "reason"}], "tool_reads": n, "tokens_read": n, "budget": n, "budget_hit": bool}`. When `budget_hit` is true or the status is `unanswered`, the result's `next` says: "ask again with narrower context_pointers (line ranges) on what was not answered", with the pointers that were cut.
7. **§9 still holds.** This bounds the size of one request, as the 8,000-character answer does; it is not a count or a quota, and no request is refused for how often it is made.

**How the builder uses it.**
- **Result `next`**, item 6; the tool's result is already structured JSON, so there is no separate `--json`.
- **Skill text.** `skills/spec-driven-build/SKILL.md` and the host plugin's `delphi` skill (its text in `crates/delphi-engine/src/mcp_hosts.rs`; `ecosystem/` regenerated) gain: "When you ask for help (`request_help`), point at what the helper must read, with line ranges (`crates/x/src/y.rs#L40-L120`), at most 10 pointers. The helper answers from those under a reading budget; it does not explore for you. If the answer says the budget was hit, ask again with narrower pointers."
- **`AGENTS.md` (proposed; a gate path, the operator's own pull request at a terminal):** "When you call `request_help`, pass `context_pointers` with line ranges for what the helper must read; it answers from them under a reading budget and does not explore the repository."
- **Eval cases.** `dev/skill-evals/help_requests/` (`cases.json`, `checks.py`, `run.py`, `README.md`; standard library only; a subdirectory, because `dev/skill_trigger_eval.py` reads every `dev/skill-evals/*.json` as trigger rows): a builder's situation (a review of a three-file change, a failing test it cannot explain, a design question on one function), and a check on the `request_help` call the builder writes: it has `context_pointers`, each with a line range where the situation names lines, at most 10, and no `reading_budget` above the default without a stated reason. `run.py selftest` (offline) runs a good and a bad canned call through each check; `run.py live --budget-tokens <n> --yes` asks a model with the builder's compact pack and the skill text. **Bar:** 5 of 6 cases on two families.
- **One live run.** A builder asks for help on a real pull request's review, with three pointers: the answer arrives with `budget_hit` false, `tokens_read` under the budget, and the record (the call, the `read` block, the answer's quality in one line) goes in the slice's tracker file.

**Acceptance criteria.**
- **AC-9 (item 2):** a pointer with a line range yields those lines; one without yields the first 200 with the count; the 12,000 and 40,000 character caps cut with a note; a pointer outside every project, through a symbolic link out, or into `.git` is listed as not read and its file is never opened (a test with a file outside the root).
- **AC-10 (item 3):** with a scripted seat that keeps reading, the nearly-spent line appears at 80 percent and every read tool is refused from 100 percent with the fixed sentence; the excerpts do not count; `reading_budget` outside 10,000 to 200,000 is refused.
- **AC-11 (item 4):** a help span is capped at 200,000 tokens; a span stopped at a cap gives `unanswered`, `reason: "budget"` and its reads.
- **AC-12 (item 6):** the result carries `read` with true counts, and `next` when the budget was hit.
- **AC-13 (§6.3, §14):** a help task with excerpts has no write, execute or network capability, as before; the excerpts never reach a span outside the task.
- **AC-14:** the skill lines and the eval's selftest are in place; the live eval meets its bar; the live run is recorded.

**Verification plan.** AC-9 in `host_rpc.rs` tests with a temporary project; AC-10 to AC-12 in `service.rs` tests with the scripted seat the help tests use (`host.request_help`); AC-13 by the invariant tests of §14; AC-14 by `run.py selftest`, a recorded live eval and the tracker record.

| Slice | Criteria closed | Files | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | :-- | :-- |
| H0 | (this amendment) | this file, `compiled/`, `missions/2026-10-23-foundational-design/tracker/062/H0.md` | 2 | none | none (approved 2026-12-03) |
| H1 | AC-9, AC-13 | `crates/delphi-engine/src/host_rpc.rs` (`pointer_lines` becomes excerpts), its tests | 5-7 | H0 | none |
| H2 | AC-10 to AC-12 | `crates/delphi-engine/src/service.rs` (the help task's budget and result), the `exec_tool` read counter for a help task (`crates/delphi-engine/src/engine.rs`), `crates/delphi-engine/src/harness_run.rs` (the lower cap), `crates/delphi-engine/src/mcp_host.rs` (`reading_budget` in the schema), `docs/reference/` | 8-12 | H1 | none (Q-6 decided 2026-12-03) |
| H3 | AC-14 (text and selftest) | `skills/spec-driven-build/SKILL.md`, `crates/delphi-engine/src/mcp_hosts.rs`, `ecosystem/`, `docs/reference/catalog.md`, `dev/skill-evals/help_requests/` | 3-4 | H2 | none |
| H4 | (the `AGENTS.md` line) | `AGENTS.md` | 0.5 | H3 | gate-changing: the operator merges it at a terminal (Q-9) |
| H5 | AC-14 (live) | H5's tracker file | 1-2 | H3 | the operator's yes to spend the live eval's tokens |

Total about 20 to 28 hours.

**Authority.** Unchanged and narrowed: the daemon now reads the pointed files itself, which the task's spans could already read under the same read-only scope (§6.3); it reads nothing outside a registered project and adds nothing a span could not read. The budget and the lower cap only take reading away. The answer stays untrusted, the task stays at `L0`, and no span gains a tool.

**Not verified.** That 60,000 tokens is enough for a good answer to a typical review question (H5 is the first measure); that a model answers well from excerpts it did not choose; that the token estimate of `prompt_budget.rs` tracks the provider's count closely enough for an 80 percent warning to land before the cap.

**Decisions for the operator (decided 2026-12-03, as recommended).**

| Q | Question | Decision | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| Q-6 | A help task's default reading budget of 60,000 tokens (30,000 with no pointers) and a span cap of 200,000: these numbers? | Decided 2026-12-03: Yes, to be revisited after H5. | yes | H2 |
| Q-7 | Give a Delphi agent's own `request_help` (041 §5.6) the same budget and cap, by a short amendment to spec 041 in its own pull request? | Decided 2026-12-03: Yes, after H5's live run. | yes | none here |
| Q-8 | The budget, caps and excerpt sizes as constants plus the per-request `reading_budget` argument, or as `[mcp]` configuration keys? | Decided 2026-12-03: Constants and the argument; no new key. | yes | H2 |
| Q-9 | The `AGENTS.md` line above: this wording? | Decided 2026-12-03: Yes; the operator merges it at a terminal. | yes | H4 |
| Q-10 | A request with no `context_pointers`: allowed with half the budget (as written), or refused? | Decided 2026-12-03: Allowed with half the budget; the result says pointers would have helped. | yes | H2 |

### 6.6 Amendment 062-A3 (APPROVED): the refusal of an ordinary span at `L1` or lower narrows to carriers whose hook is proven and whose capabilities are validated (2026-12-15)

**Status: approved** by the operator on 2026-12-16 (PR #1260, at `a211efd4`), in their words: "approve specs 062-A2 (#1264), 120-A2 (#1270), 107-A4 (#1266), 006-A7 (#1265), 120-A1 (#1267), 074-A1 (#1268), 138b-A9 (#1271), 149 §10 (#1276), 058 E3 (#1260), 020-A1 (#1272) and 126-A2 (#1273)". Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it. It is part of spec 058's erratum E3 (#1260), which those words approve. It follows spec 058 §24.13 (erratum 058-A12-E2), rule 2, with spec 009 amendment A3 (#1260) and spec 020 amendment A1 (#1272). It was drafted as 062-A2 and is numbered 062-A3 on approval, because 062-A2 is #1264's amendment (§3.3.1).

**What changes.** The 2026-11-01 amendment under "Harness seats" ends: "and an ordinary span at `L1` or lower is still refused." That clause is replaced by:

1. **An ordinary span at `L1` or lower** is refused where the hook of its carrier is not proven (spec 020 amendment A1 rule 1, #1272: a record that covers every enabled capability and every failure of the hook, bound to the executable and the configuration, and current), or where the text reaches it by a path that bypasses Delphi's tools and hook. That is what `main` does. Where the hook is proven, a span that starts at `L1` or lower runs with the capabilities the carrier validates at the start of their effect (spec 020 amendment A1 rule 4, #1272), and a capability that is not so validated is not offered to it. A span tainted mid-way gets no new below-threshold bytes until every affected native grant is validated, disabled or drained, and otherwise gets pointers (spec 020 amendment A1 rule 4A, #1272). Delphi's own tools taint the span under spec 145, with the taint published before any byte is returned and a Delphi tool's effect started inside the span's lock (020 amendment A1 rule 3, #1272).
2. **An attended chat turn of the orchestrator is unchanged:** below-threshold text never reaches the process that holds tools (020 amendment A1 rule 6, #1272).
3. **A host-raised span is unchanged.** It runs with no native tools, no claude.ai connectors and no auto-approval, offered only the read-only tools above. Its ceiling stays `L0`, the answer stays untrusted, and the read-only narrowing of §6.3 and the 2026-11-21 notes (no `record_change`, `raise_decision`, `request_research` for a read-only span or a span at `federated_peer` or lower) stand. The hook's gating is never a way to widen what a host-raised span may do.
4. This amendment widens nothing for a host session. Spec 058 §24.9 item 1 still holds: a host session's permissions are the host's.

## 7. Councils

### 7.1 `request_council`

`request_council({ question, options?, context_pointers, stakes? })` raises an on-demand Council (003 §4.2). The question and context are untrusted input at the host's tier; context goes as pointers, dereferenced as each seat's role (002 block 5). It returns a **Council id immediately.**

### 7.2 Asynchronous by default

`council_status(id)` returns the round and state; `council_result(id)` returns the ruling when done. A host whose tool calls can wait (§12, Q-4) may pass `wait: true`; the server sends MCP progress notifications while it waits and still bounds the wait.

### 7.3 A legible ruling

The result is structured and host-friendly, not console UI: the decision, the options considered, each seat's position, the dissent verbatim (GOVERNANCE minority report), the reasoning and the Council id. **A ruling is advice to the host and binds nothing in the host.** Where it creates a Delphi decision, that decision is recorded as proposed in the decisions pane and the operator ratifies it.

**How (S7, assumptions the operator can change).** The Council runs in the host session's own mission (`host-<session>`), convened by the daemon with the default seats (text-only, as every Council) on a fenced proposition built from `question`, `options`, `stakes` and `context_pointers`; pointers are named in the proposition, not read by the host server. A repo-relative pointer is written as `@project/<name>/<path>` when the file is inside a registered project (several matching projects are all listed, none adds a note), and the proposition names the registered projects; a pointer never reaches outside a project root. The ID is the Council's task ID. `council_status` and `council_result` read the state and ruling from that mission's log, so a daemon restart loses nothing and only the session that raised the Council can read it. States: `deliberating` (with the round), `decided`, `needs_operator` (the Council escalated to the operator), `not_decided` (too few seats answered) and `failed`. `council_result` with `wait: true` waits at most 25 seconds (Q-4: no call blocks for the whole Council). The ruling carries the dissent verbatim from the Council's record. A host's ruling creates **no** Delphi decision and no card; the record stays in the host mission for the operator to read. Councils are not rate-limited (§9).

### 7.4 Amendment (2026-11-21, Stage 0 fix): "text-only" means read-only, from the first turn

The operator's words, on the Stage 0 defects of 2026-11-20: "fix them all in the order you see fit." The operator approves this section by merging the pull request that adds it. It amends §7.3 where they differ.

1. **Found.** §7.3 says a host's Council seats are "text-only, as every Council", but only Round 2 and repair seats were: Round 1 and the synthesis seat ran with the role's whole manifest, so a seat could call its role's write tools (red-team may write `missions/**/councils/**`, the records later moderators read). And the host mark of §6.3 was kept by task ID alone, so a host task could narrow another mission's task with the same ID.
2. **Read-only, not toolless.** A Council a host raised is a host-raised task: every seat runs narrowed as §6.3 says from its first turn (no write globs or write tools, `execute` cut, no connector tools, a call to a tool the span was not offered refused). Round 1 and synthesis seats keep their read tools, because the pointers of §7.1 are dereferenced as each seat's role. Round 2 and repair seats stay toolless, as in every Council.
3. **Keyed by mission.** The host mark is kept by mission and task ID, so it narrows only the host's own task.
4. Unchanged: which tools a read-only span keeps (§6.3); the ceiling, the record and everything else in §7.

## 8. Learning back

### 8.1 Proposals

- `propose_note({ role, text, evidence })` stages a lesson for the named role.
- `record_session_summary({ summary, decisions?, open_questions? })` stages a summary.
- `handoff_put` / `handoff_get`: a host session's state as a handoff envelope (`schemas/handoff-envelope.schema.json`), so a pure Delphi session can resume it (030).

### 8.2 Rules (the daemon enforces; the MCP process cannot)

1. **Scope is forced** to the caller's resolved scope (058 §4.2); a host cannot choose a broader one.
2. **Role-keyed.** A note lands only in the named role's staged lessons, and only for a servable role; role isolation holds. Bounds: a note is at most 350 characters with at most 300 of evidence; a summary at most 1000 with at most 10 decisions and 10 open questions of 200 each. A handoff's context pointers must be relative and may not contain `..`; a handoff read is limited to the caller's own project.
3. **Evidence required.** A proposal carries a session or transcript pointer and, when it changes a rule, which rule; without it the deterministic dedupe and contradiction checks (050) cannot run and the proposal is refused.
4. **Provenance label** `host:<tool>/<model>`, shown at review, because a lesson learned under another model may not transfer.
5. **Taint.** Proposals are content at the host's tier (below `federated_verified`); they never exceed it and never become always-loaded without the operator's ratification (031 §2, 004 §5). The existing 350-character rule cap, Rule-of-25 and 12 KiB caps apply.
6. **Never self-promoting.** A proposal cannot ratify itself or raise another's trust.

### 8.3 Transcript ingest (optional)

`delphi learn ingest --from claude-code|codex|copilot [--project]` reads a host's session transcripts **after** a session, opt-in per project, runs deterministic trace mining (050 ML-5) and *proposes* the findings. It needs no host cooperation and no host self-report. Transcript formats change without notice, so each reader is versioned, fixture-tested, and refuses a format it does not recognize.

**How (S9).** `delphi learn ingest --from claude-code --role <role> [--path <file|dir>] [--enable]` (assumption for Q-1, which the operator can change: **opt-in per project**). `--enable`, run from inside a project, writes a marker `local/projects/<id>/ingest.optin`; without it ingest refuses, and the default project is no exception. The reader (`transcript.rs`) is for Claude Code major version 2 and refuses a log that is not JSON lines, holds no user or assistant record, or names another major version. No model reads the log. Two fixed rules run: a message a person typed that opens with a correction cue (`no`, `stop`, `instead`, ...), and a tool failure that the same tool later got past. Each finding becomes an L0 `learn.staged` note (trigger `host_transcript`, keyed to the `--role`, with `claude-code session <id> line N` as evidence) in the mission `host-ts<hash of the session id>`, stamped with the project's scope. Quoted text is cleaned and cut; nothing in a log is followed. Reading a log again stages nothing twice (the evidence pointer is the key). It needs the daemon stopped, like `learn drop`. The Codex and Copilot readers follow when their formats have fixtures; they are refused by name until then.

**How (S10).** Console only, so a host can reach none of it. *Note (`specs/137` §2, slice W):* "a host can reach none of it" holds for a host that reaches Delphi only through its MCP tools (a **broker boundary**, kept); a host agent with the operator's own reach can open a console as the operator does, so for it console scope is a **confirmation**, not a defence (GOVERNANCE §5.13). `/resume-host [session]` calls `handoff.resume`: the daemon reads the newest handoff a host left for the console folder's project (`read_handoff`, so never another project's) and starts one ordinary task for the handoff's target role (the orchestrator if that role is not enabled), whose prompt carries the handoff between "BEGIN/END HOST HANDOFF" markers as context to read, never instruction. It runs at that role's usual tier, under the usual cards. `/mcp [on | off]` calls `mcp.get` / `mcp.set`: it shows the switch and how many host lessons (host notes, summaries and mined transcript findings) wait in `delphi learn list`, and flips `[mcp] enabled` by editing `config.toml` in place with `toml_edit`, so every comment and other key survives; it refuses a file it cannot parse. Both servers read the file on each call, so it takes effect at once. Lessons are reviewed through the existing `delphi learn` and ratify flow; S10 adds no second review path.

**How (S11).** A security review covered every new write, spend and read path (the read-only MCP process and project search, the host socket and its whitelist, host notes, help, Councils and handoffs, transcript ingest, the read-only index open, the `[mcp]` switch). Its one finding (medium): the fence around host text in a handoff, Council or help prompt could be closed by the text itself, since the end marker was plain text and only one pass removed it, and a handoff's pointer lines were not stripped at all. Fixed: host text goes through `host_rpc::defuse`, which turns every run of three hyphens into `- - -`, so no host string can contain a marker however it is arranged (`clean` applies it to every host field, and `resume_prompt` applies it again to what it reads back from disk); `handoff.resume` also re-checks that the handoff's target role is servable and enabled. A test builds the hostile handoff and counts the markers. Nothing else was found exploitable. No limits were added.

## 9. No limits, no quotas (amended 2026-10-31, S6)

**The operator decided that there is no limit or quota on local MCP interaction, and none on CLI execution.** Using Delphi as a harness from another system (its orchestration and coordination, knowledge base, Councils and agent behaviors) is an encouraged use, not a risk to meter. The only setting is the toggle:

| Key | Default | Meaning |
| :-- | :-- | :-- |
| `enabled` | `true` | the toggle (§3.4) |

The counters first proposed here (`max_help_per_session`, `max_concurrent_councils`, `cooldown_seconds`, `max_proposals_per_session`) are **removed**, and `[mcp]` rejects them as unknown keys. Metering will be considered later if it is needed; if it is, it is a new decision with its own spec.

What stays is not a quota: the existing `[budget]` settings still govern what a *task* may spend, for a host's request as for any other; the size bounds on a single note, summary or handoff (§8.2) are input limits, not rates; the `L0` tier, the read-only narrowing (§6.3) and the sandbox are authority rules and are unchanged.

A host session is a server process lifetime (a random 16-hex session ID the MCP process makes; the model never supplies it, nor the tool name or the folder, which the process takes from the handshake and its working directory). It labels what a session staged and groups its requests; it is not a counter.

## 10. Plugin, skill and host configuration

- `delphi mcp --print-config <claude-code|copilot|codex|agy>` prints the host's configuration snippet; `delphi doctor` points to it (it prints the command, not the snippet).
- `delphi plugin export --host claude-code` writes a plugin containing `.mcp.json` and a **skill** (`skills/delphi/SKILL.md`) that tells the host *when* to consult Delphi: before acting in a Delphi project, when work leaves the host's expertise, when a decision is contested.
- Equivalent instructions files for the other hosts are generated, not hand-written (listed in the catalog). "agy" is not documented in the sources used to write this spec; its support is decided at §12 Q-5.

## 11. Slices (one per pull request; none starts before approval)

| # | Slice | Depends on |
| :-- | :-- | :-- |
| S0 | this spec: approved 2026-10-31 (merges with this pull request) | |
| S1 | extract shared MCP framing and guards; `delphi mcp` skeleton, `enabled` toggle, golden `tools/list` | S0 |
| S2 | confirm or extract a daemon-free IPR 1-4 builder; agent packs, `list_roles`, `list_skills`/`get_skill`, prompts, `host_servable` | S1 |
| S3 | project resolution, spec and context resources, `specs_status`, `search_project`, `search_memory`, `route` (moved from S2: it ranks bundle agents, a project-context question) | S1 |
| S4 | host config printers, plugin and skill export, `delphi doctor` snippet; docs (§13); manual host checks recorded | S2, S3 |
| S5 | daemon endpoint for host requests, `propose_note`, `record_session_summary`, handoff in/out | S2 |
| S6 | `request_help` | S5 |
| S7 | `request_council`, `council_status`, `council_result` | S5 |
| S8 | read-only `state.db` open, so `search` uses vectors and the reranker (025's deferred `Kb::open_readonly`) | S1 |

**How (S8).** `Kb::open_readonly` opens `local/state.db` with `SQLITE_OPEN_READ_ONLY` and `query_only`: no schema work, no WAL change, and a missing or foreign file is an error, never a new index. The installed embedder is attached only if the index already holds vectors from that same model (it cannot rebuild them). `search_project` and `search_memory` use the index only to **order** the documents they already allowed: indexed hits lead, the keyword ranking follows, and a path the index returns that is not an allowed document is never served, so role isolation and the `external_untrusted` label are unchanged. With no index, no model or no hit, search is the keyword search it was.
| S9 | transcript ingest, Claude Code first, then Codex and Copilot | S5 |
| S10 | resume a host handoff in a Delphi session; console `/mcp` toggle and review surfaces | S5 |
| S11 | security review and red-team pass over every new write, spend and read path | all |
| S12 | search results say what they left out: `matched`, `returned`, `limit` and a fixed-text `hint`; `detail` concise or full; the bridge's cut notice says how much was cut | S3 |

**How (S12, amended 2026-11-07).** A reply from `search_project` or `search_memory` adds `matched` (documents that matched before the cut), `returned`, the `limit` applied (after the clamp to 10) and, only when it helps, a `hint`: one of Delphi's fixed sentences with at most one number ("3 more matched: raise `limit` (at most 10) or add specific words to the query"; "nothing matched: try fewer or different words"; "the query has no searchable words: use words of two or more letters or digits"). The hint never repeats the query or any document text, so a hostile query or file cannot write into it. `detail` is a plain string of two values, `concise` or `full`, default `full`: `concise` leaves out each result's line preview and keeps its layer, path, line, `source_type` and the note that it is data, so a caller scanning many results spends less and reads the one it wants with `resources/read`. It is a scalar enum, not an array, so agy and Gemini hosts, which refuse an array schema without `items`, accept it. A value other than the two is refused with a fixed sentence that does not repeat it. Callers that send neither see only added fields. The bridge's cut notice (a result over 400,000 characters) says the limit and the size of the result, and how to ask for less. This changes what a reply says about itself and nothing else: no tool gains authority, no new path reads or writes anything, and nothing a model reads from outside raises its own trust. Not in S12: `kb_retrieve`, `query_memory` and `search_kb` keep their shapes (a later slice, once S12's effect on calls per task is read from the log, 033). The Council's review named `kbserve.rs` as a place with bare errors; a check of the code on 2026-11-07 found that file is the console's knowledge-window API, not a surface a model reads, and that the errors a model reads already name the argument and the limit.

**Estimate (one engineer):** about 41-50 working days; S0-S4 (read-only value) about three weeks.

## 12. Decisions and open questions

**Decided by the operator (2026-10-31 design discussion), ratified by this approval:**

- **D-1.** Roles are requested on demand by name; some roles may refuse (`host_servable`).
- **D-2.** Help and Councils are routed through the orchestrator; a Council ruling is legible to the host.
- **D-3.** Same machine and same user only; no first-call card; remote access is a later setting.
- **D-4.** No dollar budget; an on/off toggle (default on). **Amended 2026-10-31: the count limits were dropped; the toggle is the only setting (§9).**
- **D-5.** Proposals use the existing propose mechanism.

**Recommended by the architect and approved with the spec (the operator may change them on request):**

- **D-6.** `messenger` defaults to not servable. *Amended 2026-10-31 by the operator: `builder` is servable too (S2).*
- **D-7.** The operator profile is omitted from packs for hosts by default (an operator setting may include it).
- **D-8.** Dispatch for host requests is read-only in this version.
- **D-9.** Proposals carry `host:<tool>/<model>` and reviewers see it.

**Open (each blocks only the slice named; the operator answers before that slice starts):**

- **Q-1** (blocks S9). Is transcript ingest opt-in per project (recommended) or per workspace?
- **Q-2** (answered by assumption, S5; the operator may overrule). Host notes carry the provenance label `host:<tool>/<model>` and tier `L0` only; there is no new "host-observed" label. The model is self-reported and is shown at review as such. An `L0` note is below the promotion floor (058-A2), so it can be reviewed and ratified into a role's staged lessons by the operator but is never promoted to home memory on its own.
- **Q-3** (blocks S1). Is stdio the only transport in this version (recommended)?
- **Q-4** (blocks S7). Which hosts support long-running tool calls or progress notifications? Unverified for Copilot CLI, Codex and agy.
- **Q-5** (answered 2026-10-31). "agy" is Antigravity, Google's Gemini CLI; in scope for S4. Its snippet follows the Gemini CLI `settings.json` and stays unverified until checked against a live host.

## 13. Documentation and generated files

Documentation lands with S4 (not before the behavior exists), and every slice that adds a command or key updates its references in the same pull request:

- a guide, `docs/guides/using-delphi-from-other-tools.md`: set-up per host, the role pack, project awareness, asking for help and Councils, the toggle, and the same-machine rule;
- `docs/guides/builds-and-councils.md` gains a "Councils raised by a host" paragraph (S7);
- the `CMDS` table in `crates/delphi/src/main.rs` (`mcp`, `plugin`, `learn ingest`), then regenerate `docs/reference/cli.md`, `delphi.1` and `catalog.md`;
- `[mcp]` keys: `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `crates/delphi-engine/src/boot.rs`, `schemas/config.schema.json`, `docs/reference/config.md`;
- the `host_servable` field: `schemas/agent-manifest.schema.json` and its lint;
- `llms.txt`, `docs/README.md` and the spec tracker.

## 14. Authority invariants (what the tests prove)

1. `delphi mcp` opens no network socket and writes no file; a test runs it with the network denied and the home read-only.
2. A tool call that needs the daemon never starts one.
3. A host cannot name a scope, a role other than its request's, a tool, or a tier; content in a request never changes any of them.
4. A request from another UID is refused by the existing socket check.
5. Dispatched agents for host requests have no write, execute or network capability.
6. A proposal never becomes always-loaded without ratification; a proposal without evidence is refused.
7. With `enabled = false`, every tool answers `disabled_by_operator` and nothing reaches the daemon.
8. A `messenger` pack (and any role with `host_servable: false`, or a `host_servable` that is not a boolean) is refused until the operator enables it.
9. Packs and project resources contain no theme names, no other role's lessons, no other project's memory and no operator-private data beyond what D-7 allows.
10. A pack for the same inputs has the same content hash.

## 15. Acceptance criteria

- **AC-1 (packs):** `get_agent(<role>)` returns the assembled pack for every servable role; a golden pack per role; a changed lesson changes the hash.
- **AC-2 (project):** in a registered project the host lists and reads approved specs and gets `specs_status`; in an unregistered folder it gets home scope only and nothing is registered.
- **AC-3 (help):** a request returns `answered_by`, the answer and a handoff id; any number of requests are answered (§9).
- **AC-4 (Council):** a raised Council returns an id; `council_result` returns the structured ruling including dissent; a second concurrent Council is refused.
- **AC-5 (learning):** a proposal appears in `delphi learn list` with its `host:` label, is ratified at the console and then appears in the role's next pack; a pure Delphi session resumes a host handoff.
- **AC-6 (toggle):** `enabled` is honored at every call and operator-editable; the toggle works from config and `/mcp`; no other `[mcp]` key exists and no call is refused for how often it is made.
- **AC-7 (hosts):** a session of each supported host lists the tools and fetches a pack (manual, recorded with the host's version).
- **AC-8:** every invariant of §14 has a test.

## 16. Verification

Unit tests for the framing and guards (moved from `bundle_serve.rs`, which keeps its own); a scripted stdio client over every method and every refusal, plus a `tools/list` golden; pack goldens; the daemon tests for scope forcing, evidence, limits and read-only dispatch with a mock model; transcript-reader fixtures per host version; no test reaches a network. The host checks are manual and recorded. Close with `delphi lint --repo .`, the workspace tests and clippy per `AGENTS.md`.

## 17. Known limits

A different model acting as a role may decide differently from the model Delphi assigns it (`tuned_for` says so; role evals from 048 can later measure it). A host is not bound by a role's scope, so a pack can be ignored. Councils are slow and the async result depends on the host polling. Transcript formats are not stable. Lessons learned under one model may not transfer, which is why proposals carry their origin.

> **Amended by [`specs/064`](064-knowledge-retrieval-for-agents-and-mcp.md) (2026-11-01):** agent and MCP knowledge retrieval, scope per request, and the search-page order (see 064 §3 to §8).
