# Features

What Delphi can do, feature by feature. The [README](../README.md) is the short version.

## Builds you can trust

`/build <request>` creates a worktree, lets the Builder work under *No Spec, No Build*, runs your `test_command` and `check_command` as gates, has a different agent audit the exact commit, and ends with a merge card (or a pull request). `/build --optimistic` lets the build decide its own edits, records each as a provisional decision, and refuses to merge until you have reviewed them (`/decisions`, then `/merge`). Epics are shown as named threads of work with the critical path highlighted.

## Councils

`/council <proposition>` runs three rounds (blind answers, cross-examination, verdict) across seats on different model families. A deadlock becomes a structured decision for you; a Council can be raised to a higher tier but never lowered to save money; and it ends in next steps (`/follow` starts them in the full-screen console). With org bundles, `--lenses` gives each seat one of your team's perspectives to argue from.

## The desktop app and the terminal

On a Mac, `delphi` opens the **desktop app**: it shows what agents said, read and recorded, a Council as it deliberates, the knowledge base and its pages, what the team produced, and each agent's manifest. Paired with your terminal, it can also answer approval cards and start and stop work ([the desktop app](guides/desktop-app.md)). `delphi chat` is the plain terminal console; the older full-screen console (`delphi chat --full-screen`) is frozen and will be removed.

## Knowledge search

`delphi kb search` (or the desktop app's Knowledge screen) combines keyword matching (so `[REV-SEC-04]` still hits exactly), a local embedding search and a reranking pass that reads the best few results with your question. Two small models (about 146 MB) are compiled into release builds and run on your machine; nothing is sent anywhere. It indexes `context/`, `specs/`, `missions/`, agent memory, agents and skills, refreshes on every search, and returns `path#L10-L40` pointers. `delphi kb serve` offers the same search as a read-only local HTTP API.

## Documents and charts, no extra dependencies

Agents can read PDF, Word, Excel, PowerPoint, CSV, HTML, JSON/YAML/TOML, notebooks, mail, calendars, RTF, ODF, epub, images, archives and SQLite queries (`read_doc`), and write HTML pages, reports, decks, spreadsheets, charts, diagrams and archives, each with a provenance sidecar, using code in the repository itself.

## Working while you are away

- **`delphi run "<task>"`** does one task headless by a written policy (Red only through a test authorization you made beforehand at a terminal, never a merge), stops at "ready to merge", and exits with a code scripts can read: 0 ok, 1 gates failed, 2 card denied, 3 budget, 4 infrastructure, 5 an optimistic build awaits review.
- **`delphi relay`** mails approval cards to you (email or Telegram) and takes your replies, with a TOTP step-up for anything sensitive.
- **Timers** wake a role later. **Operator hooks** run your commands on events, or as vetoes; they can only watch or refuse.

## Models and seats

Roles ask for a tier (`fast`, `workhorse`, `frontier`), never a named model. A **seat** is a model reached over one path:

| Path | What it is | Credentials |
| :-- | :-- | :-- |
| `api` | Anthropic or Gemini API directly | keychain / Secret Service, env, or a command |
| `cloud` | AWS Bedrock (SigV4) or Google Vertex | `aws:<profile>`, `gcloud-adc` |
| `gateway-native`, `gateway-compat` | a corporate gateway or any OpenAI-compatible endpoint; also a loopback Ollama with `credential = "none"` | OAuth2 device code / PKCE, or none |
| `harness` | your own `claude` (Claude Code), `agy` (Antigravity), `codex` (Codex CLI) or `copilot` (GitHub Copilot CLI) program as a subscription seat | the program's own login; Delphi never reads it |

Harness seats get Delphi's tools through a bridge, so approvals stay Delphi's. An `agy` seat starts untrusted until `delphi endpoints test --probe` has watched the gate hold on the installed version; only then can it act as a Builder. The **model pool** keeps models in preference order; when one is out of quota the next takes over (saving state first and staying with the same model maker), a task waits rather than failing when none is left, and a weaker substitute needs your confirmation. `delphi models` shows where each stands. `delphi capabilities` records what each installed CLI offers on this machine (connectors, plugins, skills) so the orchestrator knows what is really available. The loop around the model gets mechanical help too: nudges when an agent repeats itself, budget notes and a verification gate before "done".

## Org bundles and sharing

An **org bundle** is a directory an organization publishes so every install starts from the same knowledge, skills, agents and stated goals; it is a superset of a Claude Code plugin ([guide](guides/org-bundles.md)).

- **Using one:** `delphi bundle add <dir or file.xbundle>` re-checks it (signature and publisher continuity included), shows what it brings, installs it and makes its knowledge searchable (`delphi kb search <words> --bundle org/name`). Vector caches are used only if they match your embedder and pass a spot check. `list`, `remove`, `update`, `rollback` and `gc` complete the set. The spec you are about to approve lists any goals or decisions of your bundles that it cites and that no longer stand.
- **Publishing one:** `bundle init`, `distill` (the writer drafts knowledge from your specs and Council verdicts into a staging directory), `validate --report`, `sign` (at a terminal) and `package` (a reproducible `.xbundle`).
- **Plugins in and out:** `bundle import <plugin dir>` converts a Claude Code plugin (hooks, commands and `bin/` never run; MCP servers become inert declarations), `export --claude-plugin | --agents-md | --marketplace` goes the other way, and `add --from-marketplace` fetches only a pinned commit.
- **Xenia**, the signed org-level memory store: signed-record validation, roster chain, a hardened store clone and sync, standing, endorsements and tombstones, and a publish gate are built. `delphi xenia join|sync|status` and the signing commands (`publish`, `endorse`, `dispute`, `withdraw`, …) each sit behind a card you answer at a terminal; admin ceremonies (`xenia admin …`) need a person to type a code over the exact bytes. No store has been run against a real organization.
- **Many specialists:** an agent registry lets an organization scale to hundreds of specialist agents without growing the orchestrator's context; it is built but off by default (`[routing] registry = "auto"`), and `delphi route "<task>"` shows which agent it would pick. **Coming:** bundle "role extensions" that teach a built-in role a company's craft (approved, not built).

## The wider team

Besides the orchestrator, builder, architect, red-team, strategist and scout, the fleet has a **writer**, an **investigator**, a **validator**, a **messenger** (GitHub and external services) and three more:

- **Administrator:** system mapping, delivery methods and the Council's parliamentarian. It structures a deadlock into a clean decision card for you and does not vote.
- **Assistant:** triages messages, prepares meeting briefs and ingests threads and transcripts, with everything it reads held at untrusted taint.
- **Advocate:** speaks for the person using the product, from human-centered design and usability heuristics.

Which roles you talk to directly, and which only the orchestrator may dispatch, is your choice: `/solo` locks a conversation to one agent, and `/quarantine <role>` blocks one. The catalog of every role and skill is [reference/catalog.md](reference/catalog.md).

## Setup and operations by conversation

Ask the **administrator** to diagnose an endpoint, a connector or a failed gate, or to register and scaffold a project. Read-only diagnostics run on their own. Anything that changes setup shows you an action card first. Sovereign actions (ratifying, signing, authenticating) are never done for you; Delphi tells you the command.

## Memory that carries over

Specialist agents keep distilled **episodic memory** of past work (tool patterns, fixes, research findings), harvested only from tasks that mattered and retrieved when a similar task starts. Memory stays inside the machine and the role's scope; promotion into shared rules still needs your ratification.

## Delphi from your other coding agents

Claude Code, Copilot CLI, Codex, Antigravity and Gemini CLI can borrow Delphi's roles, specs, memory, knowledge base, research and Councils over MCP, installed as a plugin or with `delphi connect` ([guide](guides/using-delphi-from-other-tools.md)). Answers arrive labelled `via delphi` with their sources and knowledge status. `delphi mcp --check <host>` says whether a host is connected.

`delphi connect` automates the plugin install. `delphi connect claude-code --dry-run` shows the exact commands, the host binary it found and its checksum. `delphi connect claude-code` and `delphi connect copilot` run the commands after you type a confirmation phrase at a terminal, and `--remove` undoes only what Delphi added. It refuses to run from inside an agent or without a terminal. `delphi connect codex`, `delphi connect agy` and `delphi connect gemini` write Delphi's own files for those tools.

## A console that adapts to your terminal

The full-screen console picks a palette for dark or light terminals and for custom tints such as Solarized Light, keeping text at WCAG AA contrast and role colours distinct, down to 16 colours ([visual language](console-visual-language.md)); `delphi chat` prints plain lines with no colour.

## Learning without memory poisoning

Lessons, rules, config changes and imported skills all arrive as proposals and take effect only when you `/ratify` them; rules the orchestrator proposes after a mission wait for you in `delphi retro list`. Always-loaded rule files stay small. Cheap capture of staged notes (`delphi learn`) and a **training mode** (`delphi train validate|plan|run`) with research and code cases, truth packs, a blinded jury and a report measure whether a change in prompts or models actually helps.

## Untrusted text gates what leaves, not what stays

Reading untrusted text (a web page, held library text, a vendored file) no longer takes an agent's tools away, and every role's knowledge search returns held text and research material, labelled. What the agent writes on this machine afterwards still goes through, but each file is marked with the taint it was written at (the mark follows the file into later missions and copies) and a `wrote after untrusted text: …` notice appears in the console. Anything that would leave the machine (a web request, a connector write, a push) is a Red card showing the full payload, which only you can approve at the console and no permission mode waives. A tainted agent is still refused files the host runs outside the sandbox (`build.rs`, `.envrc`, `.github/**`, `.cargo/config*` and the like), the network (its commands run only in the sandbox, with the network off), and the promotion paths (heuristics, REVIEW, lessons, skills).

## Diagnostics

`delphi doctor [--fix]` checks the install; `delphi status`, `missions`, `sessions`, `tools` and `changelog` show what is going on; errors, panics and (opt in) debug detail go to one redacted, size-capped log (`delphi logs`, `DELPHI_LOG=debug`) and `delphi debug bundle` packs it up for a bug report.
