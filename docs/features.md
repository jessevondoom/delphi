# Features

What Delphi can do, feature by feature. The [README](../README.md) is the short version.

## Builds you can trust

`/build <request>` creates a worktree, lets the Builder work under *No Spec, No Build*, runs your `test_command` and `check_command` as gates, has a different agent audit the exact commit, and ends with a merge card (or a pull request). `/build --optimistic` lets the build decide its own edits, records each as a provisional decision, and refuses to merge until you have reviewed them (`/decisions`, then `/merge`; [`specs/015`](../specs/015-provisional-decisions.md)). Epics are shown as named threads of work with the critical path highlighted ([`specs/005g`](../specs/005g-epic-threads.md)).

## Councils

`/council <proposition>` runs three rounds (blind answers, cross-examination, verdict) across seats on different model families. A deadlock becomes a structured decision for you; a Council can be raised to a higher tier but never lowered to save money; and it ends in next steps that `/follow` starts ([`specs/003`](../specs/003-collaboration-and-council.md)). With org bundles, `--lenses` gives each seat one of your team's perspectives to argue from.

## Two windows, a decisions pane, and a change log

The console is where you work. The **desktop app** is where you watch: a read-only window that never spends money and changes nothing. It shows what agents said, read and recorded, a Council as it deliberates, the knowledge base, what the team produced, and each agent's manifest ([the desktop app](guides/desktop-app.md)). The terminal's second window, the narrator, is retired.

## Knowledge search

`delphi kb search` (or `/search`) combines keyword matching (so `[REV-SEC-04]` still hits exactly), a local embedding search and a reranking pass that reads the best few results with your question. Two small models (about 146 MB) are compiled into release builds and run on your machine; nothing is sent anywhere. It indexes `context/`, `specs/`, `missions/`, agent memory, agents and skills, refreshes on every search, and returns `path#L10-L40` pointers. `delphi kb serve` offers the same search as a read-only local HTTP API. The **knowledge window** in the narrator ([`specs/028`](../specs/028-knowledge-window.md), [`043`](../specs/043-knowledge-window-search-page-and-growing-corpus.md)) is a plain search page with a best match; its *expand* mode researches a topic on the web, stores the result as readable markdown and lets the corpus grow with use (built, not yet run live). See [`specs/004`](../specs/004-memory-and-coaching.md).

## Documents and charts, no extra dependencies

Agents can read PDF, Word, Excel, PowerPoint, CSV, HTML, JSON/YAML/TOML, notebooks, mail, calendars, RTF, ODF, epub, images, archives and SQLite queries (`read_doc`), and write HTML pages, reports, decks, spreadsheets, charts, diagrams and archives, each with a provenance sidecar, using code in the repository itself ([`specs/095`](../specs/095-documents-and-dataviz.md)).

## Working while you are away

- **`delphi run "<task>"`** does one task headless by a written policy (Red only through a spec 092 authorization, never a merge), stops at "ready to merge", and exits with a code scripts can read: 0 ok, 1 gates failed, 2 card denied, 3 budget, 4 infrastructure, 5 an optimistic build awaits review ([`specs/016`](../specs/016-headless-run.md)).
- **`delphi relay`** mails approval cards to you (email or Telegram) and takes your replies, with a TOTP step-up for anything sensitive ([`specs/014`](../specs/014-relay-and-away-mode.md)).
- **Timers** wake a role later ([`specs/017`](../specs/017-timers.md)). **Operator hooks** run your commands on events, or as vetoes; they can only watch or refuse ([`specs/018`](../specs/018-operator-hooks.md)).

## Models and seats

Roles ask for a tier (`fast`, `workhorse`, `frontier`), never a named model. A **seat** is a model reached over one path ([`specs/009`](../specs/009-model-access-and-auth.md)):

| Path | What it is | Credentials |
| :-- | :-- | :-- |
| `api` | Anthropic or Gemini API directly | keychain / Secret Service, env, or a command |
| `cloud` | AWS Bedrock (SigV4) or Google Vertex | `aws:<profile>`, `gcloud-adc` |
| `gateway-native`, `gateway-compat` | a corporate gateway or any OpenAI-compatible endpoint; also a loopback Ollama with `credential = "none"` | OAuth2 device code / PKCE, or none |
| `harness` | your own `claude` (Claude Code) or `agy` (Antigravity) CLI as a subscription seat | the CLI's own login; Delphi never reads it |

Harness seats get Delphi's tools through a bridge, so approvals stay Delphi's ([`specs/020`](../specs/020-harness-tool-bridge.md), [`021`](../specs/021-harness-cli-features.md)). An `agy` seat starts untrusted until `delphi endpoints test --probe` has watched the gate hold on the installed version; only then can it act as a Builder. The **model pool** keeps models in preference order; when one is out of quota the next takes over (saving state first and staying in the same family, [`specs/035`](../specs/035-failover-without-a-driver.md)), a task waits rather than failing when none is left, and a weaker substitute needs your confirmation. `delphi models` shows where each stands. `delphi capabilities` records what each installed CLI offers on this machine (connectors, plugins, skills) so the orchestrator knows what is really available ([`specs/038`](../specs/038-capabilities-map.md)). The loop around the model gets mechanical help too: nudges when an agent repeats itself, budget notes and a verification gate before "done" ([`specs/045`](../specs/045-harness-loop-techniques.md), first slice built).

## Org bundles and sharing

An **org bundle** is a directory an organization publishes so every install starts from the same knowledge, skills, agents and stated goals; it is a superset of a Claude Code plugin ([`specs/022`](../specs/022-xenia-sharing-overview.md) to [`027`](../specs/027-bundle-authoring-distribution-and-evaluation.md)).

- **Using one:** `delphi bundle add <dir or file.xbundle>` re-checks it (signature and publisher continuity included), shows what it brings, installs it and makes its knowledge searchable (`delphi kb search <words> --bundle org/name`). Vector caches are used only if they match your embedder and pass a spot check. `list`, `remove`, `update`, `rollback` and `gc` complete the set; `/org` shows them in the console. The spec you are about to approve lists any goals or decisions of your bundles that it cites and that no longer stand ([`specs/026`](../specs/026-team-alignment-and-strategist-integration.md)).
- **Publishing one:** `bundle init`, `distill` (the writer drafts knowledge from your specs and Council verdicts into a staging directory), `validate --report`, `sign` (at a terminal) and `package` (a reproducible `.xbundle`).
- **Plugins in and out:** `bundle import <plugin dir>` converts a Claude Code plugin (hooks, commands and `bin/` never run; MCP servers become inert declarations), `export --claude-plugin | --agents-md | --marketplace` goes the other way, and `add --from-marketplace` fetches only a pinned commit.
- **Xenia**, the signed org-level memory store ([`specs/011`](../specs/011-xenia-trust-model.md), [`012`](../specs/012-xenia-record-schema.md)): signed-record validation, roster chain, a hardened store clone and sync, standing, endorsements and tombstones, and a publish gate are built. `delphi xenia join|sync|status` and the signing commands (`publish`, `endorse`, `dispute`, `withdraw`, …) each sit behind a card you answer at a terminal; admin ceremonies (`xenia admin …`) need a person to type a code over the exact bytes. No store has been run against a real organization.
- **Coming:** a registry that lets an organization scale to hundreds of specialist agents without growing the orchestrator's context, and bundle "role extensions" that teach a built-in role a company's craft ([`specs/041`](../specs/041-agent-registry-routing-and-role-extensions.md), approved, not built).

## The wider team

Besides the orchestrator, builder, architect, red-team, strategist and scout, the fleet has a **writer**, an **investigator**, a **validator**, a **messenger** (GitHub and external services) and, since [spec 067](../specs/067-fleet-expansion-administrator-assistant-advocate.md), three more:

- **Administrator:** system mapping, delivery methods and the Council's parliamentarian. It structures a deadlock into a clean decision card for you and does not vote.
- **Assistant:** triages messages, prepares meeting briefs and ingests threads and transcripts, with everything it reads held at untrusted taint.
- **Advocate:** speaks for the person using the product, from human-centered design and usability heuristics.

Which roles you talk to directly, and which only the orchestrator may dispatch, is your choice ([`specs/063`](../specs/063-agent-fleet-behaviors-and-dynamic-orchestration.md)): `/solo` locks a conversation to one agent, and `/quarantine <role>` blocks one. The catalog of every role and skill is [reference/catalog.md](reference/catalog.md).

## Setup and operations by conversation

Ask the **administrator** to diagnose an endpoint, a connector or a failed gate, or to register and scaffold a project ([`specs/069`](../specs/069-workspace-administration-and-operator-assistance.md)). Read-only diagnostics run on their own. Anything that changes setup shows you an action card first. Sovereign actions (ratifying, signing, authenticating) are never done for you; Delphi tells you the command.

## Memory that carries over

Specialist agents keep distilled **episodic memory** of past work (tool patterns, fixes, research findings), harvested only from tasks that mattered and retrieved when a similar task starts ([`specs/065`](../specs/065-episodic-traces-and-agent-long-term-memory.md)). Memory stays inside the machine and the role's scope; promotion into shared rules still needs your ratification.

## Delphi from your other coding agents

Claude Code, Copilot CLI and Codex can borrow Delphi's roles, specs, memory, knowledge base, research and Councils over MCP, installed as a plugin from this repository's marketplace ([guide](guides/using-delphi-from-other-tools.md)). Answers arrive labelled `via delphi` with their sources and knowledge status. `delphi mcp --check <host>` says whether a host is connected.

`delphi connect` automates the plugin install. `delphi connect claude-code --dry-run` shows the exact commands, the host binary it found and its checksum. `delphi connect claude-code` and `delphi connect copilot` run the commands after you type a confirmation phrase at a terminal, and `--remove` undoes only what Delphi added. It refuses to run from inside an agent seat or without a terminal. Codex is not yet supported by `connect`; use the manual commands ([`specs/074`](../specs/074-stable-launch-path-and-delphi-connect.md)).

## A console that adapts to your terminal

The console picks a palette for dark or light terminals and for custom tints such as Solarized Light, keeping text at WCAG AA contrast and role colours distinct, down to 16 colours ([`specs/073`](../specs/073-console-adaptive-contrast-and-dual-mode-palette.md), [visual language](console-visual-language.md)).

## Learning without memory poisoning

Lessons, rules, config changes and imported skills all arrive as proposals and take effect only when you `/ratify` them; rules the orchestrator proposes after a mission wait in `/retro`. Always-loaded rule files stay small. Cheap capture of staged notes (`delphi learn`) and a **training mode** (`delphi train validate|plan|run`) with research and code cases, truth packs, a blinded jury and a report measure whether a change in prompts or models actually helps ([`specs/031`](../specs/031-layered-learning-and-training-mode.md), [`037`](../specs/037-training-experiments-quality-and-efficiency.md)).

## Untrusted text gates what leaves, not what stays

Since [`specs/145`](../specs/145-taint-gates-what-leaves-local-writes-after-untrusted-text-proceed-marked.md) (GOVERNANCE §4.3, ratified 2026-11-29), reading untrusted text (a web page, held library text, a vendored file) no longer takes an agent's tools away, and every role's knowledge search returns held text and research material, labelled. What the agent writes on this machine afterwards still goes through, but each file is marked with the taint it was written at (the mark follows the file into later missions and copies) and a `wrote after untrusted text: …` notice appears in the console. Anything that would leave the machine (a web request, a connector write, a push) is a Red card showing the full payload, which only you can approve at the console and no permission mode waives. A tainted agent is still refused files the host runs outside the sandbox (`build.rs`, `.envrc`, `.github/**`, `.cargo/config*` and the like), the network (its commands run only in the sandbox, with the network off), and the promotion paths (heuristics, REVIEW, lessons, skills).

## Diagnostics

`delphi doctor [--fix]` checks the install; `delphi status`, `missions`, `sessions`, `tools` and `changelog` show what is going on; errors, panics and (opt in) debug detail go to one redacted, size-capped log (`delphi logs`, `DELPHI_LOG=debug`) and `delphi debug bundle` packs it up for a bug report ([`specs/039`](../specs/039-error-log.md)).
