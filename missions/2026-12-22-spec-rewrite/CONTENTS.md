---
id: rewrite-contents
title: "The rewritten specs: contents"
author: orchestrator
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite]
---

# The rewritten Delphi specs

A draft. The specs in `specs/` stay in force until the operator approves these.

### Authority and approvals

What Delphi may do by itself, what it must ask the operator, and how the operator answers.

- [Security posture and authority invariants](authority/01-posture-and-invariants.md): Parity with the host agent, the clean daemon environment, the standing-limits reminder, operator hooks and the invariants that tests pin. Card tiers and answers are in approvals-and-cards; daemon start at login is in workspaces/daemons.
- [Approval tiers, cards and answers](authority/02-approvals-and-cards.md): The Green/Amber/Red tiers, answering a card at a terminal, by relay or provisionally, and away mode. State the current terminal rule: later amendments reverse earlier ones. Answering in the app is in app/driving-from-the-app.
- [Headless runs, timers and pre-authorized tests](authority/03-unattended-work.md): Work with no operator present: delphi run, timers, ambient watch, rewind, and the pinned scripts an operator ratifies for a run. Attended answers are in approvals-and-cards.

### Trust, taint and privacy

How Delphi marks where text came from and how private it is, and what those marks change.

- [Taint, provenance and launching a turn](trust/01-taint-and-launch.md): The provenance tiers, what taint gates, and what a launched process may hold: the plan object, the launcher, the talk-only reader and the per-carrier launch refusals. What the orchestrator reads and plans from is in planning-over-untrusted-text.
- What the orchestrator may read and plan from (not written yet)
- [Private, internal and confidential](trust/03-sensitivity-labels.md): The sensitivity labels, how they are inherited, where they are enforced, and the private-read mark. Trust tiers are in taint-and-launch.

### The agents

Who the agents are, how each one works, how work reaches them and how they speak.

- Roles, manifests and the registry (not written yet)
- [How the architect, strategist and other roles work](agents/02-working-methods.md): Working rules in the charters: premise checks, divergent options, the larger rethink, capture steps and baseline hygiene. Red-team finding dispositions are in specs-and-review/red-team-reads.
- The orchestrator: routing, briefing and delegation (not written yet)
- Names, badges, headers and personas (not written yet)
- Messages between agents and sessions (not written yet)
- What a role's worker may read and write (not written yet)

### Working from a host

How Delphi serves Claude Code, Copilot, Codex, Antigravity and other tools.

- Where agents run, and the MCP server (not written yet)
- [The plugin, the launch path and delphi connect](hosts/02-plugins-and-connect.md): The plugin marketplace, the stable launch path, connecting a host, and keeping connected hosts current. Installing Delphi itself is in install/install-and-update.
- [What differs by host](hosts/03-host-differences.md): Adapters, instruction files and live checks for each host, with Antigravity and Copilot as first-class hosts. The same CLIs used as model seats are in models/carriers.
- Role packs, worker files and session hooks (not written yet)

### Models, carriers and tools

How Delphi reaches models, chooses between them, pays for them and gives them tools.

- Choosing a model, and failing over (not written yet)
- [Quota meters and session spend](models/02-quota-and-spend.md): Live quota for every carrier, what a host session has spent, limits in both units, and usage monitoring. The standing consent and its cap for foreign seats are in council/panels-and-foreign-seats.
- Access, credentials and the tool bridge (not written yet)
- The carrier contract and each CLI (not written yet)
- [The turn loop, context and single-turn calls](models/05-turns-and-context.md): Loop techniques, compaction and handles, conversation context, passages not sent twice, and the one-prompt, one-answer call through a harness. The limits on text the operator must trust are in the trust book.

### Councils and Panels

How several specialists deliberate and return one ruling.

- [The Council](council/01-the-council.md): The three-round protocol run by the daemon, readable second rounds, who sat and who was heard, cost, the tail, the ruling and the scorecard. Panels run from a host are in panels-and-foreign-seats.
- Panels and seats from other families (not written yet)

### Specs, approval and review

When work needs a spec, how a spec becomes approved, and how work is reviewed.

- [The spec gate and the current set](specs-and-review/01-spec-gate-and-current-set.md): No Spec, No Build and its three classes, the opt-in for outside projects, and compiling, showing and numbering specs. The artifact prompt log is in memory-and-learning/work-records.
- [Writing and approving a spec](specs-and-review/02-approving-a-spec.md): The spec-to-build handoff with criteria mapped to tests, review evidence, model families, waivers and approval records. How the red-team read itself runs is in red-team-reads.
- [Red-team reads and cross-family review](specs-and-review/03-red-team-reads.md): The red-team seat, review of a pull request with read tools and tests, what a read must report, the disposition of every finding, and the accepted-risk log. What counts as approval is in approving-a-spec.

### Building Delphi

How sessions claim, build, test and merge work in this repository.

- [Merging to main](building-delphi/01-merging.md): delphi merge, the queue, gate-changing paths, rollups, slice quotes, generated files, refusals and cleanup. What CI runs is in tests-and-ci; the machine-wide merge lane is in the-shared-machine.
- [Tests and CI](building-delphi/02-tests-and-ci.md): What CI runs and where, macOS runs, runner failures, retry-once and deterministic tests, and delphi ci why. Merge rules that read CI results are in merging.
- Claims, preflight, finish and the tracker (not written yet)
- Sharing one machine: builds, lanes and worktrees (not written yet)

### Knowledge and research

How Delphi researches, checks, stores and shows what it knows.

- Running a piece of research (not written yet)
- Reaching sources: connectors, triage and failed fetches (not written yet)
- The validator and the confidence ladder (not written yet)
- The library: sources, captures and pictures (not written yet)
- Pages: search, summary and topic pages (not written yet)
- [Search and retrieval](knowledge/06-retrieval.md): The hybrid index, ranking and reranking, the single retrieval service, labels in results, recall across projects and read counts. The golden set that gates changes is in memory-and-learning/evals.

### Memory, learning and records

What Delphi remembers, how it improves, how that is measured, and the record of work.

- Agent memory (not written yet)
- [Learning and teaching](memory-and-learning/02-learning.md): The two learning layers, training mode, lesson cards, teaching and unteaching, and learning signals. Experiments and scores are in evals.
- [Experiments, benchmarks and the golden set](memory-and-learning/03-evals.md): The training experiments, harness benchmarks, evidence conventions, and the retrieval golden set with its gate. Training mode's own rules are in learning.
- Records of work, artifacts and documents (not written yet)

### Workspaces, projects and daemons

What a project and a workspace are, and the daemon that serves them.

- Projects: identity, scaffold, moves and resolution (not written yet)
- [The daemon, one per workspace](workspaces/02-daemons.md): The client-daemon protocol, one daemon and one driver seat per workspace, discovery and switching, start at login, and the error log. The clean environment and the single starter are in authority/posture-and-invariants.

### The desktop app

The app that is the operator's main interface.

- The app's boundary, key and grants (not written yet)
- Driving work from the app (not written yet)
- The app's other actions and hardening (not written yet)
- Settings and ratification in the app (not written yet)
- Screens: chat, decisions, councils and work output (not written yet)

### The terminal, and the frozen console

The line-mode chat that stays, and the console that is due for removal.

- delphi chat and retiring the console (not written yet)
- Frozen: the console and narrator windows (not written yet)
- Frozen: links, panes, search pages and rendering (not written yet)

### Installing and updating

Getting Delphi onto a machine, keeping it current and knowing it is healthy.

- Releases, install and update (not written yet)
- First run, setup and capabilities (not written yet)

### Sharing between people and installs

How trusted knowledge, skills and behaviour move between installs and organisations.

- Xenia: federation, trust and records (not written yet)
- Org bundles: format, trust and use (not written yet)
- Making bundles, and outside plugins and skills (not written yet)
