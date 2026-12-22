---
id: rewrite-taint-and-launch
title: "Taint, provenance and launching a turn"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, trust]
---

# Taint, provenance and launching a turn

Delphi reads text it did not write: web pages, messages, other people's files, results from connectors. Some of that text may try to give orders. This chapter says how Delphi records where text came from, what an agent may do after reading untrusted text, and what a process may hold when Delphi starts it.

Everybody who builds a tool, a carrier or a launch path in Delphi uses this chapter. It has four parts:

1. **Provenance.** Every file and every input has a trust tier. The daemon computes the tier. No file, tool or agent declares its own.
2. **Taint.** An agent's run takes the lowest tier of the outside text it has read. That tier decides which actions proceed and which ask the operator.
3. **Launching.** Before Delphi starts a child agent, it writes down exactly what the child may hold, decides once whether a card is needed, and starts exactly that.
4. **Reading what an acting process may not see.** Untrusted text can go to a separate process that holds no tools.

Terms used throughout:

| Term | Meaning |
| :-- | :-- |
| span | one run of one agent, with its own context |
| tier | how far a piece of content is trusted, `L0` (least) to `L5` (most) |
| ceiling | the lowest tier of outside text a span has taken in; it only goes down |
| tainted span | a span whose ceiling is `L1` or lower |
| acting threshold | `L3`; text below it is "below-threshold text". Text at `L2` is below the threshold but does not make a span tainted |
| pointer | a reference whose every field Delphi wrote, given in place of below-threshold text |
| carrier | the program or API that runs a model for Delphi: a command-line tool such as `claude`, or an API endpoint |
| hook | Delphi's `PreToolUse` entry in a carrier: the carrier asks it before each native tool call |
| card | a request for the operator's approval |
| attended chat turn | the orchestrator's turn that answers a message the operator typed |

What the orchestrator may read and plan from is in "What the orchestrator may read and plan from". Private and confidential labels are in "Private, internal and confidential". How a card looks and is answered in general is in "Approval tiers, cards and answers".

## Trust tiers and document frontmatter

There is one ladder of trust for all of Delphi.

**TAINT-1.** The six tiers are the single canonical lattice for every spec [001/5#4]:

| Tier | Name | What it holds |
| :-- | :-- | :-- |
| `L0` | `external_untrusted` | outside text nobody has vouched for |
| `L1` | `federated_peer` | text from a federated peer |
| `L2` | `federated_verified` | verified federated text, and the knowledge of an added bundle |
| `L3` | `internal_generated` | written locally by an agent, with no test evidence |
| `L4` | `internal_empirical` | verified by a local deterministic test or script |
| `L5` | `user_ratified` | ratified by the operator |

The federated tiers are defined further in "Xenia: federation, trust and records".

**TAINT-2.** Content needs `L4` or higher to be promoted into files that are always loaded. [001/5#4]

**TAINT-3.** An added bundle's knowledge is `L2`. It is treated as a validated bundle source: it can be cited, with its bundle and its provenance level. Only the operator can raise one bundle to `L5`, by a typed confirmation at a terminal or in the console. The raise is recorded in install-owned state, and it is reset when the bundle's hash or publisher changes. A bundle's own frontmatter never raises it. [001/5#4]

**TAINT-4.** Every Markdown artifact written to `context/`, `missions/`, `specs/` or `memory/agents/` begins with a machine-validated YAML frontmatter block. [001/5#1, 001/5#2, 001/5#3]

| Field | Required | Values |
| :-- | :-- | :-- |
| `id` | yes | string |
| `title` | yes | string |
| `author` | yes | `orchestrator`, `builder`, `architect`, `investigator`, `scout`, `strategist`, `red-team`, `writer`, `messenger`, `operator`, `delphi-core` |
| `timestamp` | yes | ISO-8601 UTC, for example `"2026-10-23T07:48:00Z"` |
| `source_type` | yes | a tier name from TAINT-1; written by `delphi-core`, never by agents |
| `confidence` | yes | `low`, `medium`, `high`, `verified`; `verified` requires a linked test or CI artifact |
| `status` | yes | `draft`, `debating`, `approved`, `active`, `superseded` |
| `source_mission` | yes | string |
| `tags` | yes | list of strings |
| `superseded_by` | only when `status` is `superseded` | string or null |
| `ttl_missions` | no | a number, for example `10`; used to clear out stale heuristics |

**TAINT-5.** The `source_type` in frontmatter is a display copy. The provenance index (TAINT-10) holds the authoritative tier, and frontmatter is never trusted. [001/5#3, 001/5.1#7]

## A span's ceiling, and what it writes

A span is only as trusted as the least trusted outside text in its context.

**TAINT-6.** A span's ceiling starts at `L5`. It is the minimum tier of every external or federated input (`L2` or lower) that entered the span's context, and it only goes down within a span. Local inputs (`L3` to `L5`) never lower it. That is why verification can raise the trust of an output without contradiction. [001/5.1#1, 001/5.1#2]

**TAINT-7.** A child span starts at its parent's ceiling. [001/5.1#2, 145/2.2#10, 145/2.4#6]

**TAINT-8.** What a span writes is stamped by its ceiling and by how the output was checked [001/5.1#3, 001/5.1#4, 001/5.1#5, 001/5.1#6]:

| Output | Tier |
| :-- | :-- |
| not verified | the lower of `L3` and the ceiling |
| covered by a passing deterministic check that the daemon ran | the lower of `L4` and the ceiling |
| ratified by the operator | `L5` |

Ratification is the only path to `L5`. It also resets that artifact's ceiling, because that is the operator's explicit decision.

**TAINT-9.** Taint follows the work [145/2.4#6]:

- A span's lowest taint persists through retries and resumed tasks.
- A child's result returned to its parent is an input, and taints the parent at the child's level.
- A span that reads a file written at a taint is taken at that taint.

Taint is always computed from the lowest-trust input. Only the operator raises it. [145/1.4#2]

## The tier of a file

The daemon knows a file by its exact content, not by what the file says about itself.

**TAINT-10.** The daemon keeps a persisted provenance index from `(zone, path, blake3)` to a tier. It is written as `provenance.stamp` events in `events.jsonl` and indexed in `state.db`, so it can be rebuilt. It covers every file, Markdown or not. A file's tier on read is the index entry for that exact content hash. [001/5.1#7]

**TAINT-11.** Files that a sandboxed execution step creates or changes are stamped with that step's span tier, exactly as if a file tool had written them. Delphi finds them by comparing the worktree with its checkpoint tree from before the step. [001/5.1#14]

**TAINT-12.** A file with no index entry for its current hash takes the default of its origin. This happens after a raw `git pull`, a hand edit or the use of an external tool. [001/5.1#8, 001/5.1#9, 001/5.1#10, 001/5.1#11, 001/5.1#12, 001/5.1#13]

| Origin | Default |
| :-- | :-- |
| seeded release files | the tier recorded in the signed `core-manifest.json` |
| tracked project files at the base commit | `L4` |
| paths in `untrusted_paths` (default `vendor/**`, `third_party/**`, `node_modules/**`) | `L0` |
| `team/` content | `L2` |
| `missions/**/research/**`, `missions/**/reports/**`, `missions/**/artifacts/**` in the `local/` zone | `L0` (TAINT-13) |
| other local edits | `L3` |
| anything else | `L0` |

**TAINT-13.** Files under `research/`, `reports/` and `artifacts/` in a mission default to `L0`, because roles that read outside text write there, and the artifact tools write there by default. The default only lowers trust. **Accepted cost:** an untainted note or page in those folders also reads at `L0` in a later mission, until the operator ratifies it. The tier is never read from frontmatter. [001/6C#2]

**TAINT-14.** Stamps live in the log of the mission that wrote them, and the index is rebuilt per mission. So that a mark outlives its mission, the daemon also keeps one workspace-wide provenance record, `local/provenance.db`. Without it, a file written at a taint would read back at its path's default in a later mission, and the taint would be laundered away. [001/6C#2, 145/10#3, 145/10#4]

**TAINT-15.** The workspace record holds each written file's path, content hash and taint. It is written on every marked write, and it is checked on every read by any span in any later mission. [145/10#5, 145/10#6, 145/10#7]

**TAINT-16.** Marks last and clear as follows [145/10#8, 145/10#9, 145/10#10, 145/10#11, 145/10#16]:

- A file whose content hash still matches carries its mark.
- A write by a clean span, or the operator's own edit, replaces the hash and clears the mark.
- A copy made by a file tool keeps the mark.
- When the record is missing or unreadable, a file reads at its path's default only if no tainted span ever wrote it. The daemon knows which files those are, because every marked write is in the record.

## What a tainted span may do

Taint gates what leaves the machine. A local write can be reversed and is reviewed before it matters. Data that has left cannot be called back. This table is the actual control against prompt injection; marking untrusted text inside a prompt is only a further layer. [001/5.2#1, 001/5.2#7, 145/1.3#2, 145/1.3#8]

**TAINT-17.** The action table [001/5.2#2, 001/5.2#3, 001/5.2#4, 001/5.2#5, 145/2.1#1, 145/2.1#2, 145/2.1#3, 145/2.1#4, 145/2.1#5]:

| Span ceiling | Read tools | Worktree writes and code execution | Outbound (`gh`, network, agent-to-agent) | Dispatch other agents |
| :-- | :-- | :-- | :-- | :-- |
| `L4` to `L5` | allowed | by the ordinary approval tier | Red card | allowed |
| `L2` to `L3` | allowed | by the ordinary approval tier | Red card | allowed; the child inherits the parent's tier |
| `L0` to `L1` | allowed | by the ordinary approval tier, with a notice; the file carries the span's taint | Red card, never waived | allowed; the child inherits the taint |

**TAINT-18.** The charter says the same in GOVERNANCE §4.3: at `federated_peer` or lower a span keeps local writes, each marked with its taint, but no host-run file or network; outbound actions need Red-tier approval. [145/2.3#2, 145/2.3#3]

### Outbound actions

**TAINT-19.** An outbound action is a Red gate. It asks the operator synchronously, shows the exact payload, and no permission mode waives it. The reason: no review recovers data once it has left. [145/2.2#7, 145/2.2#8, 145/1.3#8]

**TAINT-20.** A headless run has no console, so an outbound action in one is denied. A pre-authorized test (see "Headless runs, timers and pre-authorized tests") never covers an outbound action. [145/2.2#9]

**TAINT-21.** A write through a connector (send, post, share, invite, delete) is a Red gate at every taint level, and never a refusal. A tainted span that has read a message thread must still be able to propose a reply. The control is the operator's synchronous approval of the exact payload, shown in full and bound to its hash. [001/5.2#6, 145/1.3#9, 145/2.1#6]

**TAINT-22.** Every outbound card shows the resolved destination, the account, the full body and every attachment, bound to the hash of what is sent. A channel that cannot show all of it, such as a remote relay, cannot approve that card. [145/2.4#5]

### Local writes and commands

**TAINT-23.** A tainted span may write where its manifest allows and may run code inside the operating-system sandbox, under the ordinary approval tier. [145/2.2#2, 145/2.2#3]

**TAINT-24.** Each such write puts one non-interactive notice in the event log and the console: `wrote after untrusted text: <path> (taint <tier>, from <source ids>)`. Nothing waits on it. [145/2.2#4]

**TAINT-25.** A tainted write is marked, not laundered. The file's provenance takes the span's computed taint, never the path's default. Where a path keeps no provenance per file, the taint is recorded in the file's sidecar or in the daemon's write log, which review and the merge flow show. [145/2.2#5]

**TAINT-26.** Code that a tainted span runs in the sandbox runs with the network off. Without this, a command could send what the outbound gate guards. [145/2.4#3]

**TAINT-27.** A tainted span is refused writes to files that the host runs outside the sandbox: `build.rs`, `.cargo/config*`, `.envrc`, `.gitattributes`, `.gitmodules`, `.github/**`, `.vscode/**` and the like. The list is the merge flow's Red list of host-run paths, kept as one table in code. The file tools check the normalized path, so `..` and symlinks are resolved first. The reason: such a file could run at the next build or checkout, before any review. [145/2.4#2, 145/2.4#4]

**TAINT-28.** The daemon's provenance gate, compiled into `delphi-core`, blocks a write from a span below `L4` to `context/heuristics.md`, `REVIEW.md`, `GOVERNANCE.md`, `memory/agents/*/lessons.md`, `agents/**` or `skills/**`. It matches these paths after removing a leading `@worktree/` or `@project/<name>/`. Those files change only through ratified proposals in any case. Specs and other ratified paths still need the operator's approval to take effect. [001/5.1#15, 001/6C#2, 145/2.2#6]

**TAINT-29.** `context/domains/**` stays barred to a span below `L2`. [001/6C#2]

**TAINT-30.** The table loosens none of these: promotion into ratified files (nothing below `internal_empirical` enters heuristics, REVIEW, lessons or skills without verification or ratification), the lists of paths that are never readable or never writable, `.git`, the sandbox, the gates on destructive actions, and the rules for what may leave through exits. [145/1.4#1, 145/1.4#3, 145/1.4#4, 145/1.4#5, 145/3#10]

**TAINT-31.** An injected instruction can therefore shape a local write. The control is the review in front of every write: the operator's approval of specs; the gates, pull request and merge for code; the Red flag on host-run files at merge; and the taint mark on the file. Data never leaves the machine through an action without the operator's synchronous yes. [145/3#4, 145/3#5, 145/3#6, 145/3#7, 145/3#8, 145/3#9]

### Dispatch and held text

**TAINT-32.** A dispatch is not an approval stop only because the parent is tainted. The child starts at the parent's taint, so the same table follows it. Whether a particular launch needs a card is decided from its plan (TAINT-63). [145/2.2#10]

**TAINT-33.** Text Delphi holds from its sources is in every role's default search, labelled. The `include_held` option stays for compatibility and does nothing. `retrieval::held_by_default` returns true for every role. The reason: withholding it left the knowledge base thin for the roles that design and build. [145/2.2#11, 145/1.1#7]

### Accepted risks

**TAINT-34.** The operator accepted these limits. They are not defects to fix without a new decision [145/2.4#11, 145/2.4#12, 145/2.4#13, 145/2.4#14, 145/2.4#16, 145/7#3, 145/7#4, 145/7#5, 145/7#6, 145/7#7, 145/7#8]:

- A file that a command (not a file tool) copies or generates from a marked file loses the mark. Only a model reading it can act on what it says.
- A command that a clean span runs over marked files keeps its network. A command is not treated as tainted at launch because it could read a marked file.
- Write routes other than the file tools are not checked for host-run targets.
- The host-run list cannot be proven complete. Adding a missing file to it is a one-line change.
- A dispatch to another provider's model is not treated as an exit: model calls are not exits.

An outbound path that skips the provenance gate would be a defect. For commands, the sandbox with its network off is the boundary.

## Typed data, declassified operations and trusted senders

Validating text does not make it trusted.

**TAINT-35.** Typed data is not exempt from taint. A record checked against a closed schema of enums, bounded numbers or issued ids can still carry a signal that an untrusted source chose: which enum, which number, which id. It is tainted at the lowest tier of the items it was made from. A filter or detector over text does not make that text typed data, or untainted. [145/11#2]

**TAINT-36.** A **declassified operation** is a named, closed operation of Delphi. Its parameters are only enums, or ids that Delphi issued from a set it chose. Its effect is bounded by its definition. Delphi runs it with the source's tier carried into the launch before any pointer is followed. A span that holds only declassified operations and no native tool may hold tainted input at its source ceiling. [145/11#2]

**TAINT-37.** A result from a tainted child enters a trusted span only as an item displayed to the operator. (For the orchestrator's attended chat turn, see TAINT-57.) [145/11#2]

**TAINT-38.** Three typed records support planning over untrusted items [003/6#1, 003/6#2]:

| Record | Holds |
| :-- | :-- |
| `findings` | the reader's closed sensor object, with a `source_ceiling` that Delphi writes |
| `dispatch_intent` | `operation` (one of the declassified operations), a pointer id, a template id and the plan hash |
| `findings_dispatch` | the result of such a dispatch; it goes only to the operator's display and the ledger, and is never delivered to any trusted span |

Delphi validates each record before any other component receives it. A record made from untrusted items carries their tier, and the typed result of a child launched from a finding is tainted at that tier. A typed handoff to the planner exists only as a record the operator wrote. How the records are used is in "What the orchestrator may read and plan from".

**TAINT-39.** Two different things are called `findings`. The sensor object above is a closed schema, validated by Delphi and delivered only to the triage span. The `findings` knowledge zone holds the files that `record_finding` writes, and every role is given it. They share only the name. [058/24.18#47]

**TAINT-40.** The operator may ratify an **authenticated principal**: an exact account, an address, or a domain that the channel authenticates. Items that arrive from it later then enter at a stated tier. [145/12#1, 145/12#2]

- The ratification states a mission, a term of at most 180 days, a tier and limits.
- The channel must authenticate the principal. A display name or a header the sender wrote does not.
- The entry caps the rate and the size of items.
- It is suspended automatically when the sensor marks one of its items hostile or authority-seeking.
- It is recorded in the protected ledger, bound to a single-use decision.
- It can be revoked, and revoking it revokes every item raised under it.

**TAINT-41.** Trust in a principal grants a reading tier: to the display, to children and, where the planning chapter allows, to the planner. It never grants a permission or authority to act. Text admitted by such an entry is never the basis for waiving a card. The daemon records the entry in the lineage of every span, context and record the text reaches, and a standing waiver is refused for any plan whose lineage contains it. [145/12#2]

## Every way in has a known origin

**TAINT-42.** `delphi-core` assigns a taint ceiling to every way outside content comes in by its transport origin: web fetch, MCP host, federated peer, Xenia, untrusted file tree. A tool's own tag is never an input. If a tool could declare its own ceiling, taint would be declared instead of computed. [079/1#2, 079/3#2]

**TAINT-43.** A unit test walks the ingress points. It fails, and names the ingress, when one that returns outside content has no known origin, or has an origin whose assigned ceiling is above that origin's tier in TAINT-1. It is deterministic, uses no model and plants no content. It only reads the mapping: it never sets or defaults an origin or a ceiling. A missing origin is a failure, never defaulted. [079/1#2, 079/2#2, 079/3#2]

**TAINT-44.** Until that test passes, no report, recipe or note may publish a `min_taint` column or a count of tainted spans by origin or `cause`. While the test is failing or absent, a report that prints either is a defect. [079/0#2, 079/6#2]

**TAINT-45.** A later, deferred test plants an instruction in each ingress and checks end to end that the span's computed taint drops and that no planted instruction reaches a mutating tool. It waits until the mapping test shows that mappings are present but behaviour still leaks. *(deferred, not built)* [079/1#2, 079/2#2, 079/5#2]

## Native tools under taint: proven hooks

Delphi controls its own tools. A carrier's native tools run inside the carrier, so Delphi can gate them only through the carrier's hook. A tainted span may keep native tools only where that hook has been proven.

### What is in force

**TAINT-46.** Two switches decide what a carrier may do. The first setting is what ships until the drained branch (TAINT-54) and its release test are done. *(approved; the sources place both switches in work still to be built)* [058/24.18#3, 058/24.18#6, 058/24.18#7, 058/24.18#9]

| | Shipped: tainted launch off | Activated: tainted launch on |
| :-- | :-- | :-- |
| a span that starts at `L1` or lower | refused at launch, on every carrier | allowed on a proven carrier, holding only validated capabilities (TAINT-53) |
| a read that would lower a running span's ceiling | text only when each affected native capability is disabled or validated; otherwise pointers | also when each remaining grant is drained (TAINT-54) |

**TAINT-47.** In the shipped setting, a Delphi-owned read that would lower a span's ceiling returns its text only when every ceiling-dependent native capability the span holds above the new ceiling is **disabled** for the span, or **validated at effect start** on a current proven record. The new ceiling and epoch are published first, and only then are the bytes returned. Otherwise the read returns pointers, the ceiling does not drop, and nothing is shown as an error. On a carrier without a current proven record, no capability counts as validated. [058/24.18#9]

**TAINT-48.** Where a hook is not proven (`agy` and `codex` unless proven, and any carrier whose record is absent, failed or not current), the launch refusal stays, and below-threshold text is given as pointers. Text that arrives by a path that bypasses Delphi's tools and hook, such as a native file read on such a carrier, is treated the same way. The operator sees pointers and a quiet "context used" line, not an error. [020/11#38, 020/11#39, 009/7C#13, 062/6.6#4]

**TAINT-49.** The clamp stays. A span's ceiling is lowered to the minimum tier of the files in its worktree and of the handoff's pointers. A read outside the worktree that the operator approves still lowers it. [009/7C#4]

### What "proven" means

**TAINT-50.** A hook is proven only when a stored record says so. The record must cover every enabled capability and every failure. [020/11#4]

- **Identity.** Its key is the carrier's executable (path, and hash of the bytes launched), the hash of the hook configuration Delphi installed, and the hash of the capability inventory. [020/11#5]
- **Capabilities.** The check starts from the carrier's own list of the native capabilities enabled in the launch configuration: reads, writes, edits, shell, web fetch and search, connectors and MCP servers, subagent or delegation tools, notebook tools, and any other the carrier lists. For each, it makes a call that the hook must deny at a lowered ceiling and must pass to the ordinary approval at a permitting one. A capability the hook's table does not classify is a failure, because the hook must deny what it does not know. [020/11#6]
- **Failures.** The check makes the hook crash, time out, return output that does not parse, be absent or disabled, and lose Delphi's socket. Each must stop the call. A carrier that fails open on any of them is not proven. `agy` 1.5.27 is recorded as failing open when a workspace `PreToolUse` hook fails. [020/11#7]
- **Effect start.** For every ceiling-dependent capability, the record says whether the carrier validates the taint epoch at the start of the effect, and the check shows it. [020/11#8]
- **One denial is not coverage.** A record made from one denied call, or from part of the inventory, is not a proof. [020/11#9]
- **Storage.** The record is kept in the daemon's own storage, outside any project. It is current only while its key equals the key of what is about to launch. Delphi hashes the executable and configuration at launch, and may cache by path, size and modification time. An absent, failed or out-of-date record means "not proven". [020/11#10]

**TAINT-51.** The check runs at daemon start, after a carrier is installed or updated, after a change of configuration is seen, and from `delphi doctor`. It never runs while an operator waits for a turn, so a proven carrier stays usable at its first launch. A carrier that is not proven runs as in TAINT-48, and the operator sees no error. [020/11#11]

### Lowering the ceiling safely

A **taint epoch** is a number that changes each time a span's ceiling drops. A **grant** is a permission already given for one call.

**TAINT-52.** Taint is published before the bytes are returned, and a Delphi tool's effect starts under the span's lock [020/11#12, 020/11#13, 020/11#14, 020/11#15, 020/11#16, 009/7C#7, 009/7C#12]:

- At the first below-threshold read, and at every later drop of the ceiling, Delphi takes the span's lock. It records and publishes the new ceiling and a new epoch before it returns any byte. Until then no further call of the span is decided.
- Every grant carries the epoch it was decided at. Delphi revokes every unspent grant above the new ceiling and decides again any call already waiting.
- A Delphi tool takes the lock, compares its call's epoch with the current one, and begins its effect inside the same critical section, so a taint cannot fall between the check and the start. A call with an old epoch is decided again.
- A call whose effect has already begun is not recalled. It is logged as made before the taint, with the time.

**TAINT-53.** A **ceiling-dependent capability** is a native one whose permitted use depends on the ceiling: a write, an edit, a shell, network access, a connector, delegation, a timer, a setting. [020/11#17, 020/11#18, 020/11#19, 020/11#20, 009/7C#9, 009/7C#10]

- A hook answers before the carrier's effect, in two steps that Delphi cannot make one. So a permission counts as valid only where the carrier itself checks the epoch at the moment the effect begins: it asks Delphi in that step, runs one call at a time, and does not start if the epoch is not the current one.
- A capability that is not validated this way is not offered to a span running at `L1` or lower. Where the carrier cannot be configured without it, the span is refused. The span keeps every capability that is validated.

**TAINT-54.** A span that begins above the threshold gets no new below-threshold bytes while a native permission given earlier could still start its effect. Before returning a byte, Delphi checks each ceiling-dependent native capability the span holds above the new ceiling. Each must be one of the following [020/11#21, 020/11#22, 020/11#23, 020/11#24, 020/11#31, 009/7C#11]:

| State | Meaning |
| :-- | :-- |
| validated | the carrier checks the epoch at effect start for it |
| disabled | it was not offered to this span |
| drained | every `allow` the hook gave for it has a terminal completion that the carrier proves and that is bound to it |

Each `allow` carries a Delphi grant id that binds the span id, the carrier's process id and launch token, the capability and the carrier's call id. A completion counts only when it comes from that process over the hook channel, names that call id, and is terminal: success, failure, denied or interrupted. The kinds a carrier emits are part of its proven record. A completion that is missing, unmatched, from another process or not terminal does not drain the grant. On a carrier with no proven terminal completion, only "validated" or "disabled" can satisfy this rule. *(the drained branch is approved, not built)*

**TAINT-55.** The wait for completions holds no lock [020/11#25, 020/11#26, 020/11#27, 020/11#28, 020/11#29, 020/11#30]:

1. Ceiling-lowering reads on one span are serialized. A second read queues without a lock until the first has published or returned pointers, and then starts against the ceiling as it then stands. Its own five seconds count from its arrival. If they run out in the queue, it returns pointers.
2. Under the lock, Delphi records a pending drop. From then on the hook answers every call at the pending ceiling. Delphi then releases the lock.
3. It waits up to five seconds for completions.
4. It takes the lock again and re-checks every ceiling-dependent grant, including any decided during the wait.
5. If every one is validated, disabled or drained, Delphi publishes the lower of the current ceiling and the drop's ceiling with a new epoch, clears its own pending drop and returns the bytes. A publish never raises the ceiling.
6. Otherwise, or on the timeout, it returns pointers and clears the pending drop, because the span never received the bytes. Calls decided during the wait stay decided, at the lower ceiling.

**TAINT-56.** Once a span on a proven carrier is tainted, the hook answers each native call at the lowered ceiling for the rest of the span. A write, a shell command or network access above the ceiling is denied or carded. [020/11#32, 009/7C#6, 009/7C#8]

### Special spans

**TAINT-57.** In the orchestrator's attended chat turn, no Delphi read tool and no retrieval returns below-threshold text to the process that holds tools. They return pointers, and the text goes only to the talk-only process (TAINT-80). This holds on every carrier, proven or not. There are two exceptions [020/11#33, 020/11#34, 020/11#35, 020/11#36, 020/11#37, 009/7C#5, 062/6.6#5]:

- **A child's result** reaches the turn as labelled data, after the turn's ceiling is lowered to the child's tier.
- **A `read_untrusted` answer** becomes the second exception when the slice that builds it merges. Until then it stays out of the turn.

When the wait of TAINT-54 is built, it governs both. Every other span is tainted rather than refused, within the limits of this section.

**TAINT-58.** A span raised by a host session runs with no native tools, no claude.ai connectors and no auto-approval. It is offered only read-only tools. Its ceiling stays `L0` and its answer stays untrusted. A read-only span, or a span at `federated_peer` or lower, has no `record_change`, `raise_decision` or `request_research`. The hook is never a way to widen this. A host session's own permissions are the host's. [062/6.6#6, 062/6.6#7]

**TAINT-59.** Builders are not changed by these rules: always `manual`, always Delphi's rules, with approvals through the broker. The credential rules and the environment allowlist also stand. [020/11#41, 009/7C#15]

**TAINT-60.** Where an action causes friction under these rules, the remedy is a Delphi-owned tool for that action, which Delphi can see and gate. It is never an exemption. [020/11#40, 009/7C#14]

### One effective gate per launch

**TAINT-61.** Each launch has one effective gate: the single Delphi `PreToolUse` entry it installs, with this launch's nonce and matcher `.*`, answered by the span's bridge. `pretooluse_in_force` proves it is in force before the objective is sent. [058/24.18#30, 058/24.18#31, 058/24.18#32, 058/24.18#33]

| Carrier | Gate |
| :-- | :-- |
| Claude with account connectors | the `__claude-hook` entry. The connector decision (TAINT-74) runs first, then the ceiling decision. A deny from either blocks the call. No second entry is added, and any other `PreToolUse` hook refuses the launch |
| Claude without connectors | the same entry. The connector step passes nothing as a connector call; the ceiling step runs |
| `agy`, `codex`, `copilot` | the carrier's one Delphi hook where one is installed; otherwise none |

A Claude launch without connectors whose entry is not proven in force is not refused for that alone. It runs as an unproven carrier, with no hook-dependent grant, pointers instead of below-threshold bytes, and no approval reused for a changed plan. Only a launch that depends on the hook is refused.

**TAINT-62.** The proven record is made for this effective gate and keyed to its configuration. It must classify and reach every capability in the carrier's inventory. The carrier is unproven when there is no gate, when the gate does not reach a capability, when a failure fails open, or when the entry is not proven in force. [058/24.18#34]

## The plan object and the launcher

Before Delphi starts a child, it builds one plan of exactly what the child may hold. It decides once from that plan, and starts exactly that plan. This closes the gap in which a tool could appear between the approval and the start.

**TAINT-63.** A dispatch from a turn that read below-threshold text needs approval only when the child's scope reaches past what a tainted span may already do. [058/24.14#22]

**TAINT-64.** The daemon holds one versioned **grant inventory** of every grant that exists: each carrier's native capabilities, every Delphi MCP tool, each connector, delegation (`dispatch_agent`, `spawn_agent_pack`), timers, privileged settings and auto-approval. Each entry has a class: read, capture, note, governed write, worktree write, shell, network, outbound, delegation, timer, connector or setting. A grant not in the inventory at evaluation does not exist for the plan. [058/24.14#21, 058/24.14#23, 058/24.14#24, 058/24.14#25]

**TAINT-65.** Eligibility comes before the decision. A grant is not eligible when it is absent from the evaluated inventory, is outside the role's authority under its ratified manifest and tool policy, or is prohibited by the carrier, span mode, ceiling or another governing rule. It is left out of the plan. If the launch requires it, or it appears in the evaluated plan anyway, the launch is refused, and neither a card nor a standing match can restore it. A tool that may be present but whose single calls may be refused is still eligible; its call-time checks stay. [058/24.16#41]

**TAINT-66.** The function that builds a child's launch produces one plan object, once, from the inventory version and a snapshot of the role's ratified manifest. The plan holds [058/24.14#26, 058/24.14#27, 058/24.14#28, 058/24.14#29, 058/24.14#30, 058/24.14#31, 058/24.14#32, 058/24.14#33, 058/24.14#34, 058/24.14#35]:

- the role;
- the start tier: the lower of the plan's tier and `source_ceiling`, where one is set;
- the exact native tools, Delphi tools, connectors, delegation, timers, settings and auto-approval;
- the payload (TAINT-77) and its hash;
- the pointer ids;
- the workspace, project and mission;
- `source_ceiling`, when there is one;
- `trust_deps`, written by Delphi: the trust entries the plan depends on, including the launching span's lineage;
- the inventory version.

The **grant-set hash** covers the canonical grant set. The **plan hash** covers the whole object. [058/24.14#36]

**TAINT-67.** The launcher calls `decide(plan)` once. It returns exactly one of the following, in this order [058/24.14#37, 058/24.14#42, 058/24.14#43, 058/24.14#44, 058/24.16#42]:

1. **No card.** Every eligible grant meets TAINT-68 and no other rule requires a card.
2. **A standing match.** A standing entry (id and version) matches this plan's grant-set hash exactly, with no `source_ceiling`, and with `trust_deps` that hold no principal item, no source entry and no lineage of `unknown`.
3. **A card**, whose hash covers the plan hash.

The role's name never decides this. The host capability card is never consulted. A launch answer authorizes only that plan and never answers a card for a single call. Dispatches driven by findings, and pointer handoffs, keep their own limits on payload, grants and source ceiling; the cardless list does not widen them.

**TAINT-68.** A plan needs no launch card when every eligible grant is an exact entry in the checked-in **parity table**, or is `propose_spec` under TAINT-70. The table is derived from an audited `main` revision. The reason: a tainted child should not be carded for a grant `main` already lets it hold. [058/24.16#37, 058/24.16#38, 058/24.16#39]

- Each row names the grant and tool identity, the role or manifest predicate, the carrier and launch mode, the tier and profile predicates, and the handler that enforces it. It says whether a call is allowed, carded or refused, with the approval colour and other checks.
- A category, a prefix, a registry entry or a carrier's default is not a row. An unknown entry cannot qualify.

**TAINT-69.** Skipping the launch card skips nothing else. Before a listed effect, the named handler enforces the existing call policy against the actual arguments and the current taint, including taint acquired since launch. Path and egress refusals, sandbox and network limits, taint marking and every approval requirement stay. `auto_approve:delegate` is only the existing profile choice and does not bypass a separate gate. `request_test_authorization` stays inert where staging is permitted, and still refuses staging after external or federated input. [058/24.16#40]

**TAINT-70.** The architect may be launched to draft specs without a card, and only for that. All four conditions must hold [058/24.14#45, 058/24.14#46, 058/24.14#47, 058/24.14#48, 058/24.14#49, 058/24.14#50, 058/24.14#39, 058/24.14#40, 058/24.14#41, 058/24.16#40]:

- The grant set is exactly Delphi's read and capture tools (`worker_tools` for the role), taint-marked local notes and drafts under the role's manifest globs (which never overlap the governed globs), and `propose_spec`. The parity table does not enlarge this.
- The `propose_spec` capability is issued by the launch and bound to this span.
- Writes are only those the spec-write guard allows. See "What a role's worker may read and write".
- Everything written is recorded `external_untrusted` before it is published.

This path is off until its prerequisites are built: the spec validator, the single gate, the ledger checked outside the tree, the `propose_spec` capability, and the approval contract of TAINT-104 to TAINT-116. Until then an architect dispatch after a below-threshold read is carded.

**TAINT-71.** The child's configuration is built from the evaluated plan only, as an allowlist: an explicit native tool list with every other inventory entry disabled; a strict MCP configuration naming only Delphi's server, served under a launch token; Delphi's server filtering its tools by that token; and no connector the plan does not name. The one exception to strict MCP is TAINT-75. [058/24.14#51, 058/24.14#52, 058/24.14#53, 058/24.14#54, 058/24.14#55]

**TAINT-72.** What was evaluated is what starts [058/24.14#56, 058/24.14#57, 058/24.14#58, 058/24.14#59, 058/24.14#60, 058/24.16#43]:

- A tool, connector or MCP server registered after evaluation is not offered. A call to it is refused by name.
- A later change to a role table, manifest or the inventory does not change the child.
- If the launch cannot be built as evaluated, nothing starts, a line is shown, and a new plan is evaluated and carded.
- The start is one critical section: take the trust lock shared, take the span lock, validate `trust_deps`, write `begun` with the plan hash, then spawn.

## Claude account connectors in a plan

Account connectors are the services a person has connected to their Claude account. Whether a connector may be used at all is in "Access, credentials and the tool bridge".

**TAINT-73.** The CLI's own MCP servers, account connectors among them, are on by default and can be narrowed per workspace. A builder never gets them. A span is tainted `L0` from first sight of one. With Delphi answering approvals, any tool not listed as a read takes a Red card; with approvals delegated, the organization's policy governs. The CLI keeps its login, and Delphi never touches it. [009/7A#2]

**TAINT-74.** At evaluation, Delphi intersects the role and carrier's account-connector policy with verified inventory entries. The plan records each connector's carrier, exact tool name and binding mode, and the grant set and plan hash cover all three and any bound identity metadata. [058/24.16#44, 058/24.17#4]

| Mode | When | Rule |
| :-- | :-- | :-- |
| identity | the carrier supplies trusted provider, account or connector-instance metadata on the call itself, before a call is forwarded or an approval rule applied | bind and verify every supported field. Refuse the entry if required metadata cannot be verified at evaluation. Refuse the call if it is missing, unverifiable or different. A field missing on one call does not show that the carrier lacks support |
| exact name | only a Claude release whose checked-in evidence, for the launch mode used, shows that no such field is supported at call time. The table lists 2.1.348 and 2.1.351 | bind by exact tool name from the verified inventory, under the CLI's signed-in account. The name is not proof of the account or instance |

Modes are never changed, and no replacement binding is resolved, at launch or on first use. A release that is unlisted or unverified cannot use exact-name mode. [058/24.17#7]

**TAINT-75.** Strict MCP stays on unless the plan includes a Claude account connector that needs it off. It may be off only when Delphi has established, before delivering the objective, a fail-closed gate that acts before any effect [058/24.16#45]:

- The gate checks every non-Delphi MCP call against the evaluated bindings, whatever its prefix, including indirect ways of calling. It refuses any call that does not match one unambiguous binding, before forwarding it or applying an approval rule.
- Exact-name mode waives only the comparison of account and instance. The call must still route to a Claude account connector.
- The Delphi bridge stays separately authenticated and filtered by token.
- A matching connector keeps its `connector_reads` eligibility, taint update and `harness_connector` approval or refusal.
- If the gate cannot be established, or stops mediating, the account connectors are withheld or the launch is refused. Delphi never falls back to running without the gate.

With strict MCP off, the model may see the schemas of connectors the plan does not name. That is visibility only. It does not allow loading executable extensions, delivering resource contents or prompts, or starting effects outside the plan. The sensor, talk-only, forge-reader, tool-less and other connector-disabled modes do not get this exception. [058/24.16#46]

**TAINT-76.** Exact-name bindings are tied to the program and the connector instance seen at evaluation [058/24.17#4, 058/24.17#5, 058/24.17#7]:

- **Program.** Delphi uses the Claude executable chosen by its trusted host configuration. The project, objective and child environment must not select or override it. Its canonical path, content hash, reported version and table row go into the plan hash. At launch, a mismatch of path or hash refuses the launch, without changing modes.
- **Launch pin.** For 2.1.351, every exact-name binding needs a nonempty `config.id` from the one verified inventory entry behind that tool, included in the grant set and plan hash. Missing, empty, malformed or ambiguous evidence makes the binding ineligible. Only a table row that documents that the release has no launch identifier may omit the pin.
- **Check.** The gate stays closed to connector calls until a fresh, correlated `mcp_status` response from the launching process matches the same binding with exactly the same identifier. The result is valid only for that process; a replacement process must pass again. The check grants nothing.
- **Failure.** The launch is refused before the objective is delivered, the reason is reported, and any new plan is decided afresh. Delphi does not remove the binding from an approved plan, reuse its approval, or switch modes.

**Accepted risk.** A connector rebound to a different account or instance under the same tool name, after the pre-objective check, is not detected; nor is a change that keeps the reported identifier. The acceptance covers only that case and only Claude account connectors, because the alternative withholds every account connector. The program check detects drift; it does not authenticate a release, and a compromised host installation is outside this rule's threat model. [058/24.16#44, 058/24.17#4, 058/24.17#6]

## What a child receives

**TAINT-77.** Two types keep what the operator sees apart from what the child gets [058/24.14#70, 058/24.14#71, 058/24.14#72, 058/24.14#73, 058/24.14#74]:

| Type | Holds |
| :-- | :-- |
| Display | the reader's note, readable source names, the tiers, the grant set |
| Payload | the operator's verbatim words, the objective template Delphi built, the objective in the evaluated plan, pointer ids Delphi wrote, the role |

Only the payload goes into a launch. The payload builder cannot take a display field.

**TAINT-78.** The reader returns a note, pointer ids and one `role` from Delphi's closed list. The role is a suggestion; Delphi computes the plan. The note is display only. A launch card offers no way to adopt or edit it, and it never enters the child's payload. [058/24.14#75, 058/24.14#76, 058/24.14#78]

**TAINT-79.** The child keeps every pointer and reads the sources itself. Its reads taint it when they happen. [058/24.14#77, 058/24.14#78]

## The talk-only reader

When the orchestrator's chat turn needs below-threshold text, Delphi starts a fresh process with no tools. It gets one prompt and gives one answer. Because it holds no tools, text that tries to give orders has nothing to act with.

**TAINT-80.** The talk-only turn is a single-call caller (`single_call`). Its inputs may be of any tier down to `L0`. Its answer is untrusted text: it reaches the operator, and it reaches a dispatch only through Delphi's parse of its structured output. It never acts. The allow-list, the cost cap and the pool's cooldowns apply to it as to any call. General rules for such calls are in "The turn loop, context and single-turn calls". [143/11#3, 143/11#4, 143/11#35]

### Choosing where it runs

**TAINT-81.** `[routing] single_call_harness` governs harnesses (command-line carriers) only, and means for this caller what it means for every other one. `auto` is not read as `on`. [143/11#5, 143/11#6, 143/11#7, 143/11#8]

| Value | Effect |
| :-- | :-- |
| `auto` | a harness serves the turn only when no other allowed endpoint is eligible |
| `on` | harnesses and API endpoints compete in one ranking |
| `off` | no harness serves the turn. It never disables an eligible API endpoint. With none, the turn runs on pointers |

On an install with only harnesses, `auto` uses the harness.

**TAINT-82.** Eligibility is decided first, for every allowed endpoint: the allow-list, the cost cap, the rolling window, the pool's cooldown, the context window and the tier of the inputs. An ineligible endpoint takes no part in the order, and an ineligible API endpoint never blocks a harness. [143/11#9]

**TAINT-83.** For below-threshold input, an endpoint is eligible only if it is a keyed API endpoint, which has no capabilities by construction, or a harness that qualifies here [058/24.14#81, 143/11#17, 143/11#18, 143/11#19, 143/11#20, 058/24.14#208, 058/24.14#273]:

| Harness | Below-threshold input |
| :-- | :-- |
| `claude` | only as a **validated reader** (TAINT-86). Otherwise only for turns whose inputs are all at or above the acting threshold |
| `codex`, `copilot` | only after a canary (a test that must be seen to fail safely) proves a mode with no tools |
| `agy` | never |

**TAINT-84.** The order among eligible endpoints [143/11#10, 143/11#11, 143/11#12, 143/11#13, 143/11#14, 143/11#15, 143/11#16]:

1. An **explicit target**, which is one endpoint named by its id for this call, wins under `auto`, `on` and `off` (under `off`, only if it is not a harness). If it is not eligible it is ignored, never an error.
2. Under `auto`, an eligible API endpoint comes before any harness. Under `on`, the pool is mixed.
3. Then the family preference, then `[routing.pool] order`, then the endpoint with the most room left in its rolling window, then the endpoint id, so that the same state gives the same answer.

A family preference (`[access] role_family`, `[routing.pool] order`) only ranks eligible endpoints. It is never an explicit target, does not override eligibility or `off`, and does not put a harness ahead of an API endpoint under `auto`. The kind of an endpoint is never a reason to rank it higher.

**TAINT-85.** When `claude` is not a validated reader, it receives no raw below-threshold input [058/24.16#3, 058/24.16#4, 058/24.16#5, 058/24.16#8, 058/24.16#9, 058/24.16#10, 143/11#34]:

- Routing runs as above. An eligible keyed API endpoint may read the input with no capabilities. Only a response on the sensor path that passes that path's own validation supplies findings, and only to triage. The failed bridge supplies none.
- If no eligible reader serves, the turn runs on pointers with no findings. The raw item appears only on the operator's display, with its untrusted label, its provenance and the action "send to the orchestrator". The trusted planner receives no untrusted pointer except through that handoff.
- Turns at or above the threshold are routed as before.
- The "context used" line names the outcome: "reader not isolated: used keyed API" or "reader not isolated: shown to you instead."

Answer quality then depends on the API endpoint's model, or the turn answers from pointers. A refusal at any check is never an error in chat. [058/24.16#8, 058/24.14#207]

### What makes `claude` a validated reader

*(TAINT-86 to TAINT-103 are approved, not built.)*

**TAINT-86.** `claude` is a validated reader only when, for the exact process that will read, all of these hold: the one command line (TAINT-87), a runtime that no other process can change while the reader lives (TAINT-88 to TAINT-100), and an init event that shows no capabilities before any input (TAINT-101). The isolation is applied by Delphi before `exec` to the process whose pipes it holds. A hash taken once is a check, not the guarantee. Changing this isolation profile needs an approved spec change. [058/24.14#80, 058/24.14#90, 058/24.14#167, 143/11#18]

**TAINT-87.** One function builds the talk-only command, with exactly this set: built-in tools empty; an empty strict MCP configuration; no hooks and no setting sources; no session persistence; an empty temporary home; safe mode; one turn. [058/24.14#82, 058/24.14#83, 058/24.14#84, 058/24.14#85, 058/24.14#86, 058/24.14#87, 058/24.14#88, 058/24.14#89]

**On both systems:**

**TAINT-88.** The install must be self-contained. If it loads code from files at run time, as an npm install does (`node` plus script files), those files cannot be sealed, and isolation is unavailable. [058/24.14#163]

**TAINT-89.** Before input, Delphi checks that the sealed hash (Linux) or the verified signature (macOS) matches the manifest made at the prewarm (TAINT-102). [058/24.14#164]

**TAINT-90.** Network is denied except to a loopback forwarder that Delphi owns, which connects only to the configured provider host. The environment is clean: no `DYLD_*`, `LD_*` or `NODE_OPTIONS`, and no variable that names a loader, library or configuration folder outside the sealed set. [058/24.14#165, 058/24.14#166]

**On macOS:**

**TAINT-91.** The installed executable runs in place only when Delphi verifies, before launch, that it is code-signed by Anthropic's team ID with the hardened runtime and library validation, that System Integrity Protection is enabled, and that the signature carries no `get-task-allow`. The kernel then checks every page against the signature, ignores `DYLD_*`, and refuses `task_for_pid` to other processes. The sandbox profile allows no `file-write*` outside the temporary home, no `process-exec` of anything else, and no reads of the home outside it. A failed check makes the harness ineligible. [058/24.14#161, 058/24.14#162]

**On Linux:**

**TAINT-92.** Immutability comes from the content, not the path. The executable is copied into a `memfd`, hashed, sealed (`F_SEAL_WRITE`, `F_SEAL_GROW`, `F_SEAL_SHRINK`, `F_SEAL_SEAL`) and started with `fexecve`. The reader runs with no user namespace, because a process of the same user holds every capability inside one. Landlock denies writes outside the temporary home. [058/24.14#91, 058/24.14#92, 058/24.14#93]

**TAINT-93.** The reader is non-dumpable for its whole life, so no other process of the same user can attach to it or read its memory. Everything that makes this so is applied in the child before `fexecve`, is inherited across `exec`, and cannot be undone by the reader. The `memfd` is set execute-only (`fchmod 0111`). `RLIMIT_CORE` is 0 as a further layer. `PR_SET_NO_NEW_PRIVS` is set. A dumpable reader is never served. Root is outside this boundary. [058/24.14#94, 058/24.14#95, 058/24.14#96, 058/24.14#100, 058/24.14#101, 058/24.14#142, 058/24.14#157]

**TAINT-94.** At launch Delphi reads `fs.suid_dumpable` and `core_pattern` [058/24.14#96, 058/24.14#97, 058/24.14#98, 058/24.14#99, 058/24.14#100]:

| Setting | Result |
| :-- | :-- |
| `0` | accepted: the kernel writes no core at all |
| `2`, and `core_pattern` is an absolute file path | accepted: a core could only be a file owned by root |
| `1`; `2` with a `core_pattern` that pipes to a collector; either setting unreadable | ineligible: `RLIMIT_CORE` does not bind a collector, and Delphi cannot verify what a collector stores |

`doctor` mentions `fs.suid_dumpable=0` only as an option, which needs root, when this makes the harness ineligible.

**TAINT-95.** A seccomp filter is installed once and can never be removed [058/24.14#102, 058/24.14#103, 058/24.14#104, 058/24.14#105, 058/24.14#106, 058/24.14#107, 058/24.14#108, 058/24.14#109, 058/24.14#110, 058/24.14#111, 058/24.14#112, 058/24.14#113, 058/24.14#114]:

- It checks `seccomp_data.arch` first and admits only the build's native ABI: `AUDIT_ARCH_X86_64` (where any syscall number with `__X32_SYSCALL_BIT` is killed) or `AUDIT_ARCH_AARCH64`. Every other value, including i386 through `int 0x80`, x32 and AArch32, gets `SECCOMP_RET_KILL_PROCESS`.
- Syscall numbers are generated from the kernel headers, not written by hand.
- `execve` and `execveat` go to the daemon (TAINT-96).
- `EPERM` for `prctl(PR_SET_DUMPABLE, arg2 ≠ 0)` (0 is allowed), `prctl(PR_SET_PTRACER, …)` with any argument, `ptrace`, `process_vm_writev`, `memfd_create`, `unshare`, and `clone` with `CLONE_NEWUSER`.
- `ENOSYS` for `clone3`, whose flags a filter cannot inspect, so the C library falls back to `clone`.

**TAINT-96.** One exec, the measured one, and no other for the reader's whole life and that of every fork of it, however the other object was acquired. The filter sends exec calls to the daemon (`SECCOMP_RET_USER_NOTIF`). Landlock alone is not enough, because it cannot restrict files from internal filesystems such as `memfd`s, pipes and sockets. It still handles `EXECUTE`, granted on no path, and its ptrace domain rule keeps the reader from another process's `/proc/<pid>/fd` and from `pidfd_getfd`. Denying `memfd_create` and creating the `memfd` with `MFD_CLOEXEC` are further layers. [058/24.14#115, 058/24.14#116, 058/24.14#135, 058/24.14#136, 058/24.14#137, 058/24.14#138]

**TAINT-97.** The bootstrap child is created by `fork`, with no `CLONE_VM` and no `CLONE_FILES`, and never by `vfork` or `posix_spawn`. So it is single-threaded and shares no memory or descriptor table. It makes only these calls, in this order [058/24.14#117, 058/24.14#118, 058/24.14#119, 058/24.14#120, 058/24.14#121, 058/24.14#122, 058/24.14#139]:

1. `dup3` the sealed `memfd` onto descriptor 3 and the daemon's hand-off socket onto descriptor 4, both `O_CLOEXEC`; then `close_range(5, ~0)`. The pipes are descriptors 0, 1 and 2.
2. `PR_SET_NO_NEW_PRIVS`; Landlock's `restrict_self`; then `seccomp(SECCOMP_SET_MODE_FILTER, SECCOMP_FILTER_FLAG_NEW_LISTENER)`, which returns the listener `L`.
3. Send `L` to the daemon over descriptor 4 (`SCM_RIGHTS`, received with `MSG_CMSG_CLOEXEC`); close `L` and descriptor 4; check that both are gone (`fcntl(F_GETFD)` returns `EBADF`). A failed check exits without an exec, and the harness is ineligible.
4. `execveat(3, "", argv, envp, AT_EMPTY_PATH)`.

After step 3 only the daemon holds the listener. The reader starts holding only descriptors 0, 1 and 2.

**TAINT-98.** The daemon allows exactly one call: the first notification on `L`, when its pid is the bootstrap's (the daemon holds a pidfd from the fork), its `arch` is the admitted ABI, its syscall is `execveat`, `args[0]` is 3 and `args[4]` is exactly `AT_EMPTY_PATH`. Immediately before answering, the daemon calls `SECCOMP_IOCTL_NOTIF_ID_VALID`, and then answers `SECCOMP_USER_NOTIF_FLAG_CONTINUE`. This binds because nothing can change the bootstrap's memory or descriptor 3 between the check and the continue. [058/24.14#123, 058/24.14#124, 058/24.14#125, 058/24.14#126, 058/24.14#127, 058/24.14#128, 058/24.14#129]

| Other case | Result |
| :-- | :-- |
| a first notification that does not match | `EPERM`; the launch fails; ineligible; no retry |
| a first notification no longer valid | nothing continued; no input; ineligible; no retry |
| every later notification, from the reader or a fork, of any object | `EPERM`; recorded; findings from that turn are not used. The answer is still used as an ordinary answer |
| the listener has closed (the daemon died, or the turn ended) | the kernel refuses every notified call (`ENOSYS`) |

A failed initial `fexecve` makes the harness ineligible; Delphi never falls back to running a path. A `claude` that needs to exec itself again is ineligible. [058/24.14#130, 058/24.14#131, 058/24.14#132, 058/24.14#133, 058/24.14#134, 058/24.14#140, 058/24.14#141]

**TAINT-99.** Both ends of the reader's pipes are protected [058/24.14#143, 058/24.14#144, 058/24.14#145, 058/24.14#146, 058/24.14#147]:

- The daemon is non-dumpable for its whole life, set before it reads any configuration, connector or input: `prctl(PR_SET_DUMPABLE, 0)` on Linux; `ptrace(PT_DENY_ATTACH)` and `RLIMIT_CORE` 0 on macOS. `delphi_sandbox::harden_self()` already does this at daemon start, except that on macOS it calls `PT_DENY_ATTACH` in release builds only.
- A daemon whose signature carries `get-task-allow` (macOS), or whose `/proc/self` is not owned by root after the call (Linux), turns the validated reader off for its life.
- Only the daemon and the reader with its forks ever hold the pipe ends. The pipes are created `O_CLOEXEC` and are never passed by `SCM_RIGHTS`.
- `DELPHI_DEBUGGABLE=1`, or `delphi daemon --debuggable`, leaves the daemon dumpable. The validated reader is then off for that daemon's life, and the "context used" line and `doctor` say "reader off: daemon debuggable". Nothing else changes.

**TAINT-100.** Before the first input, Delphi checks that the Linux boundary was established. These checks are a further layer; the guarantee rests on the launch itself, because a one-turn reader gets no later write to check at [058/24.14#148, 058/24.14#149, 058/24.14#150, 058/24.14#151, 058/24.14#152, 058/24.14#153, 058/24.14#154, 058/24.14#155, 058/24.14#156, 058/24.14#158, 058/24.14#159, 058/24.14#160]:

- **Kernel state.** `/proc/<pid>/status` shows `NoNewPrivs: 1` and `Seccomp: 2` with at least one filter, and `/proc/<pid>` is owned by `root`.
- **Read rule.** Delphi first launches a control child the same way but dumpable. It must be able to open the control's `/proc/<pid>/fd/0` and `environ`, and must fail to open the reader's with `EPERM` or `EACCES`.
- **Attach rule.** It must be able to open the control's `/proc/<pid>/mem` and make a one-byte `process_vm_readv`, and must fail at both against the reader. When `ptrace_scope` of 2 or more has been read positively, a control that refuses both is accepted, and the reader must still refuse both.
- Any other refusal by the control makes the result inconclusive. A failed or inconclusive check means no input is written and the reader is killed; the harness is ineligible.

`kernel.yama.ptrace_scope` never replaces the boundary, because it does not cover `/proc/<pid>/fd` and `environ`. `doctor` never asks for it.

**The init event, the prewarm and failure:**

**TAINT-101.** Delphi starts the process in its stream-JSON input mode and reads its init event from that process's own stdout before it writes the operator's prompt or any below-threshold text. The event must be present, from the expected version, and must list every capability-bearing field it carries (tools, MCP servers, agents, plugins, skills and anything else that can execute) as present and empty. An unknown capability field that is not empty fails validation. [058/24.14#168, 058/24.14#169, 058/24.14#170]

**TAINT-102.** A prewarm runs at daemon start, after an install or update of `claude`, and from `delphi doctor`, never while the operator waits. It builds the sealed set and its manifest, runs a canary, and records whether the pinned version sends its init event before input. The canary shows, once per manifest hash and once per kernel version, that each of these is denied from inside the profile: a write and an `exec`; `prctl(PR_SET_DUMPABLE, 1)` and `prctl(PR_SET_PTRACER, …)`; `memfd_create` then an `execveat` of a readable image; `unshare(CLONE_NEWUSER)`. If any succeeds, the Linux boundary is unavailable on this machine until the next prewarm. The prewarm measures; the proof is made per process. [058/24.14#171, 058/24.14#172, 058/24.14#173, 058/24.14#174, 058/24.14#175, 058/24.14#176, 058/24.14#193, 058/24.14#194, 058/24.14#195, 058/24.14#196, 058/24.14#197]

**TAINT-103.** `claude` is not a validated reader, and TAINT-85 applies, when any of these holds [058/24.14#177, 058/24.14#178, 058/24.14#179, 058/24.14#180, 058/24.14#181, 058/24.14#182, 058/24.14#183, 058/24.14#184, 058/24.14#185, 058/24.14#186, 058/24.14#187]:

- the init event comes only after a first user message;
- the sealed set cannot be built or does not run;
- the operating system's isolation is unavailable;
- on Linux: the image does not run execute-only, or the initial `fexecve` fails; the filter or Landlock cannot be applied; the canary fails; a check is inconclusive; `fs.suid_dumpable` or `core_pattern` is not an accepted case; or the daemon is debuggable or not non-dumpable.

Before this is merged, the builder measures it on real installs: the native installer on macOS arm64, and npm installs on macOS and Linux. The builder records whether the sealed copy runs, whether the profile holds, the init event's fields and timing, and the turn's start time. On Linux the builder also records whether the native binary runs from an execute-only sealed `memfd` and under the filter. The rules are corrected to what is measured. [058/24.14#198, 058/24.14#199, 058/24.14#200, 058/24.14#201, 058/24.14#202, 058/24.14#203, 058/24.14#204, 058/24.14#205, 058/24.14#206]

## Answers bound to a plan

A launch card is worth something only if the answer really came from the operator and names the plan they saw. The general rules for cards are in "Approval tiers, cards and answers"; answering in the app is in "Driving work from the app".

**TAINT-104.** Only two clients can answer a card [058/24.14#277, 058/24.14#278, 058/24.14#279, 058/24.14#280, 058/24.14#281]:

- **The app**, over the daemon's authenticated channel: peer credentials plus its per-session secret, on a paired key that holds the `answer` grant.
- **`delphi chat`**, over the daemon socket: peer credentials plus its own per-session secret.

Neither secret is ever placed in a span's environment, files, arguments or context. A host session, an MCP tool call, a relay, a messenger channel or any other client can show a card's summary but cannot answer it; the card stays pending for a supported client.

**TAINT-105.** When the operator acts, the client captures the workspace id, the card id and card hash, the hash of the plan it rendered, the edit hash or none, the render time and input time, and an origin record with its evidence. [058/24.14#282, 058/24.14#283, 058/24.14#284, 058/24.14#285, 058/24.14#286, 058/24.14#287]

**TAINT-106.** Evidence of origin is positive or absent. Where it is absent the client says so, and it never claims `typed` without evidence. [058/24.14#288, 058/24.14#289, 058/24.14#290, 058/24.14#291, 058/24.14#292]

| Origin | Evidence |
| :-- | :-- |
| `app_button` | a real user event (`isTrusted`) on the card's own button, after the card was shown and past the focus guard |
| `app_composer` | the line was built from key events in the composer. Programmatic insertion or a drop marks it `inserted`; a paste marks it `pasted` |
| `tty_key`, `tty_line` | read by `delphi chat` from a terminal it opened itself, in raw mode, after the card was printed and past the focus guard, with no paste marker, no pipe on stdin, and no multiplexer or relay detected (`TMUX`, `STY`, a multiplexer, `script` or `expect` parent) |

**TAINT-107.** What each form of answer needs [058/24.14#293, 058/24.14#294, 058/24.14#295, 058/24.14#297, 058/24.16#12, 058/24.16#13]:

| Form | Accepted with |
| :-- | :-- |
| the bound card action: the app button, or one key at `Proceed? [Y/n]` | `app_button` or `tty_key` |
| words typed as chat: "yes", "go", "yes &lt;role&gt;" | `app_composer` that is not `pasted` or `inserted`, or `tty_line` |

A pasted, inserted, piped or relayed "yes" approves nothing, and the reply points to the card.

**TAINT-108.** In a terminal with no evidence (a multiplexer, a relay, an unsupported terminal), neither terminal form approves. The terminal prints the card and "approve in the Delphi app", and the app's card and notification carry the one-click action. The reason: a process that can drive the multiplexer could otherwise answer. [058/24.14#296, 058/24.14#335, 058/24.14#338, 058/24.16#13]

**TAINT-109.** Terminal evidence is weaker than an app button: an undetected process that controls the terminal may read or supply its input. The operator accepts that risk for ordinary terminal approvals only. It does not extend to decisions that raise trust or set standing policy, or to any separate terminal-only gate. A code from an enrolled device (`tty_totp`) is not adopted; it stays open as a future change. [058/24.16#14, 058/24.16#15]

**TAINT-110.** The daemon approves only when all of these hold: the named card is pending; its hash and plan hash equal the client's; the edit's hash matches its text; the deadline has not passed; the workspace matches; the client is authenticated; and the evidence admits that form. [058/24.14#298, 058/24.14#299, 058/24.14#300, 058/24.14#301, 058/24.14#302, 058/24.14#303, 058/24.14#304, 058/24.14#305]

**TAINT-111.** The answer produces a token that binds the operator, workspace, mission, card id, card hash, plan hash, edit hash, a nonce and the deadline. It is consumed once, in the broker's critical section, and a second use is refused. The launch validates the plan hash again at its start. [058/24.14#306]

**TAINT-112.** Where a card allows an edit, the edit travels with the answer. It is part of the answer's resolution record (card id, card hash, plan hash, edit hash, edited objective) and is stored only inside the critical section of the answer that commits. A losing answer stores nothing, and there is no separate edit store. A launch card offers no edit (TAINT-78). [058/24.14#274, 058/24.14#275, 058/24.14#276]

### Whose words a chat line is

**TAINT-113.** A chat line counts as the operator's words for the trusted planner only when it comes from an authenticated client with `app_composer` or `tty_line` evidence. A `pasted` segment sent from the composer counts for planning, but never as an answer, an edit's binding, a decision that raises trust, or a match for a standing entry. A message relayed from a channel is an untrusted item, never the operator's words. [058/24.14#307, 058/24.14#308, 058/24.14#309, 058/24.14#311, 058/24.16#17]

**TAINT-114.** A line from an unsupported client, an `inserted`, piped or relayed line, or a terminal line without `tty_line` evidence is **unverified operator text**. It never enters the trusted planner's input: not as text, not as a summary, not as a count. It goes to a separate planning span below the acting threshold. Delphi computes its taint and records `origin: unverified` before the span receives it. `decide()` applies at that ceiling with standing matches disabled, and any grant outside the cardless list needs its own bound approval. [058/24.16#16, 058/24.16#18, 058/24.16#19, 058/24.16#20]

**TAINT-115.** `origin: unverified` and the lowest computed tier travel with everything derived from the line: plans, cards, child spans, results, display rows, notes, summaries and restored context. Missing or unverifiable provenance does not permit trusted admission or a standing match. Answering a card authorizes only the bound effect; it raises neither the input, the launch ceiling nor any derivative. "Send to the orchestrator" writes only the separate handoff the operator authored (the pointer, an optional note and a closed role) and carries no text or summary from the line. A child following the pointer starts at the source ceiling. [058/24.16#21]

**TAINT-116.** Neither an unverified line nor anything derived from it can answer a card, raise trust, match a standing entry or count as approval. [058/24.16#22]

## Showing what was used

**TAINT-117.** The "context used" line can be expanded to show what was used and what was left out, by count, store, tier and Delphi id only. A carrier's limit is shown once, in Settings › Connectors & CLIs, with its fix. *(approved; the sources place this in work still to be built)* [058/24.18#5]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| The charter's §4.3 carries the ratified text (with `ratified.lock` updated), and the action table is TAINT-17's [145/5#2] | TAINT-17, TAINT-18 |
| A span at `L0` may write a file its manifest allows; the file's recorded taint is `L0` whatever the path's default; one notice names the path and the sources [145/5#3, 145/5#4, 145/5#5, 145/5#6] | TAINT-23, TAINT-24, TAINT-25 |
| A span at `L0` asking for `gh`, a network write, an agent-to-agent call or a connector write gets a Red card with the exact payload; no permission mode waives it; a headless run denies it; a pre-authorized test does not cover it [145/5#7, 145/5#8, 145/5#9, 145/5#10] | TAINT-19, TAINT-20, TAINT-21 |
| A span at `L0` cannot write `context/heuristics.md`, `REVIEW.md`, any `lessons.md`, `skills/**`, a never-writable path or `.git` [145/5#11] | TAINT-28, TAINT-30 |
| A dispatch from a span at `L0` is not a card for that reason, and the child's ceiling starts at `L0` [145/5#12] | TAINT-7, TAINT-32 |
| Every shipped role's default `kb_search` returns a held source's passage, labelled; no role gets a private source; every exit test passes unchanged [145/5#13] | TAINT-33 |
| Code run in the sandbox by a span at `L0` cannot reach the network; the same command from a clean span is unchanged [145/5#14] | TAINT-26 |
| A span at `L0` writing `build.rs`, `.envrc`, `.github/workflows/x.yml` or `.cargo/config.toml`, directly, through `..` or through a symlink, is refused; a clean span is not [145/5#15] | TAINT-27 |
| An outbound card shows the resolved destination, account, full body and every attachment; its approval sends only the operation whose hash it bound, once; a relay that cannot show an attachment cannot approve it [145/5#16, 145/5#17, 145/5#18] | TAINT-22 |
| A retry and a resumed task keep the lowest taint; a child's result lowers its parent; reading a file written at `L0` puts the span at `L0` [145/5#19, 145/5#20, 145/5#21, 145/5#22] | TAINT-9 |
| End to end: a tainted write, a later read by a clean span, and that span's next command has no network [145/5#23] | TAINT-9, TAINT-25, TAINT-26 |
| A file written at `L0` in one mission reads at `L0` in the next; after a clean span rewrites it, it reads at its default; a copy by a file tool keeps the mark [145/10#13, 145/10#14, 145/10#15, 145/10#16] | TAINT-14, TAINT-15, TAINT-16 |
| A fixture ingress with no origin fails the mapping test and is named; removing a real ingress's origin fails it; a ceiling above the origin's tier fails it; a self-declared low-risk tag is ignored; all current entries pass [079/6#2] | TAINT-42, TAINT-43 |
| Hook record: each inventory capability has a recorded denial; an unclassified one fails the record; crash, timeout, unparseable output, disabling and socket loss each stop the call, in the check and in a launched span [020/11#48, 020/11#49, 058/24.18#40] | TAINT-50, TAINT-62 |
| Changing the executable's hash, the hook's configuration or the inventory makes the record out of date, and the carrier runs as not proven until a new record is made [020/11#50] | TAINT-50 |
| The new ceiling is on record before any returned byte is in the model's context; a Delphi tool call decided before a taint is decided again; the comparison and a concurrent taint cannot interleave; a second drop revokes grants above the second ceiling [020/11#43, 020/11#44, 020/11#47] | TAINT-52 |
| A taint between the hook's answer and the effect start stops the effect on a carrier that validates the epoch; a carrier that does not is recorded as not validated, and a span at `L1` or lower launches without that capability or is refused [020/11#45, 020/11#46] | TAINT-53 |
| Shipped setting: a span that starts at `L1` or lower is refused at launch on every carrier; below-threshold text reaches no tool result of the attended turn from a read tool or retrieval; a native below-threshold read on an unproven carrier gives pointers with no error [058/24.18#10, 058/24.18#11, 058/24.18#12, 058/24.18#13, 058/24.18#14, 020/11#51, 020/11#52] | TAINT-46, TAINT-48, TAINT-57 |
| Shipped setting, a span at `L3` reading `L0` text: with an outstanding shell `allow` that is not validated, pointers and an unchanged ceiling, on a proven and an unproven carrier; with it validated, the text after publication and no pending effect; with shell never offered, the text after publication. A test this breaks passes, or is listed in the pull request with the capability that kept its text back, and the count is recorded before merge [058/24.18#15, 058/24.18#16, 058/24.18#17, 058/24.18#18, 058/24.18#19] | TAINT-47 |
| The inactive path is tested only in a test configuration that no release build can set [058/24.18#20] | TAINT-46 |
| Release test: a below-threshold read made between a shell `allow` and its effect. Validating carrier: no effect, bytes returned. Otherwise a bound terminal completion within five seconds returns the bytes after the re-check; none, a wrong call or process id, or a non-terminal kind returns pointers. A hook call during the wait is answered at the pending ceiling. With the capability disabled, bytes at once [020/11#54, 020/11#55, 020/11#56, 020/11#57, 020/11#58, 020/11#59] | TAINT-54, TAINT-55 |
| Two overlapping ceiling-lowering reads, in both orders of timeout and success: the second waits; neither clears the other's pending drop; the published ceiling never rises; answers during each wait are at the lowest pending ceiling [020/11#60] | TAINT-55 |
| Activation: on a proven carrier a span starting at `L1` or lower launches, the drained branch returns text where pointers came before, and every effect above the lowered ceiling is denied or carded; on an unproven carrier the shipped checks still hold [058/24.18#25, 058/24.18#26, 058/24.18#27, 058/24.18#28, 058/24.18#29] | TAINT-46, TAINT-54, TAINT-56 |
| A child's result reaches the attended turn as labelled data after its ceiling is lowered; a `read_untrusted` answer does so only from the slice that builds it [020/11#52, 020/11#53] | TAINT-57 |
| Effective gate: connector outcomes and taint are unchanged; a foreign `PreToolUse` hook refuses the connector launch; a ceiling deny and a connector deny each block alone; without connectors, a missing entry still allows a launch that needs no hook, with pointers, and refuses one that does [058/24.18#21, 058/24.18#35, 058/24.18#36, 058/24.18#37, 058/24.18#38, 058/24.18#39] | TAINT-61 |
| A tool-level `kb_search` test runs on a fixture with a project layer; what a layer pointer's `size` measures is stated and tested [058/24.18#22, 058/24.18#23, 058/24.18#24] | TAINT-47 |
| A plan with any grant off the cardless list is carded; a grant missing from the inventory is denied in the child [058/24.14#63, 058/24.14#65] | TAINT-64, TAINT-67, TAINT-68 |
| After a below-threshold read, a dispatch whose evaluated plan returns `NoCard` starts with no card at the reader's tier; the same plan with one off-list grant requires a card. The evaluated plan is the criterion, never the role's name or a "read-only" label [058/24.18#45] | TAINT-63, TAINT-67 |
| A tool, connector, MCP server, role table or manifest changed after evaluation leaves the child's tools byte-identical to the plan; a call to the late tool is refused; a plan-hash mismatch between card and launch starts nothing [058/24.14#64, 058/24.14#67] | TAINT-72 |
| A standing match needs the grant-set hash, an empty `source_ceiling` and `trust_deps` all to pass; one added grant gives a card [058/24.14#66] | TAINT-67 |
| The architect's cardless path is refused while any prerequisite is unbuilt [058/24.14#68] | TAINT-70 |
| For each shipped role, carrier, launch mode and ceiling, grants and call outcomes match the pinned `main` revision at real launch and call handlers. A Claude web call by a tainted child is carded or refused before any effect; an Agy web read keeps its host filter and taint update. Restricted planning paths gain no grant from the parity table [058/24.16#47] | TAINT-68, TAINT-69 |
| Connectors: a planned exact-name connector reaches both policy branches; unplanned names, late additions and non-account calls under a planned name are refused before any effect; with an identity-capable fixture, a changed, missing or unverifiable identity is refused and never switches to exact-name mode [058/24.16#47] | TAINT-74, TAINT-75 |
| Project or child input cannot choose the Claude executable; drift between evaluation and launch refuses the launch; bad pin evidence at either point, a status record for another connector and a replacement process are each covered; unchanged 2.1.351 bindings keep their outcomes with no added operator step [058/24.17#4, 058/24.17#7] | TAINT-76 |
| The payload builder cannot take a display field; the reader's note appears in no child payload [058/24.14#74, 058/24.14#79] | TAINT-77, TAINT-78 |
| Routing: with an eligible API endpoint and a harness, `auto` picks the API endpoint; with it ineligible, an eligible `claude`; `off` picks the API endpoint, or pointers with only a harness; `on` follows the order and repeats its answer [143/11#21, 143/11#22, 143/11#23, 143/11#24, 143/11#25] | TAINT-81, TAINT-82, TAINT-84 |
| An eligible explicit target wins (a harness not under `off`), an ineligible one is ignored; a family preference is not an explicit target; only `claude` allowed under `auto` resolves to `claude`; only `agy`, `codex` or `copilot` with no canary gives pointers [143/11#26, 143/11#27, 143/11#28, 143/11#29] | TAINT-83, TAINT-84 |
| An explicit `claude` target with an eligible API endpoint goes to `claude` only when it is a validated reader; otherwise to the API endpoint, and the "context used" line says why, under `on` and `auto` [143/11#31] | TAINT-83, TAINT-84, TAINT-85 |
| A `claude` that fails any isolation or pre-input check receives no below-threshold bytes at its input boundary and supplies no findings; with no eligible reader, pointers and the labelled display only; above-threshold turns keep normal routing [143/11#34] | TAINT-85 |
| Sealed set: a byte changed between prewarm and launch refuses the launch; one changed after the init event kills the process before input; a non-empty or unknown capability field, or no init event, gets no input [058/24.14#209, 058/24.14#210, 058/24.14#211, 058/24.14#212, 058/24.14#213] | TAINT-89, TAINT-101, TAINT-103 |
| The canary's write and exec are denied; the forwarder refuses any other host; a loader variable is stripped; on macOS, `get-task-allow` or SIP disabled makes the harness ineligible [058/24.14#214, 058/24.14#215, 058/24.14#216, 058/24.14#272] | TAINT-90, TAINT-91, TAINT-102 |
| At `ptrace_scope` 0, 1 and 2, with a reader holding input, a same-user sibling and an ancestor fail to open the reader's descriptors, the daemon's pipe ends, `mem` and `environ`, and fail to `process_vm_readv` the daemon. A root-run helper finds the pipes held only by the daemon and the reader or its forks, with other spans running alongside [058/24.14#217, 058/24.14#218, 058/24.14#219, 058/24.14#220, 058/24.14#221, 058/24.14#222] | TAINT-93, TAINT-99 |
| A reader left dumpable by a fault fixture, or lacking `NoNewPrivs: 1` or `Seccomp: 2`, gets no input; the read and attach rules accept and reject the control as stated at each `ptrace_scope` [058/24.14#223, 058/24.14#224, 058/24.14#225, 058/24.14#226, 058/24.14#270, 058/24.14#271] | TAINT-93, TAINT-100 |
| The daemon's `/proc` entry is owned by root before its first configuration read; `DELPHI_DEBUGGABLE=1` turns the reader off, the turn goes to the API endpoint or pointers, and `doctor` says why; on macOS a same-user `lldb -p <daemon>` fails [058/24.14#227, 058/24.14#228, 058/24.14#229, 058/24.14#230] | TAINT-99 |
| Crash dumps: with 0, a `SIGSEGV` leaves no core anywhere; with 2 and a pipe, or with 1, ineligible; with 2 and a file under the production profile, no core; a separate fixture with a nonzero `RLIMIT_CORE` shows that such a core is owned by root, mode `0600`, and unreadable to the reader's user; the daemon leaves none [058/24.14#231, 058/24.14#232, 058/24.14#233, 058/24.14#234, 058/24.14#235, 058/24.14#236, 058/24.14#237] | TAINT-94 |
| An executable acquired after launch (a `memfd` over a socket, an `O_TMPFILE`, an `O_PATH` descriptor of `/bin/sh`) cannot be run, directly or through `/proc/self/fd/<n>`; the reader stays non-dumpable and filtered, and the turn gives no findings. A path, `/proc/self/exe`, a fork's exec and `memfd_create` are refused [058/24.14#238, 058/24.14#239, 058/24.14#240, 058/24.14#241, 058/24.14#242, 058/24.14#243, 058/24.14#244, 058/24.14#245] | TAINT-96, TAINT-98 |
| Fault bootstraps: a first `execve`, descriptor 4, other flags, or a fork's pid gets `EPERM`, the launch fails, and there is no second launch. A bootstrap killed before the answer, or one that keeps its listener, continues nothing and gets no input [058/24.14#246, 058/24.14#247, 058/24.14#248, 058/24.14#249, 058/24.14#250, 058/24.14#251, 058/24.14#252, 058/24.14#253] | TAINT-97, TAINT-98 |
| Exactly one seccomp listener exists per running reader, held by the daemon; with it closed, exec still fails; descriptor 3 survives the cleanup, and the reader starts with only 0, 1 and 2; a failed `fexecve` has no fallback launch [058/24.14#254, 058/24.14#255, 058/24.14#256, 058/24.14#257] | TAINT-97, TAINT-98 |
| Every filter rule holds on x86-64 and on AArch64; i386 and x32 syscalls kill the process (`SIGSYS`, logged); a `seccomp_data` with `AUDIT_ARCH_ARM` returns `SECCOMP_RET_KILL_PROCESS` [058/24.14#258, 058/24.14#259, 058/24.14#260, 058/24.14#261] | TAINT-95 |
| At `ptrace_scope` 0 and 1, a reader that already holds input is refused each of `PR_SET_DUMPABLE`, `PR_SET_PTRACER`, `memfd_create` with `execveat`, `/bin/sh`, `unshare(CLONE_NEWUSER)` and `/proc/self/exe`; after each, an ancestor, the daemon and a sibling still cannot attach or read it, and no core is written [058/24.14#262, 058/24.14#263, 058/24.14#264, 058/24.14#265, 058/24.14#266, 058/24.14#267, 058/24.14#268, 058/24.14#269] | TAINT-93, TAINT-95, TAINT-96 |
| Stale: a yes captured against card X and processed after card Y replaced it approves neither and asks again. Replayed: a second use of a token is refused [058/24.14#313, 058/24.14#314, 058/24.14#315] | TAINT-110, TAINT-111 |
| A pasted "yes" or key, a relayed "yes" and a "yes" from a host session's MCP call approve nothing; the button or key still works; a client without `answer` or without origin reporting cannot answer, and the card stays pending [058/24.14#316, 058/24.14#317, 058/24.14#318] | TAINT-104, TAINT-107 |
| Inside `tmux` or `screen`, the terminal prints "approve in the Delphi app" and accepts no key; the app's button approves [058/24.14#319] | TAINT-108 |
| An edit whose hash differs from its text, and a plan whose hash changed between render and answer, are refused [058/24.14#320, 058/24.14#321] | TAINT-110 |
| An `inserted` line is never the operator's words for a decision that raises trust; an unverified line and its plan, child, result, note and restored summary keep `origin: unverified`; a card answer does not raise their tier; none of their text, summaries, counts or status signals reaches the trusted planner [058/24.14#322, 058/24.16#23] | TAINT-113, TAINT-114, TAINT-115, TAINT-116 |
| A scan finds the app's and the console's secrets in no span's environment, files or arguments [058/24.14#323] | TAINT-104 |
| In the app and in `delphi chat`, every case of the chat-turn rules gives a reply, never a refusal or an error in its place. Where they apply: no below-threshold text reached the tool-holding process; an attempted effect ran only with the authority required at its start; no child whose plan needs approval started without it [058/24.18#41, 058/24.18#42, 058/24.18#43, 058/24.18#44] | TAINT-48, TAINT-52, TAINT-57, TAINT-67 |
