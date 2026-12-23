# Northwind Research Collective (fictional) bundle

A **fictional** organization built for the `specs/041` S4 scale test of the agent registry and router: 80 specialist
agents across 10 domains of a research, strategy and product team. No real company, person or product is meant.

- `agents/`: 80 short specialist agents, each running as one of Delphi's canonical roles (`[agents.*] role`).
- `bundle.toml`: the registry keys of every agent (`domain`, `summary`, `tags`, `not_for`) and the `[domains]` table.
- `evals/routing-tasks.json`: 50 operator-style task descriptions, each with a **suggested** specialist. The
  suggestions are pre-labels for the operator to confirm or correct; they are not ground truth.

Some agents are near neighbours on purpose (pricing strategist, pricing analyst, revenue forecaster; fact-checker and
claims-substantiation reviewer; launch monitor and media monitor), so the routing set has hard cases.

It carries no knowledge, skills, behavior, hooks, credentials or permission grants.
