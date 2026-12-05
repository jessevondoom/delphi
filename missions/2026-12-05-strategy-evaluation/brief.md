# Brief (Athena, stage 0)

## The question

What high-level strategy gives Delphi the best chance of mattering, given that its plumbing (many CLIs, shared context) is not novel? Is the current path right, needing only refinement, or is there a better one?

## What the operator said today (2026-12-05)

- A quick survey found many projects already run several native CLIs with shared memory or cross-model councils (Memorix, Cipher, agent-work-mem, AIPass, Chorus, agent-council, the-llm-council, ai-jury, Amicus, Vibe Kanban, Orkestra; OpenAI's official Codex plugin for Claude Code, 2026-03-30). Multi-CLI context is commodity.
- The operator's read: Delphi's real differentiator is **research and strategy work**, which it has optimised for all along, and they want to lean into it. Software-building benefits are welcome, not the point.
- A second differentiator they named: **operator visibility into agent context and memory, in a human-usable way.**
- They want strategy evaluation itself to become a proper Delphi feature (a panel with different assumptions from the Council, possibly interactive).

## Delphi as it stands (from the repo, 2026-12-05)

- **Thesis** (`docs/thesis.md`): "Teams make better decisions when every person works from the same trusted understanding, and that understanding grows every time anyone does research." Judge changes by trust, compounding, alignment, honest uncertainty.
- **Shape:** one Rust executable + Ink console + read-only desktop app; one operator per install, no server; 13 roles, 66 skills; plugins for Claude Code, Copilot CLI, Codex; Council (blind, cross-examined, verbatim dissent, cross-family); knowledge base with a trust ladder (noted → validated → contested → disproved → retired), local hybrid search; org bundles + Xenia (signed knowledge moving between installs); "agents ask before they act".
- **Build effort:** ~3,400 commits and 153 specs since 2026-10-20, by one operator directing agents. Heavy governance (No Spec No Build, gates, authority invariants, merge flow).
- **Proven live:** install/update, console, builds with gates, model pool failover, Councils across families (many times, on Delphi's own specs), plugins installed live, local search recall, the operator's go/no-go of three real tasks (2026-10-25).
- **Proven only by tests or mocks:** research jobs against the live web, the library/validator, episodic memory and digest, connectors (Drive, Slack, Zoom), relay, org bundles and Xenia against a real organisation.
- **Not measured:** whether memory, a larger knowledge base or loop techniques improve results. Three pre-registered experiments: one null (orchestrator briefing); Panel vs Council: a single-family Panel matched the decision 5/6 but objected and escalated far less.

## Evidence against the research/strategy claim (read this before ideating)

- Three scout research runs in `research/topics/` on strategy subjects (2026-11-17/18: how strategy agents are designed; LLM strategy-agent evidence; how expert strategists think) all ended **"No claim could be drawn from the sources read"**: empty KB, fetches failing on arXiv PDFs and publisher pages, step budgets running out. The flagship research loop has not yet produced a usable result on the operator's own strategy questions.
- The thing Delphi says it is for (trusted, compounding research) is the least live-proven part; the most proven parts are generic harness plumbing.
- Most dogfooding has been building Delphi itself, i.e. software work.

## Constraints and standing operator decisions

- One operator per install; no server, no shared login (a deliberate choice, revisited 2026-10-28 and confirmed).
- No signed Mac apps, ever. The app is meant to become the primary human interface (answering Red cards, watching work).
- Limits are expressed as tokens, never money; deterministic work belongs in code, not models.
- Authority is never widened: agents ask, outside content never raises its own trust.
- Built by one person directing agents: capacity is the binding constraint, and agent hours are cheap but operator attention is not.

## Unknowns (do not guess these; the panel should turn them into questions)

- Is Delphi meant to be a business (sold, funded), an open-source project seeking adoption, a tool for the operator's own employer or team, or a personal instrument? Who is the first real user other than the operator?
- Time horizon and how much more operator time is available.
- Whether "team" in the thesis means an existing team the operator belongs to.
- What success looks like in 6 and 12 months.
