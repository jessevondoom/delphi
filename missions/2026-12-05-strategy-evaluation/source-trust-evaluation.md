# Is it worth blocking untrusted sites? (Athena, 2026-12-05)

The operator's lean: include untrusted sites, and have the operator triage each source as **trust once**, **trust this source** or **reject**, so research is as usable as possible without source taint, and the trusted list grows as a continuous improvement loop.

## What actually blocked the day-1 run

Two different things get called "blocking untrusted sites". Today's run hit only the second.

1. **Untrusted sites from search results are already included.** Of the three sources the run kept, two (Hall & Partners, a strategy-toolkit site) are on no trusted list. They were fetched, read, quoted and kept as `noted` (spec 098 §7.5 item 7a; acceptance (b): "a run over sources that are not on the trusted list keeps them as **noted**"). Trust shows in the claim's status, not in whether the page is read.
2. **What was refused: addresses the scout made up.** All 9 refusals were URLs that no search returned and no list names (McKinsey ×4, Emerald ×3, INFORMS, openinnovation.eu). The scout recalled them from model memory. The daemon fetches only the per-run **observed set**: trusted hosts plus what the search provider returned.

## Why keep the second block (the egress rule)

The 7a rule is not about source quality; it is about **what leaves the machine**. A URL the model writes is an outbound message the model controls: the path and query can carry anything the scout has seen, and the scout sees the knowledge base, private material included (the operator's 2026-11-25 ruling lets every model route see the whole KB). Under a prompt injection from a page it read earlier, or a plain confusion, a made-up URL is the cheapest way to exfiltrate. The red-team asked for 7b (following links) to be rejected for the same reason, and the operator kept it off. Search-result URLs are chosen by the engine, not the model, which is why they pass.

Recommendation: **keep the egress block, but stop it costing research.** Two cheap fixes, one spec amendment (098 §7.5 or 112):

- **Recall through search.** When the scout wants a page it remembers, it searches for it (title plus `site:` host); a hit puts the URL in the observed set and the fetch then passes. Today it fetched blind and got nine refusals.
- **A refused fetch costs no step** (or a fraction), and the scout's brief says plainly which addresses it may fetch. A run should not end on `step_budget` having read four pages.

An operator-approved fetch of a specific URL (a card listing the addresses the scout wanted) is also safe under the authority rules, since the operator sees the exact URL. Batch it at the end of a run ("the scout wanted 9 addresses; fetch them in a continuation?") rather than interrupting.

## The operator's triage: yes, and most of it is already designed

The three choices map onto parts that exist or were planned:

| Choice | What it does | Exists? |
| :-- | :-- | :-- |
| **Trust once** | This one source (this URL, this capture) counts as an operator-vetted origin for its claims; the host is not added | No. Closest: `/validate`, which works on claims, not sources. New. |
| **Trust this source** | Add the host to `$DELPHI_HOME/operator/trusted-sources.toml` (kind, licence, reuse), so every later run treats it as trusted, reads it first and may refetch it | The operator list is designed (spec 028 §10.3, unioned with the shipped default list of 28 hosts, read fresh at each job); the file does not exist yet on this install, and `delphi sources add <host>` was "a later slice", not built. |
| **Reject** | `block = true` for the host: later runs skip it, and its claims stop counting as an origin (like a retracted source) | `block = true` is designed in the same file; the claim-side effect is new. |

**It does not create taint, because the operator raises the trust and content never does.** "Content read from outside cannot raise its own trust" (spec 001 §5) holds; this is the operator's act of validating a source, which spec 028 already names ("Adding a source is the operator's act of validating it"). Agents may *suggest* a host for the list (with its record), and never add one.

**How it grows the trusted list (the loop):**

1. Each research run ends with a **triage card**: the sources it kept that no list names, grouped by host, each with what code knows (claims kept, quotes verified, contested or disproved, how often the host has appeared before, licence).
2. The operator answers per host: trust once, trust this source, reject. No answer means `noted`, as today.
3. Trusted hosts move up the ladder: read first (rung 2), refetchable, counted as trusted origins in corroboration.
4. **For the team (the operator's real goal):** the operator list is exactly what an **org bundle** should carry. A host one teammate trusts reaches every install through the bundle, signed, and Xenia keeps it current. This is the first concrete, frequent thing for Xenia to carry in the team pilot.
5. Measure it: share of kept claims from trusted hosts per week; triage answers per week; claims later disproved by host (a trusted host with disproved claims is flagged for review).

**Risks, with guards:**

- **Rubber-stamping**, the thesis's own falsifier ("operators accept the baseline without reading it"). Guard: triage by host with evidence counts, not one URL at a time; a host needs some kept, quote-verified claims before "trust this source" is offered; show disproved counts.
- **Triage fatigue.** Guard: batch at the end of a run, only hosts seen twice or more by default, unanswered stays `noted`.
- **A trusted host goes bad** (domain sold, content farm). Guard: the existing recheck of sources older than 30 days, and a disproved-claims tripwire per host.
- **Team scope.** A host one person trusts is not trusted by the org until it is in the bundle; personal and org lists stay separate.

## Proposed next step

One spec amendment rather than a new spec: **"Source triage and recall-through-search"**, amending 028 §10.3 (build the operator list, `delphi sources trust|trust-once|reject <host>`, the end-of-run triage card in the console and the app, agent suggestions) and 098 §7.5 (recall through search, refused fetches cost no step). Draft for the operator's review; a red-team pass on the egress half before approval, since it touches what leaves the machine.

## Done today

- `[research.limits]` raised in the main workspace's config: steps 10/40/80 (was 5/15/30), pages 5/12/24 (was 3/6/10), `job_secs` 1500 (was 600). Backup: `config.toml.bak-2026-12-05-before-research-limits`. Doctor parses it. Whether the daemon reads it per job or at start is not confirmed; restart it if the next run still stops at 15 steps.
- Bridged jobs left at their defaults, as the operator asked: `auto` for summaries, validation, session summaries and consolidation; `pages` defaults to `manual` (a page build nobody asked for needs `pages = "auto"` and `[library.pages] auto_rebuild = true`).
