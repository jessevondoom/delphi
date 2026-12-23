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

The operator's review is applied: [what was decided](DECISIONS.md), and [fixes that belong elsewhere](FOLLOW-UPS.md).

### Authority and approvals

What Delphi may do by itself, what it must ask the operator, and how the operator answers.

- [Security posture and authority invariants](authority/01-posture-and-invariants.md): Parity with the host agent, the clean daemon environment, the standing-limits reminder, operator hooks and the invariants that tests pin. Card tiers and answers are in approvals-and-cards; daemon start at login is in workspaces/daemons.
- [Approval tiers, cards and answers](authority/02-approvals-and-cards.md): The Green/Amber/Red tiers, answering a card at a terminal, by relay or provisionally, and away mode. State the current terminal rule: later amendments reverse earlier ones. Answering in the app is in app/driving-from-the-app.
- [Headless runs, timers and pre-authorized tests](authority/03-unattended-work.md): Work with no operator present: delphi run, timers, ambient watch, rewind, and the pinned scripts an operator ratifies for a run. Attended answers are in approvals-and-cards.

### Trust, taint and privacy

How Delphi marks where text came from and how private it is, and what those marks change.

- [Taint, provenance and launching a turn](trust/01-taint-and-launch.md): The provenance tiers, what taint gates, and what a launched process may hold: the plan object, the launcher, the talk-only reader and the per-carrier launch refusals. What the orchestrator reads and plans from is in planning-over-untrusted-text.
- [What the orchestrator may read and plan from](trust/02-planning-over-untrusted-text.md): Wider context by retrieval, child results as labelled data, turn ceilings, and what a tainted turn may start or dispatch. Later errata reverse much of 24.15. The launcher and plan object are in taint-and-launch.
- [Private, internal and confidential](trust/03-sensitivity-labels.md): The sensitivity labels, how they are inherited, where they are enforced, and the private-read mark. Trust tiers are in taint-and-launch.

### The agents

Who the agents are, how each one works, how work reaches them and how they speak.

- [Roles, manifests and the registry](agents/01-roles-and-manifests.md): The manifest and skill formats, the role registry, role extensions, and the fleet including the administrator, assistant, advocate and librarian. Working methods are in working-methods; routing is in the-orchestrator; the validator is in knowledge/validation-and-confidence.
- [How the architect, strategist and other roles work](agents/02-working-methods.md): Working rules in the charters: premise checks, divergent options, the larger rethink, capture steps and baseline hygiene. Red-team finding dispositions are in specs-and-review/red-team-reads.
- [The orchestrator: routing, briefing and delegation](agents/03-the-orchestrator.md): Reading the task, mentions and aliases, delphi route, the escalation ladder, task graphs and worktrees, handoffs, done contracts and open inquiry. Who may write what is in host-worker-reach.
- [Names, badges, headers and personas](agents/04-identity-and-display.md): Role IDs, themes, faces, colours, the name pool, the one-header rule, and core personas with their switch. Relay lines on messages are in messages-between-agents.
- [Messages between agents and sessions](agents/05-messages-between-agents.md): The message envelope, relay, presence, the message store and delivery between host sessions on one machine. The two Xenia tiers are in sharing/xenia; claims and shared machine resources are in building-delphi.
- [What a role's worker may read and write](agents/06-host-worker-reach.md): Tool policy for role workers in a host, read floors, worktree reads, authorship, the bound commit, and the guard on spec writes and sandbox launches. Generating the worker files is in hosts/packs-and-hooks.

### Working from a host

How Delphi serves Claude Code, Copilot, Codex, Antigravity and other tools.

- [Where agents run, and the MCP server](hosts/01-host-first-and-mcp.md): The host-first rule and its inside exceptions, the builder in the host, host parity, and the MCP server's tools, help requests, proposals and toggle. How the server finds its project is in workspaces/projects; research sources are in knowledge/sources-and-triage.
- [The plugin, the launch path and delphi connect](hosts/02-plugins-and-connect.md): The plugin marketplace, the stable launch path, connecting a host, and keeping connected hosts current. Installing Delphi itself is in install/install-and-update.
- [What differs by host](hosts/03-host-differences.md): Adapters, instruction files and live checks for each host, with Antigravity and Copilot as first-class hosts. The same CLIs used as model seats are in models/carriers.
- [Role packs, worker files and session hooks](hosts/04-packs-and-hooks.md): Compact packs, budgets, the pack-cost check, role-named workers, just-in-time skills, the team card, and the start, prompt and end hooks. The forge's block in the brief is in building-delphi/claims-and-finishing.

### Models, carriers and tools

How Delphi reaches models, chooses between them, pays for them and gives them tools.

- [Choosing a model, and failing over](models/01-routing.md): Prompt representation, model classes, assignment, calibration, grades and failover. Quota readings used in routing are in quota-and-spend.
- [Quota meters and session spend](models/02-quota-and-spend.md): Live quota for every carrier, what a host session has spent, limits in both units, and usage monitoring. The standing consent and its cap for foreign seats are in council/panels-and-foreign-seats.
- [Access, credentials and the tool bridge](models/03-access-and-tools.md): Endpoints and credentials, driving a subscription CLI, the harness tool bridge, connectors and the shell tool. Launch refusals for untrusted text are in trust/taint-and-launch.
- [The carrier contract and each CLI](models/04-carriers.md): One contract and one probe for every carrier, and the coverage of Claude, Antigravity, OpenAI-style APIs, Codex and Copilot as seats. The same tools as hosts are in hosts/host-differences.
- [The turn loop, context and single-turn calls](models/05-turns-and-context.md): Loop techniques, compaction and handles, conversation context, passages not sent twice, and the one-prompt, one-answer call through a harness. The limits on text the operator must trust are in the trust book.

### Councils and Panels

How several specialists deliberate and return one ruling.

- [The Council](council/01-the-council.md): The three-round protocol run by the daemon, readable second rounds, who sat and who was heard, cost, the tail, the ruling and the scorecard. Panels run from a host are in panels-and-foreign-seats.
- [Panels and seats from other families](council/02-panels-and-foreign-seats.md): The host-run Panel, ask_family jobs, progress, standing consent and its cap, clocks and retries, and the checkout guard. Required spec reviews are in the specs-and-review book.

### Specs, approval and review

When work needs a spec, how a spec becomes approved, and how work is reviewed.

- [The spec gate and the current set](specs-and-review/01-spec-gate-and-current-set.md): No Spec, No Build and its three classes, the opt-in for outside projects, and compiling, showing and numbering specs. The artifact prompt log is in memory-and-learning/work-records.
- [Writing and approving a spec](specs-and-review/02-approving-a-spec.md): The spec-to-build handoff with criteria mapped to tests, review evidence, model families, waivers and approval records. How the red-team read itself runs is in red-team-reads.
- [Red-team reads and cross-family review](specs-and-review/03-red-team-reads.md): The red-team seat, review of a pull request with read tools and tests, what a read must report, the disposition of every finding, and the accepted-risk log. What counts as approval is in approving-a-spec.

### Building Delphi

How sessions claim, build, test and merge work in this repository.

- [Merging to main](building-delphi/01-merging.md): delphi merge, the queue, gate-changing paths, rollups, slice quotes, generated files, refusals and cleanup. What CI runs is in tests-and-ci; the machine-wide merge lane is in the-shared-machine.
- [Tests and CI](building-delphi/02-tests-and-ci.md): What CI runs and where, macOS runs, runner failures, retry-once and deterministic tests, and delphi ci why. Merge rules that read CI results are in merging.
- [Claims, preflight, finish and the tracker](building-delphi/03-claims-and-finishing.md): Claiming a slice or a task key, tracker files, the local gate, the finisher, preflight and sync, the forge brief, coordination notes and the stop check. CPU, builds and worktree cleaning are in the-shared-machine.
- [Sharing one machine: builds, lanes and worktrees](building-delphi/04-the-shared-machine.md): The coordination practice, the merge lane, the heavy-work register, load-aware build slots, forge status and cleaning merged worktrees. Messages between sessions are in agents/messages-between-agents.

### Knowledge and research

How Delphi researches, checks, stores and shows what it knows.

- [Running a piece of research](knowledge/01-running-research.md): Who runs research, the scout's method, search engines and setup, host-led research, the research record, routing and progress. Which sources may be reached is in sources-and-triage.
- [Reaching sources: connectors, triage and failed fetches](knowledge/02-sources-and-triage.md): The source ladder, the operator's connectors searched by closeness, triage of new hosts, and source health after failed fetches. Judging what a source is worth is in validation-and-confidence.
- [The validator and the confidence ladder](knowledge/03-validation-and-confidence.md): The validator role, source classes, ratified facts, statuses, vetted and substantiated, audits and roll-back, and reviewing held research. Checks on a page's citations are in pages.
- [The library: sources, captures and pictures](knowledge/04-the-library.md): Sources, claims, immutable text captures and anchors, retraction lookup, archived copies, citation chaining, and picture licences. Pages built from them are in pages.
- [Pages: search, summary and topic pages](knowledge/05-pages.md): Pages seeded from research, built from evidence packs, checked and refreshed, and read in the app's encyclopedia. The stored evidence is in the-library.
- [Search and retrieval](knowledge/06-retrieval.md): The hybrid index, ranking and reranking, the single retrieval service, labels in results, recall across projects and read counts. The golden set that gates changes is in memory-and-learning/evals.

### Memory, learning and records

What Delphi remembers, how it improves, how that is measured, and the record of work.

- [Agent memory](memory-and-learning/01-memory.md): Memory scopes, the frozen snapshot and its caps, episodes, the provisional tier, findings, consolidation, recall, host notes, and lessons that follow a role across projects. The index is in knowledge/retrieval.
- [Learning and teaching](memory-and-learning/02-learning.md): The two learning layers, training mode, lesson cards, teaching and unteaching, and learning signals. Experiments and scores are in evals.
- [Experiments, benchmarks and the golden set](memory-and-learning/03-evals.md): The training experiments, harness benchmarks, evidence conventions, and the retrieval golden set with its gate. Training mode's own rules are in learning.
- [Records of work, artifacts and documents](memory-and-learning/04-work-records.md): The exchange record, session outcomes and recaps, the change log, the artifact prompt log and capture, and reading and making documents and charts. The spec gate's classes are in specs-and-review/spec-gate-and-current-set.

### Workspaces, projects and daemons

What a project and a workspace are, and the daemon that serves them.

- [Projects: identity, scaffold, moves and resolution](workspaces/01-projects.md): Project registration, read and write paths, the scaffold, promotion, moved projects and relink, and how a host session's project is found. Daemons and workspaces are in daemons.
- [The daemon, one per workspace](workspaces/02-daemons.md): The client-daemon protocol, one daemon and one driver seat per workspace, discovery and switching, start at login, and the error log. The clean environment and the single starter are in authority/posture-and-invariants.

### The desktop app

The app that is the operator's main interface.

- [The app's boundary, key and grants](app/01-app-boundary-and-grants.md): What the app is and how it is built, pairing, proving the key, grants and how they widen, updates and the consent action. Grants for driving work are in driving-from-the-app.
- [Driving work from the app](app/02-driving-from-the-app.md): Answering cards, sending turns, starting and stopping work, live status, the app cache and closing a mission. Later parity work is in app-actions; how the screens look is in screens.
- [The app's other actions and hardening](app/03-app-actions.md): The actions added for parity with the console, research cards, review and ratification controls, and hardening. The parity checklist itself is in terminal/chat-and-retirement; settings are in app-settings.
- [Settings and ratification in the app](app/04-app-settings.md): Reading and changing every config.toml key from the app, the one writer, and ratifying staged changes. The look of the panel is in screens.
- [Screens: chat, decisions, councils and work output](app/05-screens.md): The app's layout and visual language, each panel, conformance to the prototype, host connect controls, and the decision record behind the decisions view. Daemon calls and authority are in the neighbouring chapters.

### The terminal, and the frozen console

The line-mode chat that stays, and the console that is due for removal.

- [delphi chat and retiring the console](terminal/01-chat-and-retirement.md): The live line-mode terminal, what bare delphi opens, the freeze, and the parity gate and checklist for deletion. How a terminal answer to a card works is in authority/approvals-and-cards.
- [Frozen: the console and narrator windows](terminal/02-frozen-console-design.md): The Ink console's layout, chat, narrator, epic threads and redesign, kept only until ui/ is deleted. The live daemon protocol is in workspaces/daemons.
- [Frozen: links, panes, search pages and rendering](terminal/03-frozen-console-panes.md): The reader, monitoring panes, visual language, contrast, renderer, wireframes, and the knowledge window as the console shows it, kept only until ui/ is deleted. Live search and pages are in the knowledge book.

### Installing and updating

Getting Delphi onto a machine, keeping it current and knowing it is healthy.

- [Releases, install and update](install/01-install-and-update.md): File ownership zones, channels, signing, release notes, private distribution, the app in the release, and the update state machine and its exit states. Host plugins are in hosts/plugins-and-connect.
- [First run, setup and capabilities](install/02-first-steps.md): A tester's first install, onboarding, routine startup, the bridge offer, clear failure answers and the capabilities map. The installer's mechanics are in install-and-update.

### Sharing between people and installs

How trusted knowledge, skills and behaviour move between installs and organisations.

- [Xenia: federation, trust and records](sharing/01-xenia.md): The federation planes, the two tiers, identities and rosters, freshness, signing and the record schema. Messages between sessions on one machine are in agents/messages-between-agents.
- [Org bundles: format, trust and use](sharing/02-bundles.md): The bundle layout and manifest, provenance levels, adoption and precedence, and how org context reaches roles. Making and shipping a bundle is in authoring-and-exchange.
- [Making bundles, and outside plugins and skills](sharing/03-authoring-and-exchange.md): Authoring, signing, distributing and evaluating a bundle, shipped vectors, skill import and export, and third-party plugins and MCP servers. Delphi's own host plugin is in hosts/plugins-and-connect.
