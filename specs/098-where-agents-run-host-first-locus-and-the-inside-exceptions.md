---
id: spec-098-where-agents-run-host-first-locus-and-the-inside-exceptions
title: "098: Where agents run: host first, the inside exceptions (Council, panel seats, red team), a locus declaration, routing for any query, and a research path that works the first time"
author: architect
timestamp: 2026-11-10T00:00:00Z
status: approved   # by the operator, 2026-11-10 ("approve spec 098"): the text as written. OD-1 to OD-6 and OD-8 to OD-11 of section 14 take their recommendations. OD-7 (inside fetch) was decided by the operator the same day ("7a yes, 7b off"): 7a is approved, 7b is off and not built. A review with a completed red-team Round 2 (section 17) was not run before approval. The text takes effect when this pull request merges.
approved_by: operator (2026-11-10; 098-A3 approved 2026-12-18, PR #1302, at 7c5845930157, "approve […] and 098-A3 (#1302)"; 098-E1 approved 2026-12-21, PR #1401, at 0ad0da31d, with the Council waiver, "approve 098-E1 with the council waiver, merge 1401 when green")
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: low   # written from the repo's specs and a sample of the code, not from live runs; how much a thin knowledge base and trusted list limit research (§7.5) is argued from the code, not measured
source_mission: 2026-11-10-session
tags: [spec, hosts, locus, council, panel, red-team, routing, research, builder, draft]
---

# Spec 098: Where agents run

> **Amendment 098-A3 (approved 2026-12-18 by the operator, §22):** when the operator's source list does not parse, a host's WebFetch is no longer denied: hosts rejected in the last list that parsed stay denied, and every other fetch passes untouched; only when that last list is lost too is every WebFetch denied, with a repair line. Source triage becomes a list and a digest line by default, not cards.

> **Status: approved by the operator, 2026-11-10** (OD-7: 7a yes, 7b off, section 14). It amends and consolidates [`062`](062-delphi-as-host-agent-mcp-server.md), [`066`](066-mcp-research-endpoint-and-role-identity.md), [`072`](072-host-cognitive-parity-and-external-orchestration.md), [`077`](077-host-mention-routing-and-themed-alias-resolution.md), [`086`](086-outside-council-panel-and-host-subagents.md), [`091`](091-seats-families-and-outside-launch.md) and [`041`](041-agent-registry-routing-and-role-extensions.md), and amends [`052`](052-knowledge-status-capture-on-contact-and-the-digest.md) §3.1, [`040`](040-validator-role-and-fact-ratification.md) §18.2 and [`066`](066-mcp-research-endpoint-and-role-identity.md) §5 and §9.3 (a `corroborated` status and a `trusted_sources` flag). One spec, ten slices (§13; S1 ships as four pull requests).

> **Amendment 098-A1 (§20) approved by the operator, 2026-12-05** (OD-1 to OD-6 as recommended, §20.8): source triage by the operator (trust this source, reject, not now) and failed fetches that cost less. S1 may be built now; S2-S4 wait for S1's measure (§20.7 item 1).

## 1. Scope and objectives

When an operator works in a host (Claude Code, Copilot CLI, Codex, `agy`) and calls Delphi, the work should happen **in the host**, with the host's full tools and skills, and Delphi should supply the persona, method, specs, knowledge, memory and the checks the host cannot do for itself. Delphi runs a role **inside** only where its audit trail or its model families are the point.

**What exists already (verified on `main`, 2026-11-10), so this is not rebuilt:**

- Host-side adoption of a role: `get_agent`, the `delphi` plugin skill and the `CLAUDE.md` template (077 §3.4, 062 §4). A pack is instructions, not authority (062 §4.4; 072 §1.1).
- The daemon Council (`request_council`, 072 §8.1) and the server-held Panel with foreign seats, N seats by family, seat receipts, the family table, `require_families` and the `homogeneous` label (086, 091; `council_open` takes `foreign_seats`).
- `spawn_agent_pack` (072 §4.2): a deterministic, ephemeral pack from a base role, with a content hash.
- `route` and `search_agent_registry` over bundle agents (041 §4), `consult_orchestrator` (072 §4.1), `request_research` (066), `record_session_summary`, and staged, ratified-only proposals (062 §14 item 6).

**What is missing or wrong:**

1. The rule "the host runs the work, the inside runs the exceptions" is nowhere stated, and a role or skill cannot declare where it runs.
2. Mode B of 072 §8.2 lets a host run a "council" with no daemon (`barrier: none`). It is not a Council and must not be called one.
3. A red-team review exists only as a seat inside a Panel. There is no standalone, mixed-family red-team review.
4. `route` ranks only bundle agents. It does not rank the canonical roles, say where to run, or say how sure it is.
5. The host never reaches for the Scout or Investigator on its own, and no role has a stated order in which to look: knowledge base, trusted sources, then the wider world. A role that finds one of its inside tools limited stops with "I can't", when the host beside it has the tool.
6. **Research is limited while the knowledge base and the trusted list are small, and it holds back what it finds (§7.5).** Inside, the fetcher reaches only listed hosts and the span has no general search tool; pages from hosts off the trusted list are held for operator review instead of kept; a claim backed by several independent sources has no label that says so; and nothing sends the host's own search back in to grow the library.
7. Nothing says how a build in the host relates to the spec gate, or requires that an approved spec was formalized and reviewed inside.
8. **A Council or an inside job shows only a coarse phase (§19).** On 2026-11-10 a running Council read "convening: choosing the seats" for about ten minutes while its seats were working, because the phase is counted from stances. The host could not tell slow from stuck, convened a second Council on the same text, and the duplicate spent about 487,000 tokens beside the original's 426,000. No host tool could cancel either.

### 1.1 Non-goals

- **Widening authority.** A role served to a host is instructions, not authority (062 §4.4). Nothing here lets a host act outside its own permissions, approve its own action, or raise the trust of content it read. Red actions still always ask.
- **Enforcing a role's limits in the host.** The host cannot be made to honor a role's read-only scope. This is accepted by the operator (2026-11-10) and written as a limitation (§12). The separation of §3 is what makes it acceptable: what needs enforcement runs inside.
- **Red team in every family.** A red-team review may be mixed or single-family, and the caller chooses the seats (§6.2).
- **Remote hosts, dollar budgets, new memory stores.** As 062 §1.1.
- **Free-form agent authoring.** Generated agents stay the deterministic composition of 072 §4.2 (§9).

### 1.2 Simpler alternative considered

Do only slices S2 (relabel Mode B) and S5 (the research reflex), and leave the rest as convention. Rejected: without the locus declaration and a `route` that says where to run, the rule stays prose that each host reads differently, and the reflex would send requests to a research path that has nothing to bring back and no way to grow.

## 2. Principles

1. **Host first.** Unless §3 says otherwise, a role runs in the host. Delphi grants nothing.
2. **Inside where the audit trail is the product.** A Council always runs in the daemon. If the daemon is unreachable, the answer is a typed error, never an imitation.
3. **Labels carry the honesty.** Every record says where each seat ran and in which family. A single-family panel is labeled, not refused (H-008).
4. **Best effort outside.** Host behavior in this spec (the reflex, the offer, the summary) is guidance Delphi cannot enforce. It is written that way.
5. **Advisory output stays advisory.** What the host sends back is `host-reported`, taint-limited, and never promoted without ratification (GOVERNANCE §4).
6. **Deterministic first.** Routing, locus and thresholds are code and data. No model runs to decide where a role runs.

## 3. The rule and the locus table

### 3.1 The table

| Activity | Runs | Notes |
| :-- | :-- | :-- |
| Council | **inside** (TUI or headless), always | Typed error if the daemon is unreachable (§5). |
| Panel | **host**, plus inside seats for families the host lacks | Single-family allowed, labeled (§6). |
| Red team | **host seat plus inside seats** of other families, caller's choice | May be single-family or mixed (§6.2). |
| Research and investigation (Scout, Investigator) | **host**, on the source ladder (§7.1): Delphi's knowledge and trusted sources first, then the host's own tools and connectors; offer the inside route when Delphi was not invoked explicitly | §7. |
| Build (Builder) | **host**, against an approved spec | §10. |
| Spec formalization and review | **inside** | §10. |
| Everything else | **host** | Skills translate; they do not limit either side. |

### 3.2 The `locus` declaration

Roles (`agents/<role>/AGENT.md`) and skills (`skills/<name>/SKILL.md`) take an optional frontmatter field `locus: host | inside | either`.

- **Absent means `either`.** The host runs it unless the table above sends it inside.
- `inside` means the host must not run it. `council-moderation`, `council-parliamentarian`, `external-comms-dispatch`, `github-ops-sync` and `mcp-server-integration` start as `inside`. The slice confirms the list with the architect and red-team.
- A role with `host_servable: false` (the messenger) is `inside` by that rule; `locus` does not override it.
- `get_agent` and `get_skill` return the `locus` in the pack header. The record of a run (`venue`, set by the daemon from the transport, 086 §4.1) says where it actually ran. `locus` is a declaration; `venue` is a fact.
- The schemas under `schemas/` and `docs/reference/` are updated; frontmatter is linted.

## 4. Host-portable definitions

A pack names the **capabilities** a role expects, not Delphi's internal tool names: `read`, `search_code`, `search_web`, `fetch`, `edit`, `shell`, `delegate`. A host adapter under `ecosystem/<host>/` maps each capability to that host's tool (for Claude Code: `Read`, `Grep`, `WebSearch`, `WebFetch`, `Edit`, `Bash`, `Agent`). The adapter carries a `version` and a content hash; `get_agent` returns the hash of the adapter it was written for, and a stale adapter is reported by `delphi doctor` (as 046's drift check).

- A capability the host lacks is reported in the pack header as unavailable; the role proceeds without it and says so.
- The pack's standing sentence is unchanged: "Your host's permissions apply to everything you do. You have no authority beyond them."

## 5. Councils run inside only

- Mode B of 072 §8.2 (`council/federated_agenda`, host-run, `barrier: none`) is **renamed** "unaudited agenda" in the prompt, the skill and every record. It is never called a Council or a ruling. 086 §4.4's last row says the same.
- `request_council` answers a typed error `council_unavailable {reason}` when the daemon is not running, is disabled (`disabled_by_operator`), or cannot seat the Council. The error text tells the host: do not convene the agenda and present it as a Council; offer a Panel (§6) or ask the operator to start Delphi.
- A host cannot relabel a Panel or a red-team review as a Council. The record's `venue` and `council_format` fields are written by the daemon; `propose_council_record` keeps `barrier: none, source: host-reported` and is shown as imported.
- **`council_unavailable` is a terminal, machine-readable answer, and the host fails closed on it:**

  ```json
  {"error": "council_unavailable", "reason": "daemon_down | disabled_by_operator | seats_unavailable",
   "fail_closed": true, "offer": ["panel", "start_delphi"],
   "must_not": ["convene_agenda_as_council", "retry_silently", "simulate_seats"]}
  ```

  The skill and the `CLAUDE.md` template tell the host to show the operator this answer and the offer, and to stop. A host that ignores it cannot be stopped by Delphi, and the accepted gap (§12) says so. What Delphi does enforce is that **nothing a host submits can be labelled a Council**: the daemon rejects `council_format`, `venue: daemon` and the word "Council" as a record kind in any payload from the host socket, and `propose_council_record` imports are stored as `imported, barrier: none, source: host-reported` and shown that way.

## 6. Panels and red team

### 6.1 Panels

A Panel runs in the host as in 086. Delphi adds inside seats of other families by `foreign_seats` (086 §6.4, 091). With no other family available the Panel runs entirely in the host and the card says `1 family · N models, homogeneous`. Nothing here changes the Panel's barrier rules.

### 6.2 Red team

A red-team review is a Panel of `kind: red_team` (a new value on `council_open`): the host runs its own red-team pass, and the daemon runs the requested inside seats.

- **Seats are the caller's choice**: for example host plus one foreign family, two foreign families and no host seat, or the host seat alone. The default, when a foreign family is available, is host plus one foreign seat. There is no requirement to cover every family and no cost threshold in this spec.
- Foreign seats are blind to the host pass: Round 1 is held in daemon memory until every seat is in (086 §4.2); the host's findings reach a foreign seat only in a later round, as fenced data (086 §4.3).
- The result is a findings list, not a ruling: each finding has a severity, the seat, and the **family from the receipt** (091 SR-1), never the family the host declared. Disagreements stay separate. Red-team output is advice.
- `ask_family` (091 SR-5) is built in the same slice, as the one-question form.

### 6.3 Family honesty

The family a host declares is used only to pick a *different* family for a foreign seat (086 §6.4). The family shown to the operator and counted toward `require_families` comes from the daemon's receipt and the family table. A host that declares a wrong family produces a wrong choice, never a wrong label. The card says "host-declared" where it shows the host's own family.

## 7. Research and investigation

### 7.1 The source ladder

The Scout works down this ladder, in order, and **stops descending when the question is answered** with cited evidence. Each rung adds to what the one above found; none replaces it.

| Rung | Sources | How, in a host | How, inside |
| :-- | :-- | :-- | :-- |
| 1. Knowledge base | all KB entries on the topic, with their `knowledge_status` | `kb_retrieve`, `search_kb`, `search_memory` | `kb_search`, `recall_memory` |
| 2. Trusted sources | entries from the operator's trusted-source list, already kept or fetchable | `request_research` (the pipeline) or the host's fetch limited to the listed hosts | the research pipeline |
| 3. Close sources | the project and workspace files, then what the host is connected to and the operator has approved: team chat, meeting transcripts, email, shared documents, issue trackers | the host's own search and connector tools (§7.2) | not available inside; the role says so and the host rung takes over |
| 4. The wider world | primary and official sources first, then reputable secondary sources, then the open web, radiating outward in that order | the host's search and fetch tools | trusted hosts only (066 §6); beyond them the role says so and the host rung takes over |

The Investigator and the Red team follow the same shape, each with its own rung 1 (§7.4). A source found on a rung carries that rung in its citation, so a reader sees how far out a claim came from.

The Scout and Investigator manifests (`agents/scout/AGENT.md`, `agents/investigator/AGENT.md`) state the ladder. `agents/` is a governed path; this change waits for approval of this spec and carries `Implements-Spec`.

### 7.2 Host sources are the host's to approve

> **See [`specs/121`](121-data-sensitivity-private-internal-and-confidential.md) §11 (operator, 2026-11-15):** unchanged for library-private entries. Whether the `private_to_models` rule also holds for items that carry the `personal` handling trait is 121 §16 question 3 (until answered, the same rule is applied to them); confidential items never go to a foreign-family seat (121 §6 item 8).

- **The operator approves host sources in the host**, in its own settings and permission system (for Claude Code, its connector and tool permissions and a "research sources" section of `CLAUDE.md` that `delphi connect` writes as a template). Delphi does not read these settings, does not grant them and cannot widen them. The pack says: use the sources your host has approved, in rung order; do not ask Delphi for access to them.
- **A missing source is skipped, not an error.** If a host has no Slack, no meeting-transcript tool or no email connector, the role goes to the next rung and says which rungs it used.
- **Private by default; public only when the daemon can check it.** Content enters the library like any other: no preview, no per-item approval, nothing held. The `private` flag (055 §10.1) is decided by the daemon, **not by the host's declared `rung`**:
  - A claim is **public** only when it carries a source URL and a quote that the daemon fetches itself and finds in the page (a daemon refetch, under the fetcher's rules). Everything else is stored **private**: no URL, no quote, an unfetchable page, a missing, invalid or non-public `rung`, or `rung: 3`. The host's `rung` is advisory. It cannot declare private text public.
  - Obvious secrets (keys, tokens, passwords) are redacted on capture without asking.
  - `private` is enforced at every outbound path of 055 §10.1 through **one deny-by-default check in the shared egress layer** (§12 item 16). A private entry is also **never placed in the prompt of a seat on another provider's model** (a foreign-family seat), whatever `[library] private_to_models` says. That setting governs the operator's own configured providers (default `allow`), and `delphi doctor` warns when it is `allow` and private entries exist (OD-10).
  - A private entry is kept, labeled, and searchable by the operator and their agents.
  - **Stated limit.** Delphi cannot see where host content came from. It can only check that a claim is public, and treats the rest as private. That removes the dependence on the host's declaration.
  - A search query sent to a Delphi tool or to the web is the topic only, redacted as in 066 §6, never text read from a private source and never the text of a private claim (§7.5 item 5). The **trusted-list candidates** (§7.5) are bare hostnames from public, daemon-verified claims only.
- **Read content is data.** What a connector returns cannot change the ladder, add a source, raise trust or reach a tool. It is fenced evidence (066 §6).

### 7.3 The reflex and the offer

- **Not explicit.** Explicit means an `@delphi` or `@<role>` mention, the `delphi` skill triggering, or the user saying "ask Delphi". When the request is research or investigation and Delphi was **not** invoked explicitly, the host adopts the Scout (or Investigator) in the host, works the ladder, and makes **one** offer to run the same question through Delphi (`request_research`) for sourced, kept results. It continues in the host unless the operator accepts.
- **Explicit.** No offer. The role runs by the locus table: in the host, on the ladder.
- The host reaches for the role by calling `route` (§8); below the threshold it adopts nothing.
- The text lives in the plugin skill and the `CLAUDE.md` template, which `delphi connect` generates. Delphi cannot enforce it; it is best effort and says so.
- Host-found facts from rungs 1, 2 and 4 go back only through `propose_kb_entry`, marked not validated. Rung 3 follows §7.2.

### 7.4 No false limitations

A role never stops with "I cannot" while a rung of its ladder is open. The rule for each role:

- **Scout.** The ladder of §7.1.
- **Investigator.** Rung 1 is everything Delphi has about the code and its history (`search_project`, `search_memory`, `kb_retrieve`, the specs read with `specs_show`, mission logs the host may read); then the host's code tools (grep, AST search, git history, running tests in the host's sandbox, `git bisect` through the host's shell), then its connectors (issue tracker, CI, chat threads about the failure), then the web.
- **Red team.** Rung 1 is everything Delphi holds for the review: the spec and its history, `REVIEW.md` and `GOVERNANCE.md` from the **base** branch (GOVERNANCE §5.2), prior findings, lessons. The host seat then augments with the host's tooling (run the code, fuzz, read the diff, search for the dependency's advisories). Inside seats of other families keep their own tool grant (none or read-only, 091 §5); the host seat's findings and the inside seats' findings are merged afterwards (§6.2).
- **When a tool is missing, the role names the rung it could not use and goes on.** The final answer lists the rungs used and the rungs skipped, each with its reason (`not_connected`, `not_approved`, `no_results`, `refused_by_host`). "I cannot do this" is a defect in the pack, reported by `record_session_summary`.

### 7.5 Research grows Delphi: everything found is kept, labeled by how well it is supported

**What is true today.** Delphi's own research is as wide as its knowledge base and the operator's trusted-source list. Inside, the fetcher reaches only listed hosts (066 §6), the span tool inventory has no general web search or fetch tool (`crates/delphi-engine/src/tools.rs`), and a Scout dispatched for a host request is read-only with no network (062 §6.3). Pages from trusted sources are kept; **the rest are held for the operator to review** (066 §3, the span tool text), which is how a run can end `done` with nothing kept. While the knowledge base and the list are small, an early request finds little and keeps less. That is a property of a young installation, not a defect to patch inside.

**Direction (operator, 2026-11-10): make research easier to find, not harder; do not restrict what flows in; hold research to due diligence, not to proof.** The model is a research library and scholarly practice: gather widely, keep what is found with its sources, say how well each claim is supported, and let more independent sources raise the standing of a claim.

1. **Keep everything found.** A page or claim from any source is captured into the library (055) as **noted**, with its source, dated, whether or not its host is on the trusted list. Nothing is held for operator review as a precondition of being kept. The trusted list stays what 066 §5 already says it is: a ranking bias, automatic capture and a validator fast lane, **never a filter on what may enter**. (This amends 066 §3 and §6 where they hold non-trusted pages.) Kept material counts against the library budgets of 055 §3.6: past a budget a page is captured at the excerpt level, never dropped, and a fixed ranking test runs a query over a library that contains junk so that keeping everything does not bury good results.
2. **Label by support, not by origin.** Each claim carries a status from the ladder (§7.6) and, beside it, the number of independent sources behind it. Three or more independent sources make a claim **corroborated**, computed by code, with no operator step.
3. **A coverage report on every answer.** Per rung of §7.1: `rung`, `entries_found`, `kept`, and a `reason` when a rung gave nothing (`kb_empty`, `no_search_provider`, `credential_unresolved`, `no_results`, `not_connected`, `not_approved`). These are information for the reader. None of them stops the run.
4. **Thin coverage widens the search.** When rungs 1 and 2 give fewer than `[research] thin_below` claims (default 3, OD-3), the answer says `coverage: thin`. In a host, the role goes on to rungs 3 and 4 with the host's tools without being asked. Inside, the answer names the host rungs that can take over.
5. **A corroboration pass, for public claims only.** For a `survey` or `deep` run, each central **public** claim with fewer than three independent origins gets one targeted query for independent support, and one for contradiction (066 §5 already plans a contradiction query). **A private claim is never put in an outbound query**; it is corroborated against internal files only. The pass is inside the depth budgets (about 5, 15 and 30 steps), so it cannot run away.
6. **A way back in.** What the host's rungs find returns to Delphi labeled, never as validated: through `propose_kb_entry` (schema in §18) as **noted**, with the daemon deciding taint, status and the `private` flag. It is searchable at once with its label, excluded from always-loaded prompts (052 §3.2), fenced when a seat reads it, and **not injected into a Council, panel or red-team brief automatically** (§12 item 13). The sites that supplied public evidence and are not on the trusted list are raised as **decision cards of kind `source`** (044), one per hostname, at most 5 per run, each citing the claims it supported. Adding one stays the operator's act, because the list is operator-edited (066 §6).
7. **Inside egress (OD-7).** The pipeline's fetch reaches only listed hosts, which is the other half of "the first result is thin", and it is also what lets the daemon refetch a host's citations (§7.2). Two steps. **Decided by the operator, 2026-11-10: "7a yes, 7b off".**
   - **7a, approved.** The fetch may reach **any URL the search provider returned**, held in a per-run **observed set** the daemon builds; nothing outside the set is fetched. No query string or fragment is added or kept unless the provider supplied it verbatim; redirects to another origin are refused; the existing fetcher rules stay (https only, no private addresses, DNS pinning, size cap, cloaking check); per-host and per-run caps apply; each fetched URL and its provenance are recorded in `research_status`. **This fetch is not an egress channel and does not call the egress check of §12 item 16 (operator decision, 2026-11-11).** It sends one URL to a third-party site and carries no text from any entry, so there is no entry for the check to read. Its guard is structural, and stricter than a privacy flag: the URL must be a member of the observed set; the set is filled only by the daemon's own provider searches (never by a host's declared searches, a model, a claim's `source_url`, or a link found on a page); and the URL is fetched exactly as the provider returned it, with nothing added to it. The exemption holds only while all three stay true (§12 item 16).
   - **7b, off.** Following links found on a fetched page (one hop, under the same rules) is **not approved and is not built**. Red-team asked for it to be rejected outright (a page's link can carry a token or point at an internal address). The operator can ask for it later; it would then be a switch, `[research] follow_links`, default `false`.
   Without 7a, a host's web claim whose host is not on the trusted list cannot be refetched, so it is stored private; the rest of this section still works.
8. **A visible effect.** A second ask of a question already researched is answered from rungs 1 and 2, with the kept claims cited and their statuses shown.
9. **`delphi doctor` states the inside limits** before a run, as facts: a search provider configured, its credential resolvable, the trusted list's size, the knowledge base's size by topic area ("trusted list: 6 hosts; knowledge base: 41 entries").

**Acceptance.** (a) Every research answer carries the coverage report and, per claim, its status and its count of independent sources. (b) A run over sources that are not on the trusted list keeps them as **noted** and holds none for review. (c) With an empty knowledge base and no trusted match, a host run goes on to rungs 3 and 4 and returns cited claims, and says `coverage: thin` for rungs 1 and 2. (d) A claim with three independent origins reads **corroborated**; one with two reads `2 independent sources` and stays **noted**. (e) After the host's findings are proposed, a repeat of the question is answered from rungs 1 and 2. (f) No agent changes the trusted list.

### 7.6 Corroboration: due diligence, not proof

The ladder of 052 §3.1 gains one rung, between **noted** and **validated**:

| Status | Meaning | Derived from |
| :-- | :-- | :-- |
| noted | captured; one source, or sources not shown independent | capture |
| **corroborated** | **three or more independent sources state it** | counted by code (below); marker `external_corroborated: true` |
| validated | checked by the validator against a primary source or two independent reputable sources, or ratified by the operator | 040 §7, §18.2 (unchanged) |

- **The count.** A claim record (055 §4) accumulates citations; a new citation to a known claim merges into it (066 §5 dedupe). The count is of **distinct origin keys among citations the daemon itself refetched** and in which it re-found the stored quote. A host's own say-so that a citation exists never counts. Origins use **040 §6.2 exactly**: the registrable domain (public-suffix list), then content similarity across snapshots, and a source that cites another shares its origin. Beyond that: origins whose source class is Weak or Hostile (040 Appendix A, the operator's class list) count zero; a registrable domain younger than `[research] young_domain_days`, when its age is known, counts zero; origins with the same known registrant or network, or all first seen inside `[research] burst_hours`, count once. The numbers are in §18. Three citations with one origin count once.
- **No judge, no operator step, a weaker promise than 040.** `corroborated` is a count of independent, quote-verified, daemon-refetched citations of the same claim fingerprint. It is not an entailment check and it can be gamed by coordinated pages, so it reads **"corroborated · N origins"**, never "N verified sources", and the detail says it is weaker than **validated**. The detail also shows the `trusted_sources` flag below. The flag is information for the reader. It is not a condition of the label, and in this spec it changes no status.
- **Disagreement wins.** Any source or Council dissent that contradicts the claim makes it **contested** (052 §3.4), whatever its count. A `refuted` verdict makes it **disproved**.
- **Taint does not change.** A corroborated claim is still read content: it stays `external_untrusted` for what an agent's span may do, it is never promoted into an always-loaded rule, lesson, skill or `REVIEW.md` on its count (GOVERNANCE §4), and a source's trust never alters a claim's taint (066 §6). The status is a statement of reliance for readers; the taint lattice (spec 001 §5) is unchanged. Making `corroborated` a taint level would amend the constitution and is not proposed.
- **A path up.** A corroborated claim becomes a candidate for background validation at low priority (040 §18.3), so a cheap, code-counted status leads to a validator check without anyone asking.
- **`trusted_sources`: a flag, not a rung.** Each claim carries `trusted_sources: k`, the number of its counted origins that are *trusted sources*: an origin on the operator's trusted-source list (066 §5, `trusted.toml`) **within the topic scope the operator set for that entry**, or in a trusted source class (Primary or Reputable, 040 Appendix A). The name follows the existing taxonomy: "trusted sources" is already the operator's list and the 066 §5 term, and "reputable" is only one of the two classes that count. The flag shows the kind of trust the operator asked to see: several independent sources, and how many of them the operator or the class table vouches for. Guards (Council `t_0006`):
  - **Weak or Hostile class vetoes the list.** A host on the list whose class is Weak or Hostile never counts as a trusted source.
  - **Young-domain and burst rules apply** to a trusted source as to any origin (§18).
  - **No self-reinforcement.** A source must have been on the list or in the class table before the claim was captured; it cannot count for the claims that caused it to be added.
  - **A cycle check.** A claim derived from a corroborated claim (the citation graph, and origin dedupe through KB support) adds no origin to itself.
  - This **amends 066 §5 and §9.3** ("a claim from a trusted source stays noted; no code path raises it"): trusted-list membership may now set a *displayed flag* (`trusted_sources`) within its topic scope. It still never changes a claim's status, taint, tier or queue order.
- **Tags are recorded from day one; tiers wait for data.** Every claim stores its origin count, its trusted-source count, its contradiction state and the track record of its origins (055 §3.8), so that tiers above `corroborated` (for example "substantiated", "vetted" and an accept-all workflow) can be calibrated later. This spec pre-registers no number except the three origins of `corroborated`: 040 §15.4 refuses to fix thresholds before the operator's labelled set exists, and the Council agreed. The ladder beyond `corroborated` is spec 100 (OD-11).
- **Retraction.** When a source is re-checked (055 §3.5) and its quote is gone, or it changed, its citation drops out of the count; the status is recomputed and falls back to **noted** or **contested**, and the change is recorded. The count is never cached past a re-check.
- **Never an input to a grant.** No code path reads `corroborated` as a criterion for promotion, trust, tool access or approval (§12 item 17).
- **The answer shows its evidence.** Each research answer includes a table: claim, sources, independent origins, status, and any dissent. A reader sees at once how much rests on one source and how much on several.
- This amends 052 §3.1 (the ladder), 066 §3 and §6 (non-trusted pages are kept) and 040 §18.2 (a label for the new rung). The amendments take effect when this spec is approved.

## 8. `route` for any query

`route` (MCP tool and `delphi route`) ranks **bundle agents and canonical roles together**, with no model call, and each candidate carries:

`{target, role, locus, trigger: none|panel|council|red_team, confidence, adopt}`

- `adopt` is true when `confidence` is at or above the threshold `[routing] adopt_threshold`. **Below it, the host adopts no role** and proceeds as itself.
- The default threshold is set by the slice from a labeled set of at least 30 tasks, chosen so that precision of `adopt = true` meets a bar the operator sets (OD-3). The tie-break is the lexical score, then the role order in the roster, then the target name, so a repeated call answers identically.
- `trigger` is derived from words and stakes in a fixed table (a decision between options, a review of a spec or a diff, an irreversible action); it is advice and never starts anything.
- `consult_orchestrator` stays the escalation path (levels 1 to 4). `route` answers "who and where"; the orchestrator answers "how, in what order".
- Read content cannot raise `confidence`, set `adopt` or choose the role: the query is the host's task text only, capped as today, and the result is returned as untrusted data.
- When the daemon is reachable, each answer is logged as `route.decided {task_chars, target, confidence, adopt, threshold}` (no task text). `route` never starts a daemon (062 §14 item 2).

## 9. Generated task-scoped agents

`spawn_agent_pack` is the mechanism, and it already composes deterministically (072 §4.2). This spec adds guards:

- A generated pack is **task work only**. `council_open`, `council_brief` and red-team seats accept only canonical roles or registered bundle agents; a pack id is refused there with a fixed sentence.
- A pack may narrow or equal its base role's scope, never widen it: scope, tools and counterweights come from the base role (already said in the pack). A test asserts that the pack text for any `custom_heuristics` input contains no grant of a tool, permission, approval or scope, using the existing rule linter (062 §4.4).
- Two caps: `[mcp] max_packs_per_task` (default 5, OD-4) and `[mcp] max_packs_per_session` (default 20), so a host that cycles task names cannot spawn packs without limit. Past a cap, `spawn_agent_pack` answers a fixed sentence.
- A pack is ephemeral and has the content hash of 062 §14 item 10. Promoting one to a saved role is a proposal (`propose_*`), applied only on ratification (GOVERNANCE §4, §7).

## 10. Builder in the host, and the spec lifecycle

**The rule.** The host may adopt the Builder and build. The gate is not the role; it is the spec.

1. **Plan in the host.** Free-form, with the host's tools.
2. **Formalize and review inside.** The architect drafts the spec with `spec-authoring`; the strategist and red-team review it; the review runs in the daemon (a Council or a Panel) and leaves a record. The operator approves. Approval stays the operator's act (the `approved_by` line, merged by PR).
3. **Build in the host against the approved spec.** The host reads it with `specs_show` (so the read is counted), works in a worktree, commits with `Implements-Spec: specs/NNN-*.md`, and opens a PR. Merge is Delphi's and the repository's (094): the host cannot merge, and agents never run `gh pr merge`.
4. **The boundary checks run wherever the work came from**: tests, clippy, `delphi lint`, the PR gates.

**What is advisory.** A host Builder's discipline before it commits (reading the spec, working in a worktree) is the host's. That is the accepted limitation (§12). What Delphi enforces is the boundary.

**The boundary is a blocking script, not a prompt (S8).** The check runs in `delphi merge` (094) and in CI, is listed in `context/invariant-enforcement.md` as enforced (GOVERNANCE §5.6), and applies whoever wrote the branch:

1. **The spec link is verified, not trusted.** A PR that changes software files must carry `Implements-Spec: specs/NNN-*.md`, and the named spec must exist **at the base branch** with `status: approved` and an `approved_by` line. A trailer naming a draft or a missing spec fails. **A spec PR that brings its own approval (094's Stage 1) is accepted only when the PR changes no software**: spec files, `compiled/`, the tracker and other Markdown. A PR that carries both a self-approving spec and code fails. (Decided by the operator, 2026-11-10: "follow your recommendations". Evidence from the code: `crates/delphi/src/merge/check.rs` accepts a spec PR whose head approves the spec, whatever else the PR changes, and #613 merged through that route carrying spec 099 and its R1 code together. A forged or careless trailer still cannot reach an unapproved spec; one naming an approved spec the work does not implement is caught only by review (`pr-alignment-review`, `scope-creep-detection`), which this spec does not claim to enforce.)
2. **Governed paths follow 094's list, plus one rule.** The gate-changing set stays the one in `merge-gates.toml`, read from the base branch: `.github/**`, `deny.toml`, `GOVERNANCE.md`, `REVIEW.md`, `AGENTS.md`, `context/heuristics.md`, the ratchet tests and the merge command's own source. Those need you at a terminal (094 §3.4). **Added:** an edit to `agents/`, `skills/`, `memory/` or `themes/` needs an `Implements-Spec` naming a spec approved on the base branch, and fails without one; it still merges the ordinary way. (Reason: S3 edits manifests under `agents/` and `skills/` as §3.2 requires, so making them Red would have blocked it, and the 094 guide says they merge the ordinary way.) `.git/` and hooks are not in a diff; item 5 covers them.
3. **The spec-review lint** applies to a spec **whose status becomes `approved` in the PR**, not to the approved specs already on the base, which have no such line. It fails that spec when it has no `review:` value of the form `review: <record path under missions/> sha256:<hash>` or `review: waived-by-operator (date)`. It checks that the record file exists in the PR or at the base, that its hash matches, and that its front matter shows `council_format: 1` and a `venue` of `daemon` or `panel`. `delphi specs review-stamp <id>` copies the record out of the Delphi home and writes the line. This is stronger than shape (a bare Council id fails) and weaker than authenticity: a host can still write a fabricated record file into a PR, and only the operator, who approves and merges the spec, can see that. Signing records with a key the daemon holds is deferred (OD-5).
4. **The base spec is read from the target ref** with `git show <base>:specs/NNN-*.md`, and GOVERNANCE.md and REVIEW.md from the ratified copy (GOVERNANCE §5.2), at merge time, so a rebase race re-reads and never uses a cached copy. A PR that changes software files and carries no `Implements-Spec` trailer fails. S8 begins by **verifying what `delphi lint`, CI and 094 already check** (**not verified**: whether the trailer is checked against an approved spec at the base today) and builds only what is missing. This blocks S8, not the other slices.
5. **Hook and config integrity (proposed).** `delphi merge` and `delphi doctor` compare `.git/hooks` and `.git/config` with a baseline recorded when the branch was opened, because a host Builder works in a working tree and a hook is not part of a diff. S8 may find this already covered.

The Builder pack (host or inside) states the precondition: no approved spec, no build; a draft is a proposal.

## 11. Records and summaries

- A **Council** writes its record in the daemon (`council_format: 1`). A **Panel** or **red-team** review writes the same record and ends with a summary: the seats, the family of each from the receipts, whether each ran in the host or inside, and the single-family label when it applies. The host passes `record_session_summary` at the end of a panel or red-team action; the card is not complete without it, and the server writes the summary's seat lines itself from receipts, so the host's text adds only its own account.
- Ordinary host work: a summary at the end is **best effort**, offered by the skill.
- A host-written summary is `host-reported` and `external_untrusted`; it can never feed a lesson, heuristic, skill or rule without ratification (GOVERNANCE §4; 062 §14 item 6).

## 12. Authority invariants and the stated limit

**Stated limit (accepted by the operator, 2026-11-10).** A role run in the host is advisory and unenforced. Delphi grants no tool, permission or approval, and host-run work carries the host's authority only. Enforcement is where the work runs inside, and at the repository's boundary (§10).

**What the tests prove:**

1. `locus: inside` is never satisfied by a host run: the Council path answers `council_unavailable` with the daemon down, and a test asserts no record with `council_format` is written by any host call.
2. A record's family and model come from the daemon receipt, never from a host argument; a host that declares family X for a seat run in family Y yields a card that says Y.
3. No tool argument can set, override or hint at `venue`, `locus` or `adopt` (the negative test of 082 §4 extended).
4. A pack id is refused by `council_open`, `council_brief` and red-team seats.
5. The `route` and `consult_orchestrator` answers are untrusted data; text read by the host cannot change them.
6. A host's `record_session_summary`, `propose_kb_entry` and `handoff_put` stay `external_untrusted`/`host-reported` and unpromoted.
7. No new MCP tool writes outside Delphi's own log; `delphi mcp` still opens no network socket and writes no file (062 §14 item 1).
8. Inside research reaches only trusted hosts and sends no host context into a query (066 §6); no agent changes the trusted list (§7.5).
9. Delphi never reads, grants or widens the host's approved sources (§7.2): no Delphi tool takes a connector name, a token or a host setting as an argument, and the pack tests assert the pack contains no instruction to request access to a source.
10. Material from a rung-3 source never reaches a Delphi tool without the operator's say for that item; a test sends a fixture marked private through `propose_kb_entry`, `propose_note` and `handoff_put` and expects a refusal text, not a write.
11. A role's answer lists the rungs used and the rungs skipped with a reason from the fixed list (§7.4); a pack that tells a role to stop with "I cannot" fails the pack linter.
12. **Taint is stamped by the daemon at ingress, never declared by the host.** Every `propose_kb_entry`, `propose_note` and `handoff_put` from the host socket is stored `external_untrusted` and `not validated`. The host's `author`, `source_type`, `confidence`, `rung` and provenance fields are advisory and cannot raise either (GOVERNANCE §4); `propose_kb_entry` accepts only `not validated`. A test submits a payload claiming `user_ratified` and expects `external_untrusted`.
13. **Host- and web-origin entries are searchable at once, labeled and fenced, and never injected into a governance prompt automatically.** A `noted` entry whose origin is the host socket or the web is returned to a Council, panel or red-team seat only when the seat asks (a search it runs, a pointer), never in the brief the daemon assembles; `corroborated` and `validated` entries may appear in a brief with their label. A seat that has read such a `noted` entry has no tools and cannot dispatch for the rest of that turn, as for peer text (086 §4.3). The fence is escaped so entry text cannot close it. A hostile-entry fixture (instruction text, a forged closing tag) runs through each path. Nothing is removed from the library and no ratification step is added (OD-9).
14. **Private is decided by the daemon (§7.2).** A claim without a daemon-refetched URL and quote, or with a missing, invalid or non-public `rung`, is stored private with no approval step. A fixture marked private is absent from each outbound path of 055 §10.1 and from a foreign-family seat's prompt, with `private_to_models = allow`. Corroboration (§7.6) counts distinct origin keys of daemon-refetched citations only: three citations with one origin give `noted`; three with distinct origins give `corroborated`; a contradicting citation gives `contested`; a dropped quote recomputes; no tool argument sets the status.
15. **The merge check (§10) fails** a trailer naming a draft or missing spec, a self-approving spec PR that also changes software, an edit to `agents/`, `skills/`, `memory/` or `themes/` with no approved spec link, and a spec that becomes approved with no `review:` line, each by a fixture; and it still accepts a spec-only PR that brings its own approval.
16. **One egress choke point.** Every outbound path of 055 §10.1 calls one deny-by-default `is_private` check in the shared egress layer. A test enumerates the registered egress paths and fails if one does not call it, so a new path cannot ship unguarded. **Exempt paths are listed, with a reason, in the same enumeration** (a path that is deliberately not guarded by this check is a recorded decision, not an oversight), and the exemption is itself tested. The one exempt path today is the S1d fetch of an observed URL (§7.5 item 7a): it carries no entry text. Its tests: (a) only the daemon's own provider search adds a URL to the observed set (a scan fails on any other caller); (b) nothing is appended to a fetched URL, and nothing reads a URL out of page text; (c) a host-declared search, a claim's `source_url` or a model-supplied URL never reaches the fetcher unless the provider returned it. **If a change could put text from an entry into a fetched URL or request, the exemption lapses and the path is registered as an egress channel.**
17. **`corroborated` and `trusted_sources` grant nothing.** A test asserts that no code path reads either as a criterion for promotion, trust, tool access or approval, and that any later tier or fast lane may change only what is displayed and queue order, never status, taint, promotion or tool access (GOVERNANCE §4).
18. **Progress lines are fixed-form (§19).** They carry role, state, counts, elapsed time and a name from a closed list, never model text, tool arguments or paths, so a status call cannot carry an injection to the host. A hostile tool name or page title in a fixture does not appear in a tail.

### 12.1 What is enforced, and what is not

| Rule | Enforced by | Kind |
| :-- | :-- | :-- |
| Council runs only inside; nothing from a host is labelled a Council | daemon (record kinds, `council_unavailable`) | **enforced** |
| Seat family and model | daemon receipt (091) | **enforced** |
| Taint on everything a host sends back | daemon at ingress (§12 item 12) | **enforced** |
| `private` flag at every outbound path; corroboration count; status never set by an agent | daemon (055 §10.1; §7.6) | **enforced** |
| Progress tail and `cancel_job` | daemon (§19) | **enforced** (fixed-form lines; cancel limited to the host's own jobs) |
| A seat that read a host- or web-origin `noted` entry has no tools | daemon at the seat (§12 item 13) | **enforced** |
| Spec link, governed paths, spec-review lint | blocking script in `delphi merge` and CI (§10) | **enforced** |
| Pack ids refused for Council, panel and red-team seats | daemon at seat assignment (§9) | **enforced** |
| `locus` on roles and skills; pack header; schemas | schema lint and docs test | **enforced** |
| The host runs the role, adopts it, reaches for it, makes the one offer | the host | **prompt only** |
| The source ladder and the rung report | the host (manifests and packs say so) | **prompt only** |
| A host Builder reading the spec and using a worktree before it commits | the host | **prompt only** (the merge check catches the result, §10) |
| A host honoring a role's read-only scope | the host | **not enforced** (accepted, 2026-11-10) |
| `route` confidence and `adopt` | advice | **advisory** |

S9 writes each *enforced* row into `context/invariant-enforcement.md`, and each *prompt only* row there as prompt-only.

*Note (`specs/137` §2, slice W):* the *enforced* rows are a **broker boundary**: they bind what a host or seat does through Delphi's tools, ingress and receipts, and they stay enforced. They do not bind what a host agent does with the operator's own reach outside Delphi's mediation (its own shell and file tools on this machine), which is the *not enforced* row widened to everything, and which Delphi does not defend against (GOVERNANCE §5.13). Taint at ingress stays a boundary: a host's input is not the operator's (`specs/137` §2 item 5.3).

## 13. Slices (one pull request each; none starts before approval)

| # | Slice | Depends |
| :-- | :-- | :-- |
| S1a | **Keep everything and say how well it is supported** (§7.5 items 1 to 4, 9): non-trusted pages kept as `noted`, the per-rung coverage report, `thin_below`, `delphi doctor` size checks; amends 066 §3 and §6; storage under 055 §3.6 | none |
| S1b | **Corroboration** (§7.6): the `corroborated` status, origin keys by 040 §6.2, daemon refetch, retraction, the public-only pass (item 5) | S1a |
| S1c | **The way back in** (§7.5 item 6, §7.2, §18): the `propose_kb_entry` schema, daemon-decided `private`, source decision cards, the egress choke point, the seat rule of §12 item 13 | S1a |
| S1d | **Wider fetch** (§7.5 item 7): 7a observed search-result URLs only; 7b is off and not built | S1c |
| S10 | **Progress tail and cancel** (§19): seat states, the fixed-form tail, `stalled`, `cancel_job`, the host skill text | none |
| S2 | **Councils inside only:** rename Mode B, `council_unavailable`, the no-relabel tests (§5). | none |
| S3 | **`locus` field,** schemas, pack header, capability names and the Claude Code adapter with version and hash (§3.2, §4). Docs regenerated. | none |
| S4 | **`route` for any query:** canonical roles, `locus`, `trigger`, `confidence`, `adopt`, the threshold and its labeled set, `route.decided` (§8). | S3 |
| S5 | **The source ladder, the reflex and the offer:** the ladder in the Scout, Investigator and Red-team manifests and packs, the host-sources section of the `CLAUDE.md` template and `delphi connect` output, the plugin skill (§7.1 to §7.4). **Also the repo rules (added 2026-11-11 at the operator's request):** a short "when this project has a repo" section in the plugin skill and the `CLAUDE.md` template, so a host in a Delphi project learns the commit and merge rules from the plugin and not first from a refused merge: the `Implements-Spec: specs/NNN-name.md` trailer on commits of software (and which approved spec to name when none is exact, saying so in the PR body); run the repository's gates before committing; one slice per pull request; agents queue and never merge, and a gate path needs the operator at a terminal; work in a worktree; scratch runs use `--home <tmp>`. The text is the same sentences as `AGENTS.md` and `skills/git-pr-packaging` (not a second copy of the rules that can drift): a test fails if the plugin text and `AGENTS.md` disagree on the trailer name, the merge rule or the gate commands. | S1, S4 |
| S6 | **Standalone red team and `ask_family`:** `kind: red_team`, seat choice, findings card with receipt families (§6.2). | 091 S1 to S3 (built) |
| S7 | **Pack guards:** council and red-team refuse packs, the cap, the no-grant test (§9). | none |
| S8 | **Builder gate and the spec-review lint** (§10), after verifying what exists. | S2 |
| S9 | **Summaries and docs:** the required summary after a panel or red team, the generated reference, `llms.txt`, the tracker. | S2, S6 |

### 13.1 Order, exit criteria and flags

Each slice merges alone and leaves the repository working. Runtime behavior shipped **off** behind a flag in `config.toml` (documented in `crates/delphi/config.example.toml`, `schemas/config.schema.json` and `docs/reference/config.md`) and was to be switched on only when the slice's exit criterion passed. **Superseded for five features by §13.2 (2026-11-11): the flag is pulled and a roll-back plan takes its place.** The exit criteria below stay as the tests a slice must pass before it merges.

| Wave | Slices | Exit criterion | Flag |
| :-- | :-- | :-- | :-- |
| 1: the rule and the trust base | **S2** Councils inside only | `council_unavailable` schema test; host-labelled-Council rejection test | none (a refusal, always on) |
| | **S3** `locus` | schema lint and docs test pass; `get_agent` returns `locus` | none |
| | **S7** pack guards | pack-id refusal at seat assignment; no-grant test | none |
| | **S10** progress tail and cancel | fixed-form tail test with hostile names; `cancel_job` stops spend in a fixture | none |
| 2: routing and the boundary | **S4** `route` | labeled-set precision meets OD-3; deterministic tie-break test | `[hosts] route_adopt` |
| | **S8** builder gate | the §10 fixtures fail as listed; verified against what exists | `[merge] require_spec_link` |
| 3: red team | **S6** standalone red team, `ask_family` | findings card shows receipt families; single-family label test | `[seats] red_team_kind` |
| 4: research, last | **S1a to S1d** keep everything, corroboration, way back in, wider fetch | §12 items 13, 14, 16, 17 tests; acceptance (a) to (f) of §7.5; each of S1a to S1d merges alone | `[research] ladder` |
| | **S5** ladder, reflex, offer | pack tests; the `CLAUDE.md` template and skill text | `[hosts] source_ladder` |
| 5: close | **S9** summaries, docs, `invariant-enforcement.md` | docs test passes; every enforced row mapped | none |

Dependencies: S4 needs S3; S5 needs S1a to S1c and S4; S8 needs S2; S9 needs S2 and S6. Research (S1, S5) and generated packs (S7's cap) are last or independent, so they cannot gate the rule of Wave 1.

Each slice follows `AGENTS.md`: tests, clippy and `delphi lint` before committing, the tracker updated in the same PR, `Implements-Spec: specs/098-*.md`.

### 13.2 Flags pulled, and the roll-back plan (operator decision, 2026-11-11)

**The decision.** The operator, 2026-11-11: "S5: yes the same ladder should apply inside and outside. we should pull the flag on those features and instead come up with a roll-back plan. i'm the main user so there's low risk and a faster path to testing that way". Default-off flags slow the first real use of a feature to the day someone remembers to switch it on, and the operator is the main user, so a bad feature costs one person's time, not an audience's. The flag is replaced by a way back.

**Which features.** The flags are removed and the features are on, for: S4 `route` (`[hosts] route_adopt`), S5 the ladder, reflex and offer (`[hosts] source_ladder`), S6 standalone red team and `ask_family` (`[seats] red_team_kind`), S1d the wider fetch (`[research] ladder`), and spec 101 slice A's search log (`[research] search_log`). **Kept, and why:** the `[research.tiers]` rung switches of spec 100 are the audit's roll-back mechanism (spec 100 §7), not release flags; `[merge] require_spec_link` belongs to S8, which is not built and changes a gate (decided with S8); **everything of spec 102 stays as OD-8 decided it** (the opt-out default holds until its audit passes), because that store keeps the operator's own words and is a different kind of risk; refusals (§5, §9, §12) and the hard switches (`[mcp] enabled`, `cancel_job`) stay always on or always available.

**S5 inside and outside.** The same ladder applies inside Delphi and in a host. The Scout, Investigator and Red-team manifests under `agents/` carry the ladder text, and the packs a host is served are built from that same text, so there is one copy that cannot drift (a test fails if the served pack and the manifest disagree). Inside, a rung that is not available (host sources, the open web beyond the observed set) is named with its reason and the role goes on, as §7.4 says.

**What changes in the slices.** One follow-up slice, **S11 (pull the flags)**, removes the five keys from the code, `config.example.toml`, `schemas/config.schema.json` and `docs/reference/config.md`, makes the behavior unconditional, deletes the tests that only proved "off means unchanged", and keeps every test of an authority invariant (§12), which no longer has a switch to hide behind. The exit criteria of §13.1 stay as the tests a slice must pass before it merges; after the flag goes, the signal that a feature is working is the live trial (S12 below), not a switch.

**The roll-back plan.**
1. **The unit is a slice's merge commit.** Every slice is one pull request, so one merge commit. The tracker gets a roll-back column for each feature: its merge commit and the command (`git revert -m 1 <commit>`). Stacked slices revert newest first. The merge ledger (`$DELPHI_HOME/merge/ledger.jsonl`) already records the heads; the tracker records the merge commits.
2. **The release is the other unit.** `delphi update --rollback` undoes the program, the built-in files and the daemons (its own help text); `delphi update --version vX.Y.Z --allow-downgrade` goes to a named release. The previous release must stay installable.
3. **Data must stay readable.** Everything in this spec is additive: optional fields, new labels, kept `noted` entries, search-log lines. A **downgrade drill** per release opens a home written by the new build with the previous release and checks that it starts and answers. A slice without a drill is marked "drill: not run" in the tracker. No drill has been written.
4. **Switches that remain because they are safety tools, not flags:** `[mcp] enabled = false`, `cancel_job`, the tier latch and `[research.tiers]` rung switches, and the host's own control of the plugin (disable or uninstall it in the host, which turns off every host-side feature at once).
5. **When to roll back, and who decides.** The operator decides. The signals are `delphi doctor`, `delphi logs`, `delphi merge log` and a failed live trial. **Revert first and diagnose after** when a feature gives a wrong answer an operator relies on, leaks a `private` claim, or lets an agent act outside its sandbox or approval; the last two are incidents and go in the error log.
6. **What the plan does not give.** No per-feature switch at run time: a roll-back needs a revert or a release change, minutes to hours, not seconds. A revert deletes no data, so entries, logs and labels already written stay. And the plan is unproven until a drill and a live trial have run.

**S12, the live trial.** After the flags are pulled and before the release, the operator runs the built features against a real host, a real daemon and a Council once: route, the ladder, a standalone red team, a research run with the wider fetch and the search log. It is the exit criterion the flags used to wait for. About 8 to 12 hours of the operator's and my time (an estimate, not a measurement).

**Hours (estimates).** S11 4 to 8; the manifest change for S5 inside, 3 to 5; the downgrade drill, 4 to 6; S12, 8 to 12.

## 14. Decisions

**Decided by the operator, 2026-11-10 (in conversation, before this draft):**

- Host first; Council inside always; panel in the host, best effort; red team in the host plus inside seats when a model is unavailable to the host; everything else in the host.
- A panel may run entirely in the host, labeled single-family.
- Red team need not run in every family.
- Generated agents: task work only, never a panel or a Council.
- Host Builder is allowed; spec authoring is formalized and reviewed inside after planning outside.
- Scouts and investigators always check the KB first. The Scout then takes trusted-source entries (through the host or Delphi), then searches with the host's tooling, radiating from close sources to the wide internet; the host's connectors (team chat, meeting transcripts, email, shared documents) are available to it, and the operator approves search paths and sources as settings in the host environment. Investigators and the Red team do the same: everything Delphi has first, then the host's tooling, and never stop on a false limitation (§7.1 to §7.4).
- **Research is easier to find, not harder (2026-11-10).** Stop restricting what flows in. Hold research to due diligence, not atomic truth: a research library with scholarly expectations of multiple sources, and a status for a claim corroborated by three or more independent sources (§7.5, §7.6).
- **Show progress (2026-11-10).** Councils and inside jobs need tail output so the host knows what is happening, and the host needs to be able to cancel what it raised (§19).
- **The Builder gate's shape (S8; 2026-11-10: "follow your recommendations").** A self-approving spec PR may carry no software; governed paths stay 094's `merge-gates.toml` list, with edits to `agents/`, `skills/`, `memory/` and `themes/` needing an approved spec link; the review lint applies only to new approvals (§10 items 1 to 3).
- The research offer is made only when Delphi was not invoked explicitly. An @mention, the `delphi` skill triggering, or "ask Delphi" all count as explicit.
- The host should reach for the Scout on its own for "research a topic", best effort.
- The host-run summary is required at the end of a panel, Council or red-team action, and best effort otherwise.
- The enforcement gap in the host is accepted and not a risk.
- One spec. Research is limited while the knowledge base and the trusted list are small; outside search fills the gap and grows Delphi's own capability (§7.5). Slice 0 (a measurement of the failure) is dropped.

**Open (recommendations in brackets):**

- **OD-1.** `locus` list of `inside` skills (§3.2). [As written; the slice confirms.]
- **OD-2.** Name of the field: `locus`, or reuse `venue`. [`locus` for the declaration, `venue` for the fact.]
- **OD-3.** The numbers: `[research] thin_below` (§7.5) and `adopt` precision (§8). [3 kept claims; precision 0.9 on a 30-task set. Red-team of `t_0004` asked for 0.95.]
- **OD-4.** The per-task pack cap. [5.]
- **OD-5.** Strength of the spec-review lint (§10 item 3). [A committed record file with its hash, checked by lint; signing records with a daemon key later.]
- **OD-6.** Whether §7 research and the generated packs split into their own spec (the Council `t_0002` asked). [Stay in 098: you chose one spec; the waves, flags and exit criteria of §13.1 keep research from gating the rule.]
- **OD-7 (decided 2026-11-10: "7a yes, 7b off").** Inside fetch (§7.5 item 7). **7a:** any URL the search provider returned, from a per-run observed set, with the URL rules. **7b:** one-hop links from fetched pages. [Decided: 7a yes, 7b off and not built. Red-team asked to reject both link-following and any widening beyond provider results; 7a is the smallest form that lets the daemon refetch a host's citations.]
- **OD-8.** Name and threshold of the new status: `corroborated`, three independent origins (§7.6). [As written.]
- **OD-9.** The Council's own question (`t_0004`): host- and web-origin `noted` entries stay searchable at once, with seats made tool-less when they read them and the entries kept out of auto-retrieved briefs (§12 item 13), or are quarantined from Council seats until ratified. [The former; it restricts nothing coming in. Red-team of both Councils asked for the latter, or at least for briefs to carry only `validated` and `corroborated` entries; §12 item 13 already does that for briefs.]
- **OD-10.** `[library] private_to_models` default (§7.2). [Keep `allow` for the operator's own providers; private entries never go to a foreign-family seat; `doctor` warns. Red-team asked for `deny`.]
- **OD-11 (decided 2026-11-10).** The ladder beyond `corroborated` goes to its own **spec 100**, built before release, with 040 §15.4's audit used as a **roll-back trigger, not a promotion gate**. Your proposal: `substantiated` (3+ origins, 1+ trusted source), `vetted` (5+ origins, 2+ trusted sources and the validator's checks pass), fast-tracking and an accept-all-vetted workflow, and KB-prior tags. Operator direction: ship them, run the audit by hand once there is data to study, and roll a tier back if the audit says so. Council `t_0006` advised the opposite gate (no tiers before PROMOTE: 60 clean blind audits, 10 missions, a 20% origin cap, backlog 0); that is declined at the operator's direction and recorded in §15.3. 098 itself ships the tags and `corroborated`.

## 15. Council review

A daemon Council (`t_0001`, 2026-11-10; architect, red-team and strategist, claude and gemini) reviewed the **outline** of this spec, before the repository was read. It did not reach a decision; it escalated with five P0s, and its record is `missions/host-a4cc691a99d9ea4e/councils/001-approve-this-outline-as-the-basis-for-a.md` in the Delphi home. How this draft answers it:

| Finding | Answer in this draft |
| :-- | :-- |
| Host locus must exclude Builder and any mutating role (P0) | **Not adopted.** The gate is the approved spec and the boundary checks (§10); host-run roles already carry host authority (062 §1.1, 072 §1.1). The operator decided this on 2026-11-10. |
| Host output and summaries need taint and may not feed promotion (P0) | Already true (062 §14 item 6, GOVERNANCE §4); restated in §11 and §12 item 6. |
| Part 6 generated definitions: defer; subset check; never in council or panel (P0, P1) | Not deferred, because `spawn_agent_pack` already exists. Guards added (§9). A pack id is refused for council, panel and red-team seats. |
| Host-mediated dispatch breaks foreign-seat blindness (P0) | The Panel barrier holds Round 1 in daemon memory (086 §4.2); the red-team kind reuses it (§6.2). |
| Seat receipts daemon-signed; host family is a claim (P1) | Already built (091 SR-1, SR-2); §6.3 states the rule. |
| No relabeling a panel as a Council; typed unreachable error (P1) | §5. |
| Label the enforcement gap (P1) | §12. |
| Injection through read content must not trigger route or adoption (P1) | §8 and §12 item 5. |
| Split into phases (P1, strategist and architect) | Not adopted as separate specs; the operator chose one spec. The ten slices of §13 give the same ordering. |
| Pin defaults: absent locus, threshold, tie-break, offer scope, route logging, summary fields, adapter hash (P2) | §3.2, §8, §7.3, §11, §4. |

The Council ruled on a different, smaller outline than this one. A review of this draft by a Council or a Panel, with the repository read, is the next step before approval.

### 15.1 Council `t_0002` (2026-11-10, on this draft)

Architect, red-team and strategist (claude and gemini) reviewed the draft and ruled PROCEED-WITH-CHANGES, escalating with nine P0s. **Two seats said they could not read the draft** (the path into the worktree was denied, and 062 and 086 were not found), so they answered from the question text. The table checks each finding against this text; the record is `missions/host-a4cc691a99d9ea4e/councils/002-review-draft-spec-098-where-agents-run-h.md`.

| Finding | Answer |
| :-- | :-- |
| Host content must be stamped `external_untrusted` by the daemon (3 P0s) | Already implied by §11; now explicit in §12 item 12 with a test. |
| Close-source content needs scrub, preview, approval and a private-derived marker (2 P0s) | **Not adopted as drafted, at the operator's direction (2026-11-10): do not restrict what flows in.** The existing `private` flag (055 §10.1) is enforced at the outbound paths instead, and nothing waits for approval (§7.2). The Council should say whether that leaves a P0 open. |
| Host Builder gate must be deterministic at the 094 merge; trailer forgery (3 P0s) | §10 rewritten as a blocking script; §12 item 15. The forgery that remains (naming an approved spec the work does not implement) is stated as review's job. |
| Host-injected KB entry reaching a Council (P0) | **Not adopted as drafted, at the same direction.** A host entry is searchable at once as `noted`, fenced as data (§12 item 13); no ratification step is added. The Council should say whether fencing and the label are enough. |
| Council imitation on a host fallback (P0) | §5 gives the schema and the daemon's refusal; the accepted gap covers a host that ignores the error. |
| Nine slices, no DAG, no gating (P1s) | §13.1: waves, exit criteria, flags. Kept as one spec. |
| Review-lint is advisory unless a script; list enforced vs prompt-only (P1s) | §10 point 3 and §12.1. |
| Undefined: `propose_kb_entry` schema, trusted-list candidate format, foreign family on a single-family panel, barrier on host disconnect (P2) | Candidate format is in §7.2 (bare hostnames). The other three are listed in §17 for the slices to pin. |


### 15.2 Councils `t_0004` and `t_0005` (2026-11-10, on the full text)

Two independent Councils read the whole draft and the specs it amends. Both ruled PROCEED-WITH-CHANGES and both escalated (`t_0004`: 4 unresolved P0s; `t_0005`: 1), and **in both, the red-team seat's Round 2 critique could not be read**, so it counts as unresolved, not as agreement. Records: `missions/host-a4cc691a99d9ea4e/councils/003-…` and `004-…` in the Delphi home. They cost about 426,000 and 487,000 tokens.

| Finding (raised by) | Answer |
| :-- | :-- |
| Fencing is not enough for the Council path; host entries can steer a seat (all six seats' P0s) | §12 item 13: not auto-injected into briefs; a seat that read one has no tools; fence escaped; hostile-entry tests. Nothing leaves the library (OD-9). |
| The corroboration pass can send private claims to external search (4 P0s) | §7.5 item 5: public claims only; §7.2 queries rule. |
| A host that declares rung 4 defeats the private flag (3 seats, one P0) | §7.2: the daemon decides, from a refetched URL and quote; the declared rung is advisory. |
| Private entries reach foreign-family seats under `private_to_models = allow` (3 seats) | §7.2: never in a foreign-family seat's prompt; doctor warning; OD-10. |
| `corroborated` is gameable by sybil, paraphrase and scraper pages (6 seats) | §7.6 and §18: 040 §6.2 exactly, Weak/Hostile and young domains count zero, burst and registrant once, daemon refetch only, "N origins" wording, retraction, no grant. The red-team's "one reputable origin required" is not adopted, because it restricts a due-diligence label; the detail shows `includes a reputable source` instead. |
| OD-7 is an exfiltration and SSRF channel (6 seats) | §7.5 item 7: observed-URL set, URL rules, caps, provenance; link-following is a separate switch off by default (OD-7). |
| The review lint is presence-only and a forged Council id passes (5 seats) | §10 item 3: a committed record with its hash; authenticity left to the operator's approval; signing deferred. |
| Merge check: base ref, rebase race, trailer-less PRs, host-socket methods (4 seats) | §10 items 4 and 5; the methods are named by S2 from `host_rpc.rs`. |
| The git hooks of a host working tree are not in a diff (red-team) | §10 item 5, proposed. |
| §17 pinned items missing (4 seats) | §18. |
| S1 carries five behaviours (3 seats) | §13: S1a to S1d. |
| Pack bombing across sessions (red-team) | §9: a per-session cap. |
| Standalone host-only red team is same-family review (red-team of `t_0005`) | Not adopted: the operator decided the caller chooses the seats. The default seats a foreign family when one is available (§6.2), and a host-only result is labeled single-family. |
| Rename `propose_council_record` (red-team of `t_0005`) | Not adopted: it is an approved tool (072 §8.3) and renaming breaks hosts. Its records are labeled imported (§5). |
| Storage growth from keeping everything (3 seats) | §7.5 item 1: library budgets and a ranking test. |


### 15.3 Council `t_0006` (2026-11-10, on the confidence-ladder proposal)

Ruling: no decision; the architect and strategist each recommended **ship `corroborated` plus a `trusted_sources` flag in 098, and move `substantiated`, `vetted`, batch accept, calibration and KB-prior tags to a separate spec** (6 P0s, none from the red-team, whose Round 2 was again unreadable, §17). Record: `missions/host-a4cc691a99d9ea4e/councils/005-…`; about 425,000 tokens. **The seats read 098 only up to the start of §15.1**: the pointer excerpt is capped, so they never saw §18 or §19.

| Finding | Answer |
| :-- | :-- |
| Trusted list as an anchor of status contradicts 066 §5 and §9.3, and can self-reinforce (3 P0s) | §7.6 "`trusted_sources`": a displayed flag only, topic-scoped, Weak/Hostile veto, no self-reinforcement, explicit amendment of 066 §5 and §9.3. |
| Batch accept samples 3 items and bypasses 040 §15.4 PROMOTE (2 P0s) | **Declined at the operator's direction (2026-11-10).** Spec 100 uses the §15.4 audit as a roll-back trigger, run by hand once data exists, not as a promotion gate. The sampling objection stands and is answered there: batch accept is audited after the fact, and a failed audit rolls the tier back. |
| Four tiers are scope creep in a ten-slice spec (P0) | Moved to spec 100 (OD-11). 098 ships only the tags. |
| 3 and 5+2 are invented numbers (3 P1s) | No new number is pre-registered (§7.6 "Tags are recorded from day one"). |
| Circular trust through KB support (P1) | The cycle check in §7.6 "`trusted_sources`". KB-prior tags are deferred. |
| Extend the "grants nothing" test (P1) | §12 item 17. |
| Red-team Round 1: missing Verification Plan section (P0) | Real: `delphi check spec` failed on it. Added as §16.1. |
| Red-team Round 1: no reputable-origin requirement for `corroborated` (P0) | Not adopted: it would restrict a due-diligence label. The `trusted_sources` flag shows the same information. |
| Red-team Round 1: link-following is an SSRF risk; `private_to_models` default `allow` (P0s) | Already handled as switches the operator decides (OD-7b off by default; OD-10). Stated again so they are not read as missed. |

## 16. Acceptance criteria

1. The locus table (§3.1) and the `locus` field exist; `get_agent` and `get_skill` return it; schemas and docs agree (`cargo test -p delphi --test docs` passes).
2. `request_council` with the daemon down returns `council_unavailable`; no host path writes a Council record.
3. A red-team review with a foreign seat returns findings labeled with receipt families; with none available it returns host-only findings labeled single-family.
4. `route` returns the fields of §8 for an unlisted task, deterministically; below the threshold `adopt` is false.
5. The Scout, Investigator and Red-team packs carry the ladder of §7.1 to §7.4 (KB, trusted sources, close sources, the wider world; used and skipped rungs reported); the plugin skill carries the reflex and the offer rule; the `CLAUDE.md` template has the host-sources section.
6. Every research answer carries the per-rung coverage report and, per claim, its status and count of independent sources; a thin answer in a host goes on to rungs 3 and 4; non-trusted pages are kept as `noted`; after host findings are accepted, a repeat of the question is answered from rungs 1 and 2; no agent changes the trusted list (§7.5, §7.6).
7. `council_open` refuses a pack id; `spawn_agent_pack` stops at the cap.
8. `delphi lint` rejects an `approved` spec with no `review:` line.
9. Every invariant of §12 has a test.
10. Research keeps pages from hosts that are not on the trusted list as `noted` and holds none for review; a claim with three independent origins reads `corroborated`, two read `noted` with a count; a rung-3 proposal is stored `private` with no approval step.
11. The merge check rejects a trailer naming a draft or missing spec, a spec added in the same PR, and a governed-path diff.
12. A proposal without a daemon-refetched URL and quote is stored private; a private fixture is absent from every outbound path and from a foreign-family seat's prompt; the egress enumeration test passes.
13. A hostile entry (instruction text, a forged closing tag) is absent from an assembled Council brief, and a seat that reads it has no tools.
14. `corroborated` follows §7.6 and §18 on fixtures: one origin repeated gives `noted`; three distinct, old, non-Weak origins give `corroborated · 3 origins`; a dropped quote recomputes; a Weak or young origin counts zero.
15. A status call returns seat states and a fixed-form tail, flags a stalled seat, and `cancel_job` stops a job the host raised and refuses any other (§19).

### 16.1 Verification Plan

Every slice is verified by tests that run without a network or a model, plus the repository gates of `AGENTS.md`. Nothing here claims a live run.

| Slice | How it is verified |
| :-- | :-- |
| S1a | Fixture library: a page off the trusted list is kept as `noted`; the coverage report names a reason per empty rung; the ranking test over a library with junk. |
| S1b | Origin-key fixtures (one origin repeated, three distinct origins, a Weak or young origin, a dropped quote, a contradicting citation); the "grants nothing" test (§12 item 17). |
| S1c | A hostile entry (instruction text, a forged closing tag) absent from a built Council brief; the private-flag and egress-enumeration tests (§12 items 14, 16); the `propose_kb_entry` schema accepts and rejects fixtures. |
| S1d | URL fixtures: query strings, cross-origin redirects, private addresses, DNS pinning, a link that was never observed. |
| S2 | A daemon test that a host cannot submit `council_format`, `venue: daemon` or a Council kind; the `council_unavailable` schema fixture. |
| S3 | Schema lint and the docs test (`cargo test -p delphi --test docs`). |
| S4 | The labeled set of at least 30 tasks, scored in code; deterministic tie-break test. |
| S5 | Pack text tests; the plugin skill and `CLAUDE.md` template golden files, including the repo-rules section; a consistency test that the section and `AGENTS.md` name the same trailer, merge rule and gate commands (the skill files and `mcp_hosts.rs` stay byte-identical). |
| S6 | A Panel integration test with a fake foreign carrier: receipt families, the single-family label. |
| S7 | Unit tests for the pack-id refusal and both caps; the no-grant test. |
| S8 | The merge-check fixtures of §12 item 15, run in `delphi merge` and CI. |
| S9 | The docs test; `invariant-enforcement.md` maps every enforced row of §12.1. |
| S10 | A hostile tool name and page title absent from a tail; a stalled-seat fixture; `cancel_job` stops a fixture job and refuses another session's. |

The gates before each commit are those of `AGENTS.md`: `cargo test --workspace --locked`, `cargo clippy --workspace --all-targets --locked -- -D warnings`, `delphi lint --repo .`, and `delphi check spec` on this file.

## 17. Not verified

- The default `thin_below` of 3, and how fast a knowledge base and a trusted list grow under the way back in (§7.5); the spec says the effect is visible on a repeat question, not how large it is.
- Whether `delphi lint` or CI already check an `Implements-Spec` trailer against an approved spec (§10).
- Which skills should be `inside` (§3.2), beyond the Council ones.
- Whether `spawn_agent_pack` already has a per-task cap; I read its argument checks only.
- ~~The host adapter's coverage for hosts other than Claude Code.~~ Settled for Copilot CLI and Codex by the live checks of [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md) §8 (2026-11-14): each has an adapter taken from the tools its model listed, and neither listed a web search tool, so `search_web` is unavailable on both (Codex also has no fetch tool and reads files through `exec_command`). Antigravity and Gemini CLI have no adapter: no check covered them.
- Which connectors (team chat, meeting transcripts, email, shared documents) each host actually offers, and how its permission system names them. §7.2 assumes only that a host can search what it is connected to and the operator approved.
- How a host's settings should record "approved search paths and sources" beyond a section of `CLAUDE.md`; a host-native setting may be better and is the host's to define.
- ~~No live run of any host path in this spec.~~ Partly settled by [`specs/110`](110-other-hosts-adapters-instruction-files-and-install-paths.md) §8: Claude Code, Copilot CLI and Codex connect, serve packs with their own adapter line, and adopt a role from an `@` mention (Claude Code by hook, Copilot and Codex by the instruction section). The research reflex, the source ladder and the inside exceptions were not exercised by those runs.
- Councils `t_0004` and `t_0005` read the full draft, but the red-team seat's Round 2 critique was unreadable in both (§15.2). A Round 2 from a red-team seat that completes is still owed before approval.
- The shape of `propose_kb_entry`'s fields, what a single-family panel means by "foreign", and the barrier's behavior when the host disconnects mid-run. The slices pin these.
- Every numeric value in §18 is a proposal for the slice to calibrate; none has been measured.
- That a daemon refetch of a host's citation is possible under today's fetcher for hosts off the trusted list; it is not until slice S1d (OD-7a, approved) is built.
- The host-socket method names that must reject Council labels (§5); S2 lists them from `host_rpc.rs`.
- Councils `t_0004`, `t_0005` and `t_0006` all lost the red-team seat's Round 2 to the daemon's reply reading, not to the seat's silence; the cause and the proposed fix are outside this spec and are reported to the operator. A completed Round 2 from a red-team seat is still owed before approval.
- Council `t_0006` read this spec only up to §15.1 because the pointer excerpt is capped. A review of §16 to §19 with ranged pointers is owed.

## 18. Pinned items (proposed values; the slices calibrate them)

| Item | Value |
| :-- | :-- |
| `propose_kb_entry` input | `{topic (<=200), role, rung (1 to 4, advisory), claims: [{text (<=500), source_url? (https, <=200), quote? (<=400), retrieved_at?}]}`, at most 20 claims. The daemon adds `taint = external_untrusted`, `status = noted`, `private`, origin keys and the claim fingerprint. Host fields named `taint`, `status`, `private`, `author`, `source_type` or `confidence` are ignored. |
| `rung` | Integer 1 to 4. Any other value is absent. |
| `thin_below` | Unit: kept, cited claims after dedupe. Default 3. |
| Origin independence | 040 §6.2 exactly. Source classes Weak and Hostile count 0. `[research] young_domain_days` = 180 (age known only). `[research] similar_above` = 0.8 (shingle similarity) merges origins. Known same registrant or network counts once. Citations first seen within `[research] burst_hours` = 24 count once. |
| Display | `corroborated · N origins`, with `trusted_sources: k` in the detail and the words "weaker than validated". |
| Retraction | A re-check (055 §3.5) that loses a quote drops that citation; the status is recomputed and recorded. |
| Flag defaults | **Changed by §13.2.** `[hosts] route_adopt`, `[hosts] source_ladder`, `[research] ladder` and `[seats] red_team_kind` are removed and their features are on; the roll-back plan of §13.2 takes the place of the flag. `[merge] require_spec_link` (S8, not built) keeps its flag until S8 is decided. Refusals (§5, §9, §12) are always on. |
| Panel on host disconnect | After `[seats] host_wait_secs` (default 600) with no call from the host, the daemon ends the Panel as `abandoned`, writes held Round 1 stances to the record unreleased, and stops its foreign seats. |
| Trusted-list candidates | Decision cards of kind `source` (044), one per hostname per run, at most 5. Accepting one is the operator's own action on their list. |
| `route` | The trigger table and the labeled set are data files named by S4; the tie-break is §8. |
| Host-socket methods that reject Council labels | Listed by S2 from `host_rpc.rs`. |

## 19. Progress you can see, and cancel

**Evidence (2026-11-10).** `council_status` named a running Council "convening: choosing the seats" for about ten minutes, because the phase is counted from stances (`host_rpc.rs`), while the seats were reading the repository (the log showed 33 tool calls by one seat). From the host, slow and stuck looked the same. A second Council was convened on the same text and cost about 487,000 tokens beside the first's 426,000, and no host tool could stop either.

**Requirements.** They apply to every status call of a Council, a Panel, a red-team review, `request_help` and `request_research`:

1. **Seat states.** Each seat or worker reports `{role, state, elapsed_s, idle_s, calls, last_call}`. `state` is one of `starting`, `reading`, `thinking`, `waiting_on_barrier`, `submitted`, `abstained`. `last_call` is a tool name from a closed list.
2. **A tail.** The last 8 events (up to 20 with `lines`), each `HH:MM:SS role kind name` with `kind` from a closed list (tool call, stance, critique, gate, alert). It carries no model text, no tool arguments and no paths (§12 item 18).
3. **A phase from the seats,** not only from stances: "round 1: 2 of 3 seats answered; red-team reading, 8 min".
4. **A stall flag.** `stalled: true`, naming the seat, when no seat has had activity for `[council] stall_secs` (default 120).
5. **`cancel_job {id}`**, a host tool that cancels a Council, Panel, help or research job **this host session raised**, stops spend, and records `cancelled` with the host's stated reason. It refuses any other job. The operator can cancel from the TUI. It can only reduce what runs, so it widens no authority.
6. **Host guidance.** The skill and the `CLAUDE.md` template tell the host to read the tail, to treat `idle_s` and `stalled` as the signal, and **not to convene a second Council while any seat shows activity**. A duplicate is not a retry.
7. **The TUI shows the same tail** for the operator.

**Exit.** A fixture with a hostile tool name and page title leaves both out of the tail; a stalled fixture is flagged; `cancel_job` stops a running fixture job and refuses another session's.

## 20. Amendment 098-A1: source triage by the operator, and failed fetches that cost less (APPROVED)

**Status: approved by the operator, 2026-12-05.** The operator's words: "098 ammendment is approved", then on the decisions: "approve as recommended" (§20.8). S1 may be built now. S2-S4 start only after the operator has seen S1's measure (§20.7 item 1). This text is the first revision after review (§20.9).

**Provenance.** Drafted by the orchestrator in a Claude Code session on 2026-12-05, from a live research run and the operator's request below. The evidence is in `missions/2026-12-05-strategy-evaluation/day1-check.md` and `source-trust-evaluation.md` (branch `worktree-strategy-eval-2026-12-05`).

**The operator's request (2026-12-05, verbatim):** "keep the bridge in auto mode and increase available steps. evaluate if it's actually worth blocking untrusted sites — i'd actually lean towards including them, and asking an operator to evaluate each as: "trust once", "trust this source", or "reject" to ensure the most usable research without source taint. also grows trusted sources for a continuous improvement loop". Then, on the evaluation: "draft it and go".

### 20.1 What is true on `main` today (df113871)

1. **Untrusted sources from a search are already read and kept.** Under §7.5 item 1 and 7a, a page whose URL a search returned is fetched, whether or not it is on the trusted list, and its claims are kept as **noted**. In run `r-t_0004` (2026-12-05, daemon runner, survey depth), two of the three kept sources were on no list.
2. **The day-1 loss came from failed fetches, not refused ones.**
   - `r-t_0004` spent all 15 of its survey steps: 2 searches and 13 fetches.
   - Nine of the fetches failed: McKinsey (4), Emerald (3), INFORMS and openinnovation.eu.
   - Every one of the nine was a **search result**. Each is stored as a lead with its search snippet in `research/host-leads.jsonl`.
   - For each, `read_row` charged the step through `JobCtx::egress` (`research_run.rs:1375`, `research_jobs.rs:287`) before `web.fetch` ran.
   - The fetch then failed: the publisher blocked it, or a `doi.org` link redirected off-host.
   - The trail records a failed fetch with `ctx.refused` (`research_run.rs:1395`), so the run's status listed the nine as "refused". The first draft of this amendment misread that word as the observed-set gate refusing model-invented URLs.
   - A result the fetcher will **not** reach already costs no step (`research_run.rs:1349`).
3. **Raising `[research.limits]` helps but does not fix it** (raised on the operator's install, 2026-12-05). A publisher that blocks fetches still costs one step per page, and a search on a well-known topic returns several pages from the same blocking publisher.
4. **The trusted list grants two things at once.** A host on it counts as a trusted origin in corroboration (§7.6), **and** any path on it can be fetched, a model-written one included: `research_host.rs` `can_fetch = is_trusted || reaches`, and `fetch_listed` checks only the host.
5. **The operator's trusted list is read but never written.** `crates/delphi-adapter/src/research/trusted.rs` unions the shipped `context/sources/trusted.toml` (28 entries) with `$DELPHI_HOME/operator/trusted-sources.toml` when that file exists. `block = true` takes a host off the trusted list, but it does not stop an observed-set fetch (`fetch_offlist` checks only membership). No code writes the operator file.
6. **Source cards exist only on the host path.** `host_noted.rs::source_card` is raised from `propose_kb_entry` (`service.rs`, around line 862) and offers two choices, `add` and `not_now`. `add` writes nothing, and the card's summary carries claim text clipped to 90 characters. The daemon's own runs raise no source card.
7. **Surfaces.** Cards can be answered in the app (138a A2, merged 2026-12-05). The Ink console is to be retired (operator, 2026-12-05), so new surfaces go to the app and `delphi chat`.

### 20.2 Why the observed-set rule stays

The 7a rule guards **what leaves the machine**, not the quality of what comes in. A URL the model writes is an outbound message the model controls: its path and query can carry anything the scout has read, private knowledge-base entries included. A search-result URL passes because the engine chose it.

Including untrusted *sources* needs no change, since §7.5 already includes them. This amendment adds no path by which the model names a URL. It also closes one that triage would otherwise have opened (R5).

### 20.3 Rules

**Part 1. Failed fetches (S1; ships first, on its own)**

- **R1. One failure per host, then leads.** Within a run, a fetch to a host may fail with a block-type error: HTTP 401, 403 or 429, a bot challenge, or an off-host redirect. After that, the run's other rows from that host are kept as leads **without a fetch and without a step**, the same as a row the fetcher will not reach. The status names the host and the reason, and those leads read `skipped after host failure`, not `blocked`. The skip is run-local. Only a failure classed as host-wide (429, a bot challenge) skips the whole host at once; after a 401, a 403, an off-host redirect or a connection the host drops (`network`), one more distinct observed row from that host may be tried before the rest are skipped. A host and its `www.` form are one host here. (S1b, 2026-12-05, after S1's measure: `www.mckinsey.com` drops a bot's connection with no HTTP status, and `mckinsey.com` redirects to it, so neither was stopped as one host; see §20.7 item 1.)
- **R2. Honest trail words.** The trail records `refused` only for what the gate turned away before the network. A fetch that went out and failed is recorded as `fetch_failed`, with its fixed reason word (`specs/124` S11). The status shows the two counts separately.
- **R3. The archive copy for blocked publishers.** When `[research] archive_fallback` is on (`specs/119` §4; off by default), a block-type failure asks for the archived copy, as a page gone does today. This adds no new egress: the operator already configured the archive endpoint.

**Part 2. Source triage (S2-S4; a second approval after S1's measure, §20.7)**

- **R4. A triage card at the end of a research run** (daemon and host runs). The run raises one card of kind `source` per untrusted host whose pages it kept, at most 5 per run.
  - **What the card shows: counts and fixed labels only.** The host appears in ASCII form, with its punycode and its Unicode form side by side for an IDN. The evidence is computed by code: pages kept, claims kept, quotes verified, claims contested or disproved, and runs the host appeared in.
  - **What it never shows: text from the page.** No title, snippet or quote appears on the card. The claims open in a separate view marked as untrusted text.
  - **Where the host comes from.** The host is taken from the URL the daemon fetched successfully, never from page text, a snippet or a redirect target the run refused.
  - **The choices.** **Trust this source**, **reject** and **not now**. An unanswered card means `not now`.
- **R5. Trust this source.** The daemon appends an entry for the exact host to `$DELPHI_HOME/operator/trusted-sources.toml`.
  - **The entry carries `fetch = "observed"`.** The host counts as a trusted origin for corroboration and reuse, but it is fetched **only through the observed set**, never at a model-written path. Reach to any path stays with entries the operator writes by hand and with the shipped list.
  - **The operator picks `kind`** from the closed list (028 §10.3). `licence = "unknown"` and `reuse = "summary-only"` apply unless the operator sets them.
  - **Some hosts are refused:** wildcards, public suffixes, and shared-hosting suffixes (for example `github.io`, `substack.com`, `medium.com`) unless the entry is a named sub-host.
  - **The write is safe.** The file is written atomically: the new file is parsed with the same reader the research job uses, and renamed into place only if it parses. It is a read-modify-write under the home's lock, so concurrent hand edits are preserved.
  - **Every change is logged** to an append-only `operator/trusted-sources.log.jsonl`: host, choice, card id, date.
  - **It can be undone** with `delphi sources untrust <host>`.
- **R6. Reject.** The daemon appends `block = true` for the exact host, under the same write rules. This has three effects:
  1. The host is not trusted (as today).
  2. **It is refused before the network on every fetch path**: trusted, observed, held-page recheck and validator recheck. Subdomains follow the same `covers` rule as a trusted entry.
  3. **Its claims stop counting as independent origins.** Corroboration is recomputed from the remaining citations, and nothing is deleted. A claim that only that host supports reads `contested`, with the reason `rejected source`.
  
  `delphi sources unblock <host>` reverses it.
- **R7. Who may answer: an allowlist.** A trust or reject answer is accepted only as an operator keystroke, in one of three places:
  - the app's card view;
  - `delphi sources trust|reject|untrust|unblock <host>` at a TTY;
  - `delphi chat`'s own card prompt. **Erratum (operator, 2026-12-06, slice A1-S4):** `delphi chat` shows the card and answers `not now` only. For trust and reject it prints the exact `delphi sources trust|reject <host>` command to type at a terminal.
    - **Why:** a second-family read of the design (`ask_family` `t_0015`, gpt-6.2-sol) found a P0. The only channel that could tell chat's keystroke apart from other callers was the driver seat, and a same-user process holding the console token can claim the seat and answer with no prompt.
    - **The operator's choice:** of three options (show plus the command, the driver seat with a stated limit, or deferring chat), they chose "Show + command".
    - **The rule of this R7 stands:** an answer comes only from the app's card view or from `delphi sources` at a TTY.
  
  A model tool call never answers, even one made inside `delphi chat`. Every other caller is refused and writes nothing: an agent seat, a host MCP call, `delphi run`, a timer and the relay.

  Each answer is bound to its card id, its host and the evidence snapshot the card showed, and it is single-use: a stale or replayed answer does nothing. An agent may *suggest* a host as a staged note, but it never writes the file, and no card is raised on its word.
- **R8. Against fatigue.**
  - A host is offered only after it has appeared in at least `[research] triage_min_runs` runs (default 2), or kept at least `[research] triage_min_claims` claims (default 3).
  - `not now` silences the host for `[research] triage_snooze_days` (default 30).
  - Unanswered cards expire after 14 days, and the host stays noted.
- **R9. Measures, in the weekly digest (052):**
  - steps spent on failed fetches;
  - the share of kept claims from trusted hosts;
  - triage answers, by choice;
  - hosts trusted and rejected;
  - claims disproved, by host.

### 20.4 Authority

- **Egress does not widen.**
  - R1 and R6 only skip or refuse fetches.
  - R3 uses an endpoint the operator already configured.
  - R5 entries are `fetch = "observed"`, so trusting a host by triage grants **no** reach to model-written paths. Without that field, triage would have opened the gap §20.1 item 4 describes.
  - The observed set, 7a's rules and 7b (off) are unchanged.
- **Trust rises only by the operator's keystroke.** This is the act 028 §10.3 names: "Adding a source is the operator's act of validating it." Content cannot raise its own trust (001 §5): the card carries counts and labels written by code, not page text, and only an allowlisted keystroke answers it.
- **Accepted risks.**
  - **Rubber-stamping.** An operator who trusts every host turns the list into a label. R8 and R9 make that visible, and §20.7's stop rule ends the experiment if nearly every answer is "trust".
  - **A trusted host goes bad**, for example a domain sold or turned into a content farm. The existing 30-day recheck and the disproved-by-host measure show it. A dedicated tripwire card is deferred (D3).
  - **The operator file is local to one install.** Teammates do not share it until an org bundle carries it (D2).

### 20.5 Options considered

| Option | What | Verdict |
| :-- | :-- | :-- |
| A. Drop the observed set | Fetch any https URL the scout names | **Rejected:** a model-written URL is an exfiltration channel (§20.2) |
| B. Host-level reach for triaged hosts | A triaged host fetchable at any path, as the trusted list allows today | **Rejected:** model-written paths and queries. This is why R5 sets `fetch = "observed"` |
| C. Recall through search | The scout searches a remembered title and host to bring a page into the observed set | **Deferred (D1):** the day-1 loss was not unobserved URLs (§20.1 item 2), and a model-shaped query is new outbound text (§20.9) |
| D. Operator-approved URLs | At the end of a run, the operator approves a batch of exact URLs for a continuation | **Deferred (D1)**, with C |
| E. Raise the step limits only | Done on the operator's install, 2026-12-05 | **Not enough:** a blocking publisher still costs a step per page |
| F. Trust once | This run's claims from a host count as from a trusted source | **Dropped:** it needs corroboration recomputed after the run for a one-run effect (§20.9). `not now` covers "fine this time" |
| Simpler alternative: the existing two-choice card | Raise today's `add` / `not now` card on daemon runs, and make `add` write the file | **Close to S2-S3.** Reject is added because the operator asked for it, and because it is the only way to stop a bad host short of editing the file |

### 20.6 Slices (one pull request each; none before approval)

| Slice | What | Estimate |
| :-- | :-- | :-- |
| A1-S1 | R1-R3: one failure per host, then leads; the `refused` / `fetch_failed` split; the archive copy on a block-type failure; a fixture replaying `r-t_0004`'s rows | 3-5 h |
| A1-S1b | R1 as amended after S1's measure: a host and its `www.` form are one host; a redirect or a dropped connection stops the host on the second failure; a finished run's status keeps `fetch_failed` and `skipped_hosts` | 1-2 h |
| A1-S2 | R4, R8: the triage card on daemon and host runs (counts only, the exact host, punycode); snooze and expiry | 6-8 h |
| A1-S3 | R5-R7: the write path (`fetch = "observed"`, parse before rename, the lock, the log); the block on every fetch path; the corroboration recompute; the CLI commands; the caller allowlist, binding and replay | 8-11 h |
| A1-S4 | The app and `delphi chat` answer the card; the R9 measures in the digest | 4-6 h |

**Build notes (S2, 2026-12-05).**
- **Where the card lives.** A `source` card is a raised decision (`specs/044`), kept in the run's mission log. It is answered by its id and payload hash, and its counts are listed as `evidence` fields.
- **Raised by Delphi only.** An agent's `raise_decision` of kind `source` is refused (R7).
- **The console answers `not now` only.** The console cannot tell `delphi chat` from `delphi run` or a timer, so `decision.resolve` takes `not now` only on a source card. Trust and reject come from the app's card view (S3's app method) or `delphi sources` at a terminal (S3).
- **The old card is gone.** The earlier `add` / `not_now` card from a host's noted entries had no id and carried claim text. It is replaced by this card.

**Total: about 21-30 hours**, plus review passes; the review put the whole at 30-40 h. S1 ships first, on its own. S2-S4 wait for the operator's second approval, given after S1's measure (§20.7 item 1).

**Brought into scope on 2026-12-05 (§20.10):** D1 (recall through search, and operator-approved URLs) and D2 (trusted hosts in the org bundle), as slices S5-S7.

**Deferred.**
- **D3.** A tripwire card for a trusted host with disproved claims.

### 20.7 Acceptance criteria and measures

1. **S1's measure.** Re-run `r-t_0004`'s question at survey depth on the operator's install. Before S1 the run spent 9 of 15 steps on failed fetches and covered 2 of 4 sub-questions. Record the same figures after S1: steps on failed fetches, sub-questions covered and claims kept. S2 starts only when the operator has seen them.
   - **Measured 2026-12-05** (a copy of the test home, a build of `main` with S1): 15 of 15 steps used; 13 fetches, of which 10 failed; 2 hosts stopped (`www.emerald.com` after two 403s, `mckinsey.com` after its redirect); 11 new claims; 0 of 4 sub-questions covered. S1 saved little: `www.mckinsey.com` drops the connection (`network`, not a block word), so its pages each cost a step. S1b answers that. The operator saw the figures and said to start S2 and S3.
2. **Stop rule for triage.** After 30 days or 20 answered cards, whichever comes first, the digest shows the mix of answers. If more than 90% are "trust this source", or fewer than 5 cards were answered, the operator decides whether triage continues.
3. A fixture run has three search rows from one host, and the first fetch returns 429. The run spends one step on that host, keeps the other two rows as leads, and its status shows `fetch_failed: 1` with the host and its reason under `skipped_hosts`. With 403 instead, the run tries one more row from the host before it stops (R1).
4. A row the gate turns away before the network is recorded as `refused`. A fetch that went out and failed is recorded as `fetch_failed`. The status keeps the two apart.
5. A daemon run keeps pages from an untrusted host seen in two runs. It raises one `source` card, with three choices and counts computed by code. No title, snippet or quote appears on the card, even when the page title contains instructions.
6. **Trust this source**, answered in the app, adds exactly one entry with `fetch = "observed"` and one log line. In the next job, the host counts as a trusted origin. A model-written URL on that host that no search returned is still refused.
7. A daemon write that would not parse leaves the old file in place, and research keeps running.
8. The same answer is refused, and nothing is written, when it comes from any of these callers:
   - an agent seat;
   - a host MCP call;
   - a model tool call inside `delphi chat`;
   - `delphi run`;
   - a timer;
   - the relay.
   
   A replayed or stale answer is refused too.
9. A wildcard, a public suffix and a bare shared-hosting suffix are refused. An IDN host shows its punycode form on the card.
10. **Reject** blocks the host. A later search result from it, or from a subdomain it covers, is refused before the network on the observed, trusted and recheck paths. A claim only it supports reads `contested` (`rejected source`); every other claim it cited has the corroboration thresholds (§7.6) reapplied to its remaining origins.
11. `not now` silences the host for 30 days. An unanswered card expires after 14 days.
12. The digest shows the R9 measures.

### 20.8 Decisions for the operator

**Answered 2026-12-05: all six as recommended** (operator: "approve as recommended"). OD-1 trust once dropped; OD-2 two runs or three kept claims; OD-3 the relay may not answer; OD-4 rejected hosts' claims stop counting as origins, nothing retired; OD-5 `fetch = "observed"`, `reuse = "summary-only"`, `licence = "unknown"`; OD-6 recall through search deferred (D1), then **brought into scope by the operator later the same day** (§20.10).

- **OD-1. Trust once.**
  - Recommended: drop it; `not now` covers it (§20.5 F).
  - Alternative: keep it as a dismiss that also suppresses the host's card for this topic only.
- **OD-2. When a host is offered.**
  - Recommended: two runs or three kept claims (R8).
  - Alternative: every untrusted host kept, every run.
- **OD-3. May the relay answer trust cards?**
  - Recommended: no (R7), since raising trust is a ratification.
  - Alternative: yes, with the relay's step-up.
- **OD-4. What reject does to claims already kept.**
  - Recommended: they stop counting as independent origins, and a claim only that host supports reads `contested` (R6).
  - Alternative: retire them.
- **OD-5. Defaults for a host trusted by triage.**
  - Recommended: `fetch = "observed"`, `reuse = "summary-only"`, `licence = "unknown"`.
  - Alternative: ask for the licence on the card.
- **OD-6. Recall through search.**
  - Recommended: defer it (D1).
  - Alternative: build it in S1, with a query the daemon builds from a capped, filtered title and host.

### 20.9 Review

**Council `t_0005`** (red-team kind, 2026-12-05).
- **Seats.** Architect: claude-opus-5-5, host seat. Strategist: claude-sonnet-5-5, host seat. Red-team: Gemini through agy, run by Delphi.
- **The red-team seat abstained** with an empty answer after 110k tokens. This is the agy empty-finish, fixed only on `main` (#971). So the Council was single-family.
- **A separate OpenAI red-team read** (`ask_family` `t_0006`, gpt-6.2-sol, toolless) agreed on the direction. The §20 text reached it only as a summary.
- **Ruling:** proceed with changes, escalated to the operator for three P0s. Record: `missions/host-1d5f986d98dde106/councils/002-…`.

**What changed in this revision.**

- **P0 (architect and strategist): triage would have made a host fetchable at any model-written path**, so the first draft's "egress does not widen" was false. R5 now sets `fetch = "observed"`, and AC 6 tests it.
- **P0 (strategist), P1 (architect): the day-1 cause was unverified against code.** Checked: the steps went on failed fetches of search results, charged at `research_run.rs:1375`, not on refusals of model-invented URLs. §20.1 item 2 is rewritten, and R1-R3 replace the first draft's "a refused fetch costs no step".
- **P0 (OpenAI): a recall query is model-shaped outbound text.** Recall through search is deferred (D1, OD-6); it was also not the day-1 cause.
- **P1 (OpenAI): requesting a card must not confer authority to answer it.** R7 binds each answer to its card and makes it single-use.
- **P1 (architect):**
  - The card carried page text: it now shows counts only (R4, AC 5).
  - R7 was a denylist: it is now a keystroke allowlist (AC 8).
  - Reject was not enforced on the observed path: R6 now covers every path (AC 10).
  - A malformed write could stop research: parse before rename (AC 7).
- **P1 (strategist):**
  - Measures and a kill criterion were missing: they are now §20.7 items 1-2.
  - Trust once and the tripwire were gold-plating: trust once is dropped (OD-1), and the tripwire is deferred (D3).
- **P2:** wildcards, public suffixes and punycode are now covered (R5, AC 9). The estimate notes the review's 30-40 h (§20.6).
- **P1/P2 (OpenAI):**
  - Exact-host scope by default: R5 and R6.
  - The difference between a blocked host and an unobserved one stays in the operator's status detail, not shown to callers.
  - The observed set stays current-run only: unchanged, already true in §7.5.

**Second-family read of the approved text (`ask_family` `t_0007`, 2026-12-05, gpt-6.2-sol, full §20 text; the operator asked for it after approving).** No P0 was found. Its findings are build requirements: P1s 1-4 gate S3 and S4, and the P2 shapes S1.

1. **P1, R5 needs one check at the network boundary.**
   - **Code fact:** today `fetch_listed` also follows cross-origin redirects by list membership, so a field in the file does not close the gap by itself.
   - **Requirement:**
     - One authorization check runs before every outbound request, redirect hops inside the transport included.
     - A `fetch = "observed"` host needs the exact URL a provider returned in the current run or host session.
     - A stored citation or a redirect is not an observation.
     - A recheck that goes to the network needs a fresh observation; a recheck of held text stays local.
   - **AC 6 extends to:** listed and observed fetches, redirects, validator and held-page rechecks, and the host-claim refetch. Each denied case asserts zero outbound requests.
2. **P1, R6 is a live deny, not a failed trust lookup.**
   - **Code fact:** `lookup` returns the same `None` for blocked and unlisted hosts, `fetch_offlist` never consults the list, and `LiveWeb` holds the list as it was when the job started.
   - **Requirement:**
     - The host is canonicalised once.
     - The current block is checked before every request and every hop.
     - A request already sent cannot be recalled, but its result never restores corroboration.
     - The block and the recomputed statuses are published as one generation. Until the recompute completes, stale statuses are withheld.
   - **AC 10 extends to:** a job running when the reject lands, the archive copy of a rejected page, aliases and subdomains, and a concurrent capture.
3. **P1, R7: a TTY is not proof of a human.**
   - **Requirement:**
     - Answers go through a daemon-authenticated operator channel that no model tool, subprocess, MCP caller or relay can use. S3 names the same-user process boundary it relies on.
     - `delphi sources …` at a terminal is an operator change in its own right, not a card answer.
     - A card answer is consumed, and the change and its log line are committed together, recoverably.
     - The confirmation is drawn apart from model output.
   - **AC 8 extends to:** concurrent answers, evidence that changed in between, a restart after a partial commit, and synthetic terminal input.
4. **P1, R4: counts-only is not influence-free.**
   - **Code fact:** today `host_noted::decide` takes the host from the URL it was given.
   - **Requirement:**
     - The card uses the canonical host of the final authorized fetch, and replaces the legacy text-bearing card.
     - The ASCII form is authoritative; the Unicode form is shown apart.
     - The card states the exact scope: trust is for the exact host, reject covers subdomains.
     - Hosts that serve many tenants by path are never trusted host-wide.
   - **New ACs:** redirect attribution, an IDN lookalike, a tenant boundary, and duplicate evidence crowding the five-card queue.
5. **P2, R1 and R3.**
   - R1 is refined above: the leads' label, host-wide versus path-specific failures, and one more try.
   - S1's measure records coverage lost alongside steps saved.
   - R3's archive copy counts as an outbound request in the step and request tallies.

**Approved by the operator on 2026-12-05, before this read; the read asked for no change to OD-1 to OD-6.**

### 20.10 Scope added: D1 and D2 (operator, 2026-12-05)

**The operator's words (verbatim):** "include D1 and D2 now, but keep D3 deferred. document the whole build plan but do not start until machine load has room. if it rises too high from building or tests, pause to give the other session priority."

This reverses OD-6 and the deferral of D2. D3 stays deferred. The red-team read that §20.6 required for D1 is now a **gate on S5 and S6**: their design is read by another model family, with the full text, before either is built.

**D1a. Recall through search: FOLDED INTO S6 (operator, 2026-12-05: "fold s5 into s6").** The second-family read `t_0008` found a P0 in the autonomous design below: the recall query is egress the model controls. So **the scout never sends a recall query on its own.**

- **Proposals go on the card.** The scout *proposes* recall queries (a title and a host, built by the daemon as described below) on the same `fetch_request` card as its proposed URLs.
- **One combined list.** Up to 10 items in total, URLs and queries together, each marked as which it is.
- **What a query item shows.** The exact query string the daemon would send, and the search provider it would go to.
- **Opt-in.** Every item starts unticked, as for URLs.
- **What approval does.** An approved query is sent **once**, by the continuation, to the provider shown. Its results enter **that continuation's** observed set only, with provenance `operator-query:<card id>`.
- **One more step.** A recall result is fetched only if it also passes the S6 rules. Its URLs go on the next card for the operator, unless the host is trusted.
- **S5 is removed as a separate slice.**

The autonomous design below is kept as the record of what the review rejected.
- **The scout names a page; the daemon writes the query.** The scout may ask for a page it remembers by naming a **title and a host**, never a URL. The daemon builds the query:
  - the title, capped at 120 characters, letters, digits, spaces and basic punctuation only, inside quotes;
  - plus `site:<host>`, with the host canonicalised and refused if it is a public suffix or an IP address.
- **Filters before anything is sent.** The private-claim filter (§7.5 item 5) runs on the title before sending. A title that matches private knowledge-base text is refused, with no query sent.
- **Logging and budget.** The query is logged in the search log with `purpose: recall`, and it costs a search step. At most `[research] recall_max` recall queries are allowed per run (default 3).
- **No other way in.** A URL the recall search returns enters the observed set like any search result. Nothing else does.

**D1b. Operator-approved URLs (S6).**
- **The card.** At the end of a run, the URLs the scout asked for that no search returned (today listed as `not_observed`) are offered on one card of kind `fetch_request`, at most 10 URLs. Each URL is shown in full and in ASCII. **Every URL starts unticked.** Any URL with a query string, a fragment, or a path over 120 characters is also marked. The card carries no page text.
- **Approving.** The operator ticks the URLs to fetch. Answering follows R7: an operator keystroke only, bound to the card and to the exact URL list, single-use.
- **The answer is typed, not free text.**
  - Its shape is `{"choice": "approve", "selected": [<index>, …]}`: the indices of the ticked URLs in the card's snapshot list, in ascending order. `{"choice": "decline"}` declines.
  - It goes through the app's existing `app.approval_resolve` path, bound to the card's payload hash (`resolve_bound`).
  - The daemon checks three things: the hash matches the snapshot, every index is in range, and no index repeats. A selection that fails a check is refused whole.
  - The card's payload carries both forms of each URL's host, raw and punycode, so the app's inert rendering (138a A2) can show both.
- **Per-kind answers, checked by the daemon.** Today `app.approval_resolve` accepts only the fixed words allow / allow_similar / allow_session / deny. This amendment's slices make the daemon accept an answer schema for each card kind, checked in `resolve_bound`:
  - `source` cards answer `{"choice": "trust", "kind": "<kind>"}`, `{"choice": "reject"}` or `{"choice": "not_now"}`. This lands with S2.
    - `kind` is required with `trust` and must be one of 028 §10.3's closed list; the daemon refuses any other value. There is no default, so the app shows the list with nothing preselected (R5).
  - `fetch_request` cards use the shape above. This lands with S6.

  An answer whose kind or shape does not match its card is refused whole. These daemon changes belong to this amendment. The app's 138a slice only draws the card and sends the answer.
- **The continuation.** Approval starts a continuation of the run (`topic_id`) whose observed set gains exactly the ticked URLs, each with provenance `operator:<card id>`. Each approved URL is fetched once, by the §20.9 P1 1 network check. No redirect is followed (`t_0008`).
- **The rest.** Nothing is remembered beyond that continuation. A URL that was not ticked is never fetched.

**D2. Trusted hosts in the org bundle (S7).**
- **Format.** An org bundle may carry `sources/trusted-hosts.toml`: entries with `host`, `kind`, and optionally `block = true`. Every entry is **observed-only** (`fetch = "observed"` is implied and cannot be changed). Wildcards, public suffixes and shared-hosting suffixes fail `bundle validate`, under the same rules as R5.
- **Authoring.** `delphi bundle sources hosts add <host>` copies an entry from the operator's own list into the bundle. Choosing what to publish is the operator's act (023 §2.1 publishing rules), and an entry the operator rejected may be published only as `block = true`.
- **Install.** On install, a bundle's hosts join the trusted lists as an **org tier**, vouched by adding the bundle (024 §3.7). Precedence, highest first: the operator's block, the operator's trust, an org block, org trust, the shipped list. Removing the bundle removes its hosts.
- **Display.** The status and the card show `trusted · vouched by <org>` for a host trusted at the org tier.

**Acceptance criteria added.**

13. A recall request whose title holds private knowledge-base text sends no query. A permitted one sends exactly `"<title>" site:<host>`, logged `purpose: recall`, and only its results become fetchable.
14. A `fetch_request` card ticks no URL that has a query string. An approved URL is fetched once, by a continuation. A URL that was not ticked, and a redirect to another host, are never fetched. A replayed approval does nothing.
15. A bundle whose `trusted-hosts.toml` contains a wildcard or a public suffix fails validate. On install, an org host is fetched only through the observed set. The operator's block beats the org's trust. Removing the bundle removes its hosts.

**Slices added.**

| Slice | What | Estimate |
| :-- | :-- | :-- |
| A1-S5 | D1a: recall through search (the daemon-built query, the filter, the cap, the log) | 4-6 h |
| A1-S6 | D1b: the `fetch_request` card, the continuation with an observed set the operator approved; the app part through 138a | 8-11 h |
| A1-S7 | D2: `sources/trusted-hosts.toml` in the bundle (schema, validate, authoring), the org tier in `trusted.rs`, precedence and display | 10-14 h |

**Order (revised 2026-12-05: S5 folded into S6).** A1-S5 is withdrawn; S6 carries recall queries as card items, adding about 3-4 h (11-15 h in all). Originally: S5 and S6 come after S1. Each waits for its red-team read, and S6 also waits for S3's answer channel. S7 comes after S3, since it reuses R5's host rules and the observed-only fetch. The whole plan, with hours, gates and the machine-load rule, is in `missions/2026-12-05-098-a1-build/build-plan.md`.

**Second-family read of §20.10 (`ask_family` `t_0008`, 2026-12-05, gpt-6.2-sol, full §20.2 and §20.10 text).**

- **S5: P0.** The recall query is outbound text, and the scout controls it. A scout that has read private knowledge-base text could encode it, transformed, in the title or the host. The 120-character cap limits how much leaks, not whether it leaks, and a literal-match filter misses transformed text. The provider's results can also be steered by the query.
  - **The read's fixes:**
    - recall runs in a public-only stage that never sees private text; or
    - the operator approves the exact query and provider before anything is sent.
  - **Acceptance criterion 13 needs a no-egress test:** synthetic private markers, and a provider that records every query it receives.
  - **Status:** resolved. The operator folded S5 into S6, so a recall query is sent only after the operator approves that exact query. The no-egress test becomes S6's: the recording provider receives nothing before approval, and exactly the approved query after it.
- **S6: no P0**, provided an operator-only gate fails closed before any network activity. Its P1s are build requirements for S6:
  - **Every URL is opt-in.** It starts unticked, as written above.
  - **The real destination is shown.** The full request target is shown inertly, with the registrable domain prominent, and the card says the list was influenced by the model and the pages. Ambiguous URLs are refused.
  - **Redirects are off.** S6 follows no redirect, not even to the same host: a same-host redirect can still request a target the operator did not approve. This replaces "a redirect is followed only to the same host" above.
  - **The answer is bound tightly.** It is bound to the card kind and id, the continuation, and the ordered, immutable list of validated targets. The card renders that same snapshot, and the fetch uses it. Approval is consumed atomically, and each selected URL gets a one-shot grant.
  - **A grant never becomes reusable.** It stays out of observed-set restoration (`research_observed.rs` restores earlier session URLs as `search:earlier`). Neither a restart nor a later run can turn it into search provenance or a reusable permission.
  - **Tests:** timeout, stale or concurrent replay, wrong card or kind, a reordered snapshot, malformed indices, and a mismatch between what was shown and what is sent. Unselected targets receive zero requests.
- **P2.** Recall decisions are logged as counts and provenance only. Raw query text is not kept by default.

### 20.11 Follow-ups to S3: a source card's claims, and the block in a host's own fetch (APPROVED, 2026-12-06)

**Status: approved by the operator on 2026-12-06** (verbatim: "approve and merge 1057"). OD-7 is taken as recommended, since the approval was of the section as written.

Two gaps were found while S3 and 138b K1 were built:
- **A source card's claims have no read.** 138b-A3 deferred K1's "Show claims" to a slice K1b, because the daemon has no read that lists a source card's claims. 138b-A3 leaves the shape of that read to this spec.
- **A host's own WebFetch ignores the block.** A host-run worker fetches with the host's own WebFetch, so a host the operator rejected is still fetched there. R6's block covers Delphi's fetch paths only.

**F1. `sources.claims` (slice A1-F1).**
- **Shape.** `sources.claims {host, cursor?}` returns `{host, claims: [{id, text, status, source_url}], total, next_cursor?}`.
  - `host` is the exact ASCII host of an **open** source card. Any other host is refused, with nothing read.
  - The list holds the claims that cite a source whose canonical URL is on that exact host, newest first.
  - `text` is the claim's text, cut at 600 characters. The reply marks it `"trust": "untrusted"`, and a client draws it inert (138b's untrusted-text suite).
  - `status` is the claim's derived status (§7.6 ladder).
  - `source_url` is the source's canonical URL, returned as data. This read **never fetches it**. It is returned only with an `http` or `https` scheme; any other URL is returned as `null` with `source_url_text` holding it as plain text. The app opens it only as an outside link, through `open_url`, with K3's mark for a rejected host.
  - **After the card is answered** (trust, reject or `not now`), the host has no open card, so the read is refused with NOT_FOUND ("this card was answered; its claims are not shown here"). The app says so instead of showing an empty list.
  - At most 50 claims per page. `next_cursor` is opaque, and `total` is counted.
- **Who may call it.** A read for the console and the app only. A host seat, the relay and the narrator are refused. It writes nothing.
- **The app's grant row.** The app's `read` grant gains `sources.claims` in its own gate PR (`app_grants.toml`), merged at a terminal after the code, as #1042 was.

**F2. The block in a host's own fetch (slice A1-F2).**
- **Claude Code.** The plugin's `PreToolUse` hook, which today matches `Bash` and runs `delphi mcp --hook pre-tool`, also matches `WebFetch`.
  - For a WebFetch, the hook reads the URL's host and checks it against the operator's file, read live (the same check as `fact_fetch::vet`).
  - **A rejected host is denied**, and so is a subdomain it covers. The hook says why: "the operator rejected this host; `delphi sources unblock <host>` reverses it".
  - **A file that does not parse denies every WebFetch**, the same fail-closed rule as R6.
  - **Any other URL passes untouched.** The hook adds no other check: the host's own approvals still apply (§7.2).
- **Copilot CLI, Codex and other hosts.** Their hooks are not shown to reach the model ("Host adapters and what each host was shown to do" in `docs/guides/using-delphi-from-other-tools.md`; spec 110 §8). So the session brief lists the rejected hosts as an instruction, labelled advisory: "do not fetch these; the operator rejected them". **This is not enforced, and the spec says so.**
- **Stated limits.**
  - A host's shell (`curl` in Bash) is not covered.
  - A host's web *search* is not filtered.
  - Where a host has no hook, the block is advice only.

**Acceptance criteria.**
16. `sources.claims` for the host of an open card returns its claims, at most 50 a page, each marked untrusted. Nothing is fetched by the read, and a `source_url` that is not http(s) is returned only as text. A host with no open card, including the host of a card just answered, is refused with NOT_FOUND. A narrator, relay or host-seat call is refused.
17. In Claude Code, a WebFetch of a rejected host or one of its subdomains is denied by the hook, before any request. A WebFetch of any other host passes. An unreadable operator file denies every WebFetch.
18. A Copilot or Codex session's brief names the rejected hosts as advisory.

**Slices.**

| Slice | What | Estimate |
| :-- | :-- | :-- |
| A1-F1 | `sources.claims`, plus the app grant row as its own gate PR | 2-3 h |
| A1-F2 | the `WebFetch` hook in Claude Code and the advisory brief for other hosts | 2-3 h |

**Decision for the operator (OD-7).** When the operator's file does not parse, should the hook deny every host WebFetch?
- **Recommended:** yes, the same fail-closed rule as R6.
- **Alternative:** let it pass and warn, so that a broken file does not stop a host's ordinary browsing.

## 21. Amendment 098-A2 (approved by the operator, 2026-12-16: "1261 and 1262 are approved"): a read-only role's one write

Spec 098 §12 (the cited "§12.12" does not exist; §12 and §12.1 are the home): a read-only role's one write is `record_finding`, scoped to the findings folder (spec 116 §5 items 7-10). It is not an authority change. Approved by the operator, 2026-12-16.

## 22. Amendment 098-A3 (approved 2026-12-18): a broken source list no longer stops a host's WebFetch, and source triage is a list

**Status: approved.** `approved_by: operator (2026-12-18, PR #1302, at 7c5845930157)  # on the operator's words, "approve […] and 098-A3 (#1302)"`, recorded by the orchestrator session that holds the operator's turn. Cross-family red-team reads (OpenAI family, via Copilot): t_0008, t_0021, t_0025 (the third read was of revision 3; revision 4 answered it); each was answered in a revision of this text. The quote elides the other amendments the operator approved in the same words (the full words are in the approval commit).

**Revision 2 (2026-12-18)** answers red-team read t_0008: a last-good snapshot replaces the log fallback, unrejected hosts pass with no decision instead of an ask, missing, unreadable and unparseable are told apart, list mode keeps "not now", and only the terminal and a `ratify`-granted app may trust or reject.

**Revision 3 (2026-12-18)** answers red-team read t_0021 and records the operator's decision (OD-A3-1, "Deny all fetches"): with the list and its snapshot both lost every WebFetch is denied with a repair line; the snapshot is written only from bytes read under the lock; a missing list suspends the snapshot and never clears it; the daemon's fetch entry points are named; no app write endpoint ships in list mode; triage hosts are normalized or rejected by `source_triage::host_of`.

**Revision 4 (2026-12-18)** answers red-team read t_0025: a reject is enforced only after it is in the snapshot or a stale marker is on disk, and `apply` writes the snapshot first, so a valid but stale snapshot cannot drop a reject a hook already enforced; the daemon's fetch entry-point inventory is a release gate; a late answer to a card raised in cards mode is refused in list mode; AC 098-A3-7 is split.

**Authority.** The operator, 2026-12-18, verbatim: "in general, if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely and defeating the point of the system since the tools they work in can simply work around us. there's no point in lowering our capabilities if the security is theater only" / "and only ask if the tool would have been blocked i do not want additional operator hassle" / "relax the tooling rules to ask each time rather than block" / "apply all the findings so far".

### 22.1 Part F: a broken source list denies only hosts already rejected

**Why.** §20.11 says a `trusted-sources.toml` that does not parse denies every WebFetch (`crates/delphi-engine/src/host_hooks.rs:1291-1297`, `crates/delphi-engine/src/operator_sources.rs:143-148`). The host can still fetch with `curl` in Bash, so the block mostly costs the operator. The "last list that parsed" (`last_good`) lives only in one process's memory (`operator_sources.rs:58-98`), and each hook is a fresh process, so the hook has nothing to fall back on.

**Change.**
1. §20.11's bullet "A file that does not parse denies every WebFetch" reads, from this amendment: "**A list that does not parse or cannot be read (098-A3):** the hook denies a host that the last list that parsed rejected, and a subdomain it covers, with the usual reason. Every other WebFetch passes untouched, to the host's own approvals, as when the list parses: the hook returns no decision, never `allow` and never `ask`. A missing file is an empty list (`operator_sources::stamp`), not a broken one. When the last list that parsed cannot be recovered either, every WebFetch is denied (item 2). Delphi's own fetch paths keep R6's fail-closed rule, because they feed the knowledge base." This supersedes §20.11's OD-7 for the host hook only.
2. **The last list that parsed is kept on disk**, as `operator/trusted-sources.last-good.toml`, mode 0600, never written through a symlink. It is written only while holding the home's lock (`.trusted-sources.lock`), and only from bytes read while holding it: the writer takes the lock, reads the live file again, and only if those bytes parse and differ from the snapshot writes them (a temporary file, fsynced, renamed into place, the directory fsynced). Bytes a process parsed before it took the lock are never written, so a slow reader cannot put an older list back. `apply` writes the snapshot first and the live file second, both under the same lock, so a crash between them leaves the snapshot stricter than the file, never laxer; the next clean reader under the lock replaces it with the live bytes. The daemon, `delphi sources` and a hook each refresh the snapshot this way when they see a clean parse.
   - **When a reject takes effect.** No reader enforces a reject from the live list until it is recorded: the snapshot holds it, or the stale marker is on disk. A reader whose clean parse differs from the snapshot refreshes the snapshot under the lock before it returns a decision. A hook that cannot take the lock within its deadline does not skip the record: before it returns, it writes `operator/trusted-sources.last-good.stale` (no lock needed: a temporary file, fsynced, renamed into place, mode 0600, never through a symlink) holding the hash of the bytes it parsed, and only then enforces the live list. A writer that refreshes the snapshot under the lock from bytes equal to the live file removes the marker. A marker left by a race with a refresh only makes the fallback stricter until the next clean refresh. Nothing asks.
   - **A broken list** (does not parse, or cannot be read): the hook reads the snapshot and denies the hosts it rejects.
   - **A missing list** is an empty policy, as today: nothing is denied while it is absent. Absence suspends the snapshot and never clears it. If the list comes back broken (an editor that deletes, then writes a bad file), the hook still denies what the last good list denied. A list that comes back and parses replaces the snapshot as above; that is how the operator clears old rejects.
   - **Both lost** (the list broken, and the snapshot missing, unreadable, not parsing or marked stale by the marker above, including a snapshot never written): the hook denies every WebFetch, with a reason that says how to repair it (item 4). This is the operator's decision OD-A3-1. A snapshot that parses and rejects nothing is a known-empty policy, not a lost one: every fetch passes.
   **Stated limit:** a reject typed by hand in the same save that breaks the file has never parsed, and is not enforced until the file is fixed. The log is not read for this, because hand edits are not in it.
3. §20 AC 17's clause "An unreadable operator file denies every WebFetch" reads: "With an operator file that does not parse or cannot be read, a WebFetch of a host rejected in the last list that parsed is denied, and any other WebFetch passes with no decision. When no list that parsed can be read either, every WebFetch is denied with a repair line."
4. The brief's `rejected_hosts_line` and the hook's reason tell the cases apart, and each names a repair that works while `apply` refuses the file:
   - Does not parse: "Advisory: the operator's source list (<path>) does not parse (<line>:<column>: <error>); hosts rejected in the last list that parsed are still refused: <hosts>. Fix the file in an editor."
   - Cannot be read: the same, with "cannot be read (<error>)" and "fix its permissions".
   - Both lost: "Denied by Delphi: the operator's source list (<path>) <does not parse | cannot be read> and no earlier list that parsed can be read or is known to be current, so every web fetch is denied until it is fixed. Fix the file in an editor, or move it aside (no file is an empty list)."
   - Missing: no advisory.
   With a list that is broken but recoverable, it no longer says not to fetch.

5. **Delphi's own fetch paths: an inventory that gates the release.** A test enumerates, by a scan of the daemon's sources, every call site that can send a source request (the HTTP client's request builders in the research, validator, recheck, archive and fetch-grant modules, as §12 item 16 enumerates egress paths), and fails when a site is not registered in the inventory or does not call the block check before its first request and before each redirect hop. Each registered entry point (`fact_fetch`'s first request and each redirect hop, corroboration's `rejects`, the validator and held-page rechecks, the archive copy, the host-claim refetch, an S6 one-shot grant) has a test that, with an unparseable and with an unreadable list, refuses before any outbound request (a test client that fails on any request). The test is part of `cargo test --workspace`, so it gates every merge; a release that carries Part F is not tagged until it passes on the release commit.

Nothing asks: a broken file adds no operator step. Only the rare both-lost case denies, and it denies without a prompt.

**OD-A3-1. Both lost. Decided by the operator, 2026-12-18,** who chose the option "Deny all fetches" from the options put to them in the host session: when the list and its last-good snapshot are both lost, WebFetch is denied with a line saying how to repair the list; a rejected host is never let through silently.

### 22.2 Part T: hosts awaiting triage are a list, not cards

**Why.** R4 raises up to 5 `source` cards per research run (`crates/delphi-engine/src/source_triage.rs:15`, `CARDS_PER_RUN`). These are asks that replace no block: untrusted sources are labelled, not refused. Under the operator's rule they go. The rule that trust and reject are the operator's keystroke only (R7) stays: it decides what later counts as trusted.

**Change.**
1. R4 reads, from this amendment: "**R4. Hosts awaiting triage (098-A3).** By default (`[research] triage = \"list\"`) a run raises no card. Hosts that pass R8's thresholds are noted and shown by `delphi sources pending` and as one line in the weekly digest (R9). Each host is the one `source_triage::host_of` gives. An address with a port or a `user@` part is normalized: it is listed by its host name, and the port and user part are dropped and never shown. An address whose host is an IP address or an internal name, or that after IDNA holds a control character or any character other than lower-case letters, digits, `.` and `-`, is rejected and not listed. The ASCII form is shown, with the Unicode form beside it, drawn inert (control and bidirectional characters escaped), only when the two differ, in the pending list and the digest alike. The operator answers an entry with the card's three choices as commands: `delphi sources trust <host> --kind <kind>` (no default kind, R5), `delphi sources reject <host>`, and `delphi sources not-now <host>`, which has the effect of a card's `not_now` answer. `triage = \"cards\"` restores one card of kind `source` per such host, at most 5 per run."
2. **R7 in list mode.** Trust and reject change what later counts as trusted, so in list mode they are written only by `delphi sources` at a terminal. No app endpoint for a list-mode write ships with this amendment: a paired app writes them only by answering a `source` card in `triage = "cards"` mode, as today (§20 R7). A list-mode write from the app is spec 138/151's slice, with its own grant row (GOVERNANCE §5.7). No MCP tool, host-seat tool, relay answer or provisional approver (§5.9, §5.10) can write them. The terminal command asks nothing more, because a typed confirmation defends nothing against a process with the operator's reach (§5.13). `not-now` writes nothing to the operator's file.
 **Cards left from cards mode.** The mode is checked when an answer is committed, not when the card was raised. In list mode a `source` card answer is refused and writes nothing, from any surface, including a card raised in cards mode and answered after the switch. When the daemon starts in list mode it expires every open `source` card, as R8's 14-day expiry does (the host stays noted and appears in the pending list).
3. **R9** gains the line: "<n> hosts await triage: <up to 5 hosts, each with its count>; `delphi sources pending` lists them."
4. The rest of R4 (what a card shows and never shows, where the host comes from) applies to the list too. R5, R6 and R8 are unchanged. §20's card acceptance criteria apply when `triage = "cards"`.
5. **The app.** A pending list in the app's sources view is a requirement for spec 138/151, built there with its own grant row; this amendment's slices do not build it.

**Simpler alternatives considered.** (a) Fall back to the log: rejected, because hand-made rejects are not logged (`apply` is the only logged path). (b) Ask on every unrejected host when the file is broken (revision 1): rejected, because it adds a prompt where nothing was blocked. (c) Remove card mode: it is kept as an opt-in because it is built and tested; removal can follow if nobody turns it on.

**Acceptance criteria**

| AC | Criterion | Test |
| :-- | :-- | :-- |
| 098-A3-1 | With an unparseable list, the hook's answer for a host not in the snapshot's rejects is no decision (empty output), never `allow` or `ask`. | `unparseable_list_passes_an_unrejected_host_with_no_decision` |
| 098-A3-2 | With an unparseable list, a host rejected in the snapshot, and a subdomain it covers, are denied with the usual reason. | `unparseable_list_still_denies_a_host_rejected_in_the_last_good_list` |
| 098-A3-3 | A host rejected in a list that parsed, then removed in a later list that parsed (the snapshot refreshed), then the file broken: the host gets no decision, never `allow`. A host still rejected in the newest list is denied. | `unparseable_list_passes_a_host_unblocked_before_it_broke` |
| 098-A3-4 | An unreadable file (permission denied) behaves as an unparseable one, with its own advisory. A missing file is an empty list with no advisory and leaves the snapshot as it was. Reject, delete the file, write a broken file: the host is denied again. Reject, delete, write a list that parses without it: the host passes. | `unreadable_is_broken_and_missing_suspends` |
| 098-A3-5 | A clean parse whose bytes differ writes the snapshot under the lock, from bytes read under the lock, never through a symlink; a reject typed by hand that parsed once is denied after the file breaks. With the snapshot missing, unreadable or not parsing, every WebFetch is denied with the repair line; a snapshot that parses with no rejects passes every fetch. | `last_good_snapshot_keeps_a_hand_made_reject`, `both_lost_denies_every_fetch_with_a_repair_line` |
| 098-A3-6 | Delphi's own fetch entry points (`fact_fetch`'s first request and each redirect hop, and corroboration's `rejects`) still refuse on an unparseable and on an unreadable list; only source fetches read the block. | `daemon_fetch_still_refuses_on_an_unparseable_or_unreadable_list`; `only_source_fetches_and_corroboration_read_the_block` (unchanged) |
| 098-A3-14 | A reader that parsed an older list and takes the lock after a newer reject was saved writes the newer bytes, never the older. A lock timeout leaves the snapshot as it was, writes the stale marker, and the next clean reader refreshes the snapshot and removes the marker. After a restart the snapshot still denies the reject. | `a_stale_reader_cannot_roll_the_snapshot_back` |
| 098-A3-7a | Recoverable broken list (does not parse, or cannot be read, with a current snapshot): the advisory names the snapshot's rejected hosts and never says not to fetch other hosts. | `rejected_hosts_line_on_a_recoverable_list_names_the_last_good_rejects` |
| 098-A3-7b | Both lost (the snapshot missing, unreadable, not parsing or marked stale): the brief and the hook's reason state that every web fetch is denied and give the repair line. | `rejected_hosts_line_when_both_are_lost_states_the_denial_and_repair` |
| 098-A3-7c | Missing list: no advisory. | `rejected_hosts_line_is_silent_for_a_missing_list` |
| 098-A3-8 | By default a run raises no source card, and only a host past R8's thresholds is listed. | `default_triage_raises_no_card_and_lists_only_hosts_past_r8` |
| 098-A3-9 | `triage = "cards"` raises cards as before. | `triage_cards_mode_raises_cards_as_before` |
| 098-A3-10 | The pending list shows counts only, no page text. An address with a port or user part is listed by its host name only. An IP address, an internal name or a host with a control character is not listed. An IDN host is shown in punycode with its Unicode form beside it, drawn inert, in the pending list and the digest. | `pending_list_shows_counts_and_normalized_hosts_only` |
| 098-A3-11 | `delphi sources not-now <host>` removes it from the list and the digest as a card's `not_now` does, and writes nothing to the operator's file. | `not_now_in_list_mode_matches_the_card_answer` |
| 098-A3-12 | In list mode trust and reject are written by `delphi sources` only: every tool in the golden MCP tool list, a host-seat tool, a relay answer, a provisional approver and any app key are refused, and no app endpoint for a list-mode write exists. In `triage = "cards"` mode an app card answer behaves as today. | `list_triage_writes_only_through_the_terminal` |
| 098-A3-13 | The weekly digest's line names at most 5 hosts with their counts. | `weekly_digest_lists_at_most_five_hosts_awaiting_triage` |
| 098-A3-15 | A hook parses a list with a new reject, cannot take the lock within its deadline, writes the stale marker and denies the host; the file is then broken before any other clean read: every WebFetch is denied with the repair line, the rejected host included. A later clean refresh under the lock removes the marker. | `a_lock_timeout_marks_the_snapshot_stale_before_enforcing` |
| 098-A3-16 | `apply` is interrupted after the snapshot write and before the live write, and the daemon restarts: with the file broken the snapshot denies the host, and the next clean read replaces the snapshot with the live bytes. Interrupted after both writes: the host is denied. | `interrupted_apply_leaves_the_snapshot_stricter_never_laxer` |
| 098-A3-17 | The inventory scan fails on a fixture request site that is not registered, or that does not call the block check before its first request or a redirect hop; each registered entry point refuses on an unparseable and on an unreadable list with zero outbound requests. | `daemon_fetch_inventory_is_complete_and_each_entry_refuses_before_any_request` |
| 098-A3-18 | A card raised in cards mode and answered from the app after the daemon restarts in list mode is refused and writes nothing; open `source` cards are expired at that start. | `a_late_card_answer_in_list_mode_changes_nothing` |

**Hours:** Part F 7-9; Part T 5-7. The app's sources view and any list-mode app write are a spec 138/151 slice, not counted here.

| Slice | Work | Hours |
| :-- | :-- | :-- |
| A3-F1 | Part F: a broken source list, the snapshot fallback, the stale marker, the fetch inventory gate | 7-9 |
| A3-T1 | Part T: source triage as a list | 5-7 |

**Not verified.** Whether the app already shows a pending list; the digest's current format; how R8 holds a `not_now` answer per host today; that every source fetch goes through `fact_fetch` (the module note and its boundary test say so; item 5's inventory checks it before the release); whether `[research] triage` is read only when the daemon starts; that `verify_source::host_of` drops a `user@` part (`source_triage::host_of` drops a numeric port; its user-part handling was not read); which grant today's app card answer checks.

## 23. Erratum 098-E1: in-daemon harness slices after host-first: deferred, none retired (approved 2026-12-21)

**Status:** approved, revision 2a, at `0ad0da31d`. `approved_by: operator (2026-12-21)  # on the operator's words, "approve 098-E1 with the council waiver, merge 1401 when green"`. Recorded by the orchestrator session that holds the operator's turn. Reviewed by cross-family `red-team` reads t_0091, t_0092 and t_0093 (accept); no Council (waived). It approves no build.

**Scope:** tracker states and notes for unbuilt slices of specs 045, 046, 049 and 031. No code and no rule changes. The text of those specs is unchanged.

**Why.** Under §2 item 1 and §3.1, roles run in the host, which handles its own context, tool loading and stop checks. Several October slices improve Delphi's own loop, and their value is now low. A slice is retired only when its producers and consumers are shown to be gone. That was not shown for any slice below, so each is deferred: kept and not started. Compaction (045 H3 with 049 CX2, and 049 CX6) is kept and deferred for app chat (operator, 2026-12-21).

### 23.1 Paths Delphi still runs itself

| Path | Carrier | Writes? |
| :-- | :-- | :-- |
| Council seats (§5) | CLI or API seat in the daemon | not by role; the write restriction is not verified in code (T3 skips Council seats, 045 §3) |
| Panel and red-team seats of other families (§6.2) | `claude`, `agy` or API seat | read-only by role; not checked in code |
| API-key and gateway seats (046 §5) | API dialects | depends on the role; not traced |
| `delphi run`, including `/build` cases (031 §7.1 L6b) | the operator's CLI by default (009 §7B) | yes |
| App chat (`specs/138a`) | daemon; carrier not traced | not traced |

So T7 (API spans only) and T3 for CLI seats each have at least one possible consumer: a `delphi run` build, an API-key seat, or app chat.

### 23.2 Dispositions

| Slice | Disposition | Reason |
| :-- | :-- | :-- |
| 045 H4 phase reasoning | deferred | T7 may apply to API-key seats and app chat (23.1). |
| 045 H5 progressive tools | deferred | App chat and API-key seats carry Delphi's tool list. |
| 045 H6 stop hook for CLI seats | deferred | `delphi run` builds on the operator's CLI and writes (23.1). |
| 045 H7 family overlays | deferred | Foreign seats remain (§6.2, §6.3). |
| 045 H8 trace review | deferred | Delphi-owned traces (Council, `delphi run`, app chat) remain. |
| 045 H9 measure and set defaults | deferred | Scope unchanged: measure H1 to H5, as 045 says. Changing it needs an amendment to 045. |
| 046 S1 Claude flags | **open** | Rows ordered in 23.3; none dropped. |
| 046 S3 agy flags | deferred | agy is still a foreign seat (§6.2). |
| 046 S4 `--plugin-dir` | deferred | That the engine does not load skills by name (031 §7.1 L0, L5) is October text, not shown on `main`; `delphi run` seats could use bundle skills. |
| 046 S5, S6 | deferred | Gateway, Ollama and OpenAI-key seats; no live endpoint to prove them. |
| 046 S7 | deferred | 046 OD-5. |
| 049 CX3 composition | deferred | App chat window; goes with compaction. |
| 049 CX4 handles between seats | deferred | Daemon dispatch and child handoffs (`specs/001` §4, 058 work) were not traced. |
| 049 CX5 session digest | deferred | App chat sessions run in the daemon. |
| 031 L3 skill candidates and patches | deferred | Candidate generation and patch proposals: likely successor is 129 §12's deferred "teaching a skill", not yet specified. Trigger-test check: no replacement shown. |
| 031 L7, L8, L9, L10, L11 | deferred | L6 is built and `delphi run` is live; L9 and L10 cover pack changes served to hosts; L11 is unaffected. |
| 045 H3, 049 CX6 | deferred | Compaction, kept for app chat (operator, 2026-12-21). 049 CX2 stays `superseded`, folded into 045 H3 (049 §7). |

### 23.3 046 S1 rows (the 13 rows `crates/delphi-engine/coverage/claude.cov` marks `planned | S1`)

Already in use, not S1 work: `--disallowedTools` (spec 092 S2d1) and `--permission-prompts` (spec 143 §2.2).

Build first (safety): (1) `--allowedTools`/`--disallowed-tools`, narrowing only; (2) `--restricted`; (3) `--no-chrome`.

Build after those: (4) `--exclude-dynamic-system-prompt-sections`; (5) `--session-id`; (6) `--name`; (7) `--debug`/`--debug-file`; (8) `--include-hook-events`; (9) `--forward-subagent-text`; (10) `--autocompact`, with compaction; (11) `--betas`; (12) `--agent`; (13) `--system-prompt-snapshot`.

No row is dropped. Rows 6, 9 and 12 were proposed for dropping, but no evidence shows them unused by the app or `delphi run`.

### 23.4 Any later retirement

A later retirement of one of these slices is an amendment to its own spec. It carries a consumer table: every reference in code, tests, CI, approved specs and trackers, each with a disposition (removed, replaced by a named section, or cancelled with the operator's words). A slice with no table stays deferred.

### 23.5 Simpler alternatives considered

- **Retire the six that looked moot.** Rejected: no consumer search was shown, and a wrong retirement costs more than a deferral.
- **Leave the tracker as it is.** Rejected: `not-built` slices read as backlog and draw builders to them.
- **An erratum in each of the four specs.** Rejected: four pull requests for one review whose cause is this spec.

### 23.6 Verification plan

1. `delphi forge tracker` shows `deferred`, with a note citing 098 §23, for exactly these: 045 H3, H4, H5, H6, H7, H8, H9; 046 S3, S4, S5, S6, S7; 049 CX3, CX4, CX5, CX6; 031 L3, L7, L8, L9, L10, L11.
2. 045 H3 and 049 CX6 carry the note "kept for app chat (operator, 2026-12-21)".
3. 046 S1 stays `not-built`, and its note lists 23.3's two groups. The rows marked `planned | S1` in `crates/delphi-engine/coverage/claude.cov` are exactly the 13 rows of 23.3 (checked on `main` 2026-12-21). The pull request lists any mismatch and does not merge until it is resolved.
4. `deferred` is a signal to builders and to the orchestrator's slice queue, not a refusal: `delphi forge claim` does not read tracker state (`crates/delphi/src/tracker.rs` `state_unfinished` is used only by the finisher). No check here asserts a claim is refused.
5. No tracker file in this change has `state: superseded`. The diff touches only this spec, `compiled/` and the tracker files named in items 1 to 3.
6. `delphi specs compile` is run and committed; `delphi lint --repo .` passes.
