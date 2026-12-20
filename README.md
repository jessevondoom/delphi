<p align="center">
  <picture>
    <source media="(prefers-color-scheme: dark)" srcset="docs/assets/brand/delphi-lockup-dark.svg">
    <img src="docs/assets/brand/delphi-lockup-light.svg" alt="Delphi" width="320">
  </picture>
</p>

<p align="center"><img src="specs/assets/agents.svg" alt="Six of Delphi's agents: orchestrator, builder, architect, red-team, strategist and scout" width="100%"></p>

# Delphi

**A team of AI agents that works together, remembers what it learns, goes where you work, and grows a knowledge base you can read and cite.**

> Status: pre-1.0, macOS and Linux, one person per install. Latest release: v0.7.3 (`delphi update --dev` installs the latest dev build of `main`, which is built on request and can be behind it). What is proven and what is not: [Status and limitations](#status-and-limitations).

## What is Delphi?

Delphi is a harness for AI agents, in the family of Claude Code and Codex, built for work that has no test suite: research, strategy, business analysis and product decisions. It does not replace your coding agent. It runs beside it and inside it, and gives it, and you, a team, a memory and a library.

A single agent in a single chat has four limits:
- **It works alone,** so nothing checks it.
- **It forgets,** so every session starts from nothing.
- **It lives in one tool.**
- **What it finds out is gone** when the window closes, so it never gets better at your subject.

Delphi is built to remove those four limits:

1. **Agents work together.** Thirteen roles, one of them an orchestrator that coordinates the rest, hand work to one another and check one another. They argue the hard calls in a **Council**, across model families where you have them.
2. **They keep memory and context.** What a role learned on the last task is there for the next one, failed attempts included. Each project has its own layer of context, and a lesson becomes a standing rule only when you approve it.
3. **They live where you work.** The same team, with the same names, memory and knowledge, works in Claude Code, Copilot CLI and Codex, in Delphi's own app and terminal, in a script or a CI job, and on whichever models you have access to.
4. **They grow a knowledge base you can read.** Research, verdicts and decisions are kept with their sources. Each claim carries a status that says how far it can be relied on, and pages are written from those claims. Over time it becomes your own encyclopedia of what you were curious about. With **Xenia**, a team can share it.

One rule sits under all four: **agents ask before they act.** Reading is free. A merge, a new dependency, or anything that leaves your machine shows you a card and waits. If nobody answers, the answer is no.

```
› /research pricing models for developer tools
› @strategist what are our options for the free tier?
› /council Should the free tier be time-limited or feature-limited?
› @architect draft a spec for the winning option
› /build implement specs/011-free-tier.md
```

Delphi is one Rust executable. It needs no server and no account. It uses the AI access you already have:
- an API key;
- a cloud such as Bedrock or Vertex;
- a corporate gateway;
- a local Ollama model;
- your own `claude`, `agy`, `codex` or `copilot` subscription.

It keeps its state in `~/.delphi`, never reads your logins, and writes into a project only what you register or scaffold.

## Why it exists

AI for code has an oracle: a test passes or it does not. Research and strategy have none. Sources disagree, facts go stale, and a confident wrong answer looks the same as a right one. A more capable model does not fix this, because capability is not what is missing. The model has no colleagues, no memory and no library.

People solved the same problem with teams. An expert is someone who has:
- read the sources;
- been argued with by people who disagree;
- kept what held up;
- remembered what went wrong last time.

Delphi gives agents that footing, and keeps a person in charge of what counts as true and of what is allowed to happen.

The claim Delphi makes ([Thesis](docs/thesis.md)):

> Teams make better decisions when every person works from the same *trusted* understanding, and that understanding grows every time anyone does research.

## What you get

### Memory and context: no session starts from zero

A model's context window is its whole world, and it empties when the session ends. Delphi keeps memory outside the model, on your machine, and decides in code what each agent sees.
- **You stop re-explaining.** Your standing context, each project's context and the rules you have approved are loaded at the start of every task, in every tool the team works in.
- **Agents stop repeating mistakes.** After a task, Delphi distils what the role did into a short record: the tools it used, the errors it hit and what fixed them. It does this in code, without a model call. When a similar task starts, the role recalls those records, failed attempts included.
- **Context stays where it belongs.** What is learned in one project stays there until you promote a summary of it. Agents hand each other results and pointers, not transcripts. A task starts from a frozen snapshot of its rules, so prompts stay small and cacheable.
- **You decide what is remembered.**
  - Notes and lessons are staged first.
  - The orchestrator proposes rules from them (`delphi retro list` shows them), and nothing enters an always-loaded prompt until you ratify it.
  - Rule files are capped, so memory never crowds out the task.
  - Text read from outside can never pass itself off as trusted memory.
- **The record cannot be rewritten.** The daemon writes every event to a log that agents can neither read nor change. Memory is derived from that log, not from an agent's account of itself.

### A personal encyclopedia, driven by your curiosity

Every research run, every Council verdict and every decision you resolve adds to a library on your machine. It is written for people, not only for agents:
- **Pages you can read.** For each topic Delphi writes a page from cited claims, marked as generated. You read it in the desktop app's encyclopedia: browse by letter or project, see what is new or changed since you last read it, and add notes in the margin that stay with their passage across later versions.
- **Every sentence can be checked.** A citation opens the claim, its status and the source at the quoted passage. One status ladder runs everywhere: noted, checking, validated, contested, disproved, retired. Code, not a model, decides how far a source is trusted. Being popular, recent or repeated promotes nothing, and you decide which hosts are trusted or rejected.
- **It grows with your questions.** A page offers "Ask a follow-up", "Research this section further" and "Dispute this statement". What you were curious about last month is where the next piece of research starts.
- **It stays yours.** Search runs on your machine, using keywords, local embeddings and a reranker compiled into the release. Pages export as Markdown or PDF.

### A team that shares one baseline: Xenia

Each person runs their own install and their own agent team. A team stays aligned without a shared server:
- **An org bundle** is a directory an organization publishes, so every install starts from the same knowledge, skills, specialists and stated goals.
- **Xenia** is the organization's shared, signed memory. A member publishes a record: a finding, a decision, a gotcha, a how-to. A steward who covers its subject endorses it. Every install checks the signatures itself, so the store's host never has to be trusted. Unendorsed records stay searchable at a lower trust level.
- **What one person learns, everyone can use.** You see it with its signature, its status and who vouched for it. People work alone and stay aligned.

Whether a larger base measurably improves the work is the thing Delphi has to prove. [Status and limitations](#status-and-limitations) says what has been measured so far.

## How it works

```
 you ──┬── Claude Code · Copilot CLI · Codex     (the plugin: @delphi, @strategist, …)
       ├── the desktop app                      (watch, read the encyclopedia, answer cards)
       └── delphi chat · delphi run · relay     (terminal, scripts and CI, email or Telegram)
                          │
                          ▼
              the Delphi daemon, on your machine
   approvals and taint · ratification · an event log agents cannot touch
          │                       │                         │
   seats on model families   memory and context       the library
   Claude, OpenAI, Gemini,   roles, projects,         sources, claims, status,
   local models              rules you ratified       pages  ◄──►  Xenia (your team)
```

### Agents that work together

A role is a job with a manifest: what it may read, write and call, and which skills it can load. Thirteen roles and 66 skills ship with Delphi ([catalog](docs/reference/catalog.md)).

| Work | Roles |
| :-- | :-- |
| Find and check | `scout` surveys sources, `investigator` digs into one question, `validator` checks facts and guards the knowledge base |
| Think and decide | `strategist` turns findings into options, `architect` designs and writes specs, `red-team` attacks the plan, `advocate` speaks for the person using the product |
| Make and deliver | `writer`, `builder`, `messenger` (GitHub and outside services), `administrator` (process and setup), `assistant` (messages and briefs) |
| Coordinate | `orchestrator` |

- **One conversation, many specialists.**
  - The orchestrator breaks the work down, picks the specialist, and passes a structured handoff that says what done looks like.
  - You can address a specialist directly (`@strategist …`).
  - `/solo` keeps a conversation to one agent, and `/quarantine <role>` blocks one.
- **Nobody marks their own work.** The agent that audits a build is never the one that built it, and it runs on a different model family where you have one. In research, the validator re-checks what the scout read. A single question can go to another family in one call.
- **The Council argues before it answers.**
  - `/council <proposition>` puts a hard question to several seats. Each answers blind, then they cross-examine one another.
  - You get a verdict *and* the strongest dissent, copied verbatim by the daemon, not summarized by the arbiter.
  - Seats are spread across model families where you have them, because agreement inside one family is weak evidence; a one-family Council is labelled `homogeneous`.
  - A deadlock becomes a structured choice for you.
- **You can see who is speaking.** Every agent has a name, a badge and a colour, the same wherever it runs.
- **The team can grow.** An org bundle can add its own specialists and skills.

More: [Builds and Councils](docs/guides/builds-and-councils.md) · [Features](docs/features.md) · the memory designs, listed in [Specifications](docs/specifications.md).

### Where it runs

- **Inside the agent tools you already use.** Mention `@delphi` or a role such as `@strategist`, and the host gets that role's full pack: its instructions, its lessons and the project's context. The host can search the knowledge base, ask for sourced research, ask the orchestrator for help and convene a Council. Outside Delphi the default is a **Panel**: the seats are the host's own subagents, and Delphi holds the blind round, the cross-examination rules and the dissent. What the host learns comes back as staged notes.
- **The desktop app.** You watch the team, follow a live Council, read the encyclopedia and the agents' memory, and see what the team produced. Once paired with your terminal, it can answer approval cards and start the work behind its buttons ([guide](docs/guides/desktop-app.md)). On a Mac, running `delphi` opens it: it is becoming Delphi's main window. `delphi chat` is the plain terminal console; the older full-screen console (`delphi chat --full-screen`) is frozen and will be removed.
- **On the models you have.**
  - A seat is a model reached over one path: an API, a cloud, a gateway, a local model, or your own `claude`, `agy`, `codex` or `copilot` program on its subscription.
  - Roles ask for a tier, never a named model.
  - When one model runs out of quota, the next takes over.
  - The daemon records which model actually served each seat, where the carrier reports it.
- **Without you at the desk.** `delphi run "<task>"` does one task headless for a script or CI. `delphi relay` sends approval cards to your email or Telegram and takes your answers.
- **Authority does not travel.** A role served to another tool is instructions, not permission. That tool's own approvals apply, and nothing Delphi returns can approve an action there.

| Tool | How it connects | `@role` reaches the model | Delphi's tools (MCP) | Hooks | Also a model seat | Verified live | Limits |
| :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| Claude Code | plugin (`#stable` channel) | by hook | yes | yes | yes (`claude`) | yes | none known |
| Copilot CLI | the same plugin | by instructions | yes | no | yes (`copilot`) | yes | no web search; as a seat, its own read tools are not offered |
| Codex | the same plugin, or `delphi connect codex` | by instructions | yes | no | yes (`codex`) | yes | no web search or fetch; worker files do not load |
| Antigravity (`agy`) | `delphi connect agy` (a generated plugin) | by hook | yes | yes | yes (`agy`) | partly: hooks probed on agy 1.5.27; the plugin passes agy's strict check | an `agy` seat can stall and is then replaced |
| Gemini CLI | `delphi connect gemini` (an extension) | by instructions | yes | no | no | no (it could not be run in the live check) | not known |

Live checks: Claude Code 2.1.314, Copilot CLI 1.0.105, Codex 0.166.0, agy 1.5.27; scripts in `dev/hosts/`. More: [Using Delphi from other tools](docs/guides/using-delphi-from-other-tools.md) · [Model access](docs/guides/model-access.md) · [Headless runs and CI](docs/guides/headless-and-ci.md) · [Away mode](docs/guides/away-mode.md).

## How Delphi differs

| Compared with | What Delphi adds |
| :-- | :-- |
| A coding agent on its own (Claude Code, Codex, Copilot CLI) | Delphi runs inside it rather than competing with it, and adds:<ul><li>specialists with their own memory;</li><li>a library that outlives the session;</li><li>checks by a different model family.</li></ul> |
| A host's own subagents | A subagent checking its parent is usually the same model family, so agreement means little. Delphi puts the audit and Council seats on other families where you have them, labels a one-family verdict as such, and keeps the dissent verbatim. |
| Agent frameworks (LangGraph, CrewAI and the like) | Those are libraries for building agents. Delphi is a finished harness where the person's authority lives in code:<ul><li>approval cards that default to no;</li><li>taint on anything read from outside;</li><li>nothing learned becomes a rule until you ratify it.</li></ul> |
| Notes, wikis and RAG over documents | Every claim points into its source and carries a status no model can raise. Pages are generated from claims and say so. Trust in a source is decided by code and by you. |
| A shared team workspace | No server to trust. Each install verifies Xenia's signatures itself, and each person keeps their own agents and memory. |

## Install

```sh
gh release download --repo jessevondoom/delphi --pattern install.sh --output - | sh
```

This puts `delphi` and `delphi-ui` in `~/.local/bin` (make sure that directory is on your `PATH`) and, on macOS, the desktop app in `~/Applications`. The installer checks the download against its SHA-256 checksum and then against GitHub's build record for it, which says this repository's release workflow built that exact file. With the [GitHub CLI](https://cli.github.com) signed in (`gh auth login`, or `GH_TOKEN`, which a private repository also needs to download), `gh` verifies the record's signature. Without it, the installer looks the record up on GitHub anonymously and reads it, which does not check its signature. The downloaded program is not run until one of these passes; a release with no record stops the install, and nothing is installed.

Without `gh`, when GitHub holds the release's build record: `curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | sh`. To install on the checksum alone: `curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | DELPHI_SKIP_ATTESTATION=1 sh`. A checksum proves the file arrived intact, but it comes from the same place as the file, so it cannot tell you who built it.

Homebrew, updating, rollback and building from source: [Getting started](docs/getting-started.md#1-install). macOS (Apple silicon and Intel) and Linux (x86_64 and aarch64); no Windows.

## Get started

```sh
delphi
```

Run it from any directory; a git repository is not required. The first time, Delphi creates a workspace, finds the model access you already have (it asks only for what it cannot find), runs a health check, starts its background process (the daemon) and, on a Mac with the desktop app installed, opens the app. Without the app (on Linux, over SSH, or with `--no-app`) it opens `delphi chat`, the terminal console. After that it just opens the same again.

Then try:

| You want to… | Do this |
| :-- | :-- |
| Research a topic | In Claude Code, `@delphi research <topic>`; in `delphi chat`, ask in plain words and approve the card |
| Ask one specialist | `@strategist what are our options for …` |
| Settle a hard decision | `/council <proposition>` in `delphi chat` |
| Find something Delphi knows | the app's Knowledge screen, or `delphi kb search <query>`; nothing leaves your machine |
| Ask a question about your files | Type it in `delphi chat`. `@project/my-app/src/lib.rs` points at a file. |
| Give a project its own context | `delphi project register`, then run `delphi` from that directory |
| Get a design or spec drafted | `@architect draft a spec for …` |
| Have a change built and reviewed | `/build <request>` in `delphi chat` ends with a merge card |
| Watch the team, read the encyclopedia | The desktop app; paired with your terminal it also answers cards ([guide](docs/guides/desktop-app.md)) |
| Review what the team learned | `/decisions` in `delphi chat` for the digest, `delphi retro list` for proposed rules |
| Answer approvals away from your desk | `delphi relay` |
| Run a task from a script or CI | `delphi run "<task>"` |

Delphi builds software only from a written, approved spec ("No Spec, No Build"), so you see what it intends before it touches code. Documents, decks and notes need no spec. Next: [Getting started](docs/getting-started.md) walks one path, a Mac with Claude Code, from install to a first research question, saying what you should see at each step.

## Use Delphi from Claude Code, Copilot CLI or Codex

If you already work in another agent tool, bring the team to it. Install `delphi` first, then add the plugin with the tool's own commands:

```sh
claude plugin marketplace add jessevondoom/delphi#stable && claude plugin install delphi@delphi
copilot plugin marketplace add jessevondoom/delphi#stable && copilot plugin install delphi@delphi
```

Or, simpler, let Delphi run the two commands for you:

```sh
delphi connect claude-code --dry-run    # show the exact commands, the host binary and its checksum; run nothing
delphi connect claude-code              # or `copilot`: show the plan, then run it after you type a confirmation phrase
delphi connect claude-code --update     # later: bring the plugin up to the release you run
delphi connect claude-code --remove     # undo only what Delphi installed
delphi connect codex                    # Codex, Gemini CLI (gemini) and Antigravity (agy): Delphi writes its own files
```

Then, in that tool:

```
› @delphi what do we already know about usage-based pricing?
› @delphi research how three competitors price their free tier
› @strategist which of these options fits our goals?
› @delphi convene a panel: should the free tier be time-limited or feature-limited?
```

Answers arrive under the agent's own name and badge, marked `via delphi`, with their sources and the status of each claim.

**Keep Delphi's daemon running.** Research, Councils and Panels, help requests and anything Delphi keeps for you go through Delphi's background process, the daemon; without it those tools answer `daemon_not_running`. Running `delphi` starts it, and so does `delphi daemon start` (no app or console). `delphi daemon status`, or the daemon line of `delphi status`, says whether it is running. Reading roles, skills, specs and memory works without it.

`connect` needs a terminal and refuses to run from inside an agent. Installing the plugin grants Delphi nothing and changes none of your approvals. `#stable` is the release channel: a branch that moves once per release, so the plugin follows releases and not `main`. The plugin is updated by the tool, not by `delphi update`, and Claude Code does not auto-update a marketplace you added yourself: `delphi update` tells you when the plugin has fallen behind and offers to run `delphi connect <tool> --update`, which brings it up. Restart Claude Code afterwards so it loads the new skill text. The plugin runs `~/.local/bin/delphi`; with a Homebrew install, `connect` offers to link that path. Check the connection with `delphi mcp --check claude-code` (or `copilot`, `codex`). Antigravity and the Gemini CLI connect with `delphi connect agy` and `delphi connect gemini`, which write Delphi's own files for them. Details, removal and the full tool list: [Using Delphi from other tools](docs/guides/using-delphi-from-other-tools.md).

## How safety works

The rules live in code, not in prompts, so a mistaken or manipulated agent has little room to do harm.

- **Three approval tiers.** Green runs without asking (reading, notes, commands your `[exec] allow` rules cover, anything inside the OS sandbox). Amber (commits, other commands) is shown to you. Red (anything outbound, merges, new dependencies, edits to the charter, destructive commands) always asks and is denied if nobody answers. The one advance approval is narrow: for a headless test on macOS you may authorize, at a terminal beforehand, one pinned script that runs sandboxed with the network off.
- **Taint.** Whatever an agent reads from outside carries a trust level, and a step that has read untrusted content cannot write, run commands, call out or dispatch other agents without a Red card.
- **Ratification.** Model access, agent definitions, learned lessons, imported skills and release files arrive as proposals and take effect only when you `/ratify` them.
- **Sources you decide.** You trust or reject a source host from a card or at a terminal. A rejected host gets no request from any research path, and its claims stop counting.
- **Gates you merge yourself.** Changes to the charter, the review rubric, CI and the merge flow merge only with you at a terminal.
- **Separate checkers.** The agent that audits a build is never the one that built it, and a Council's dissent is written by the daemon, not by the arbiter.
- **Advice, not authority, outside.** What Delphi serves to another tool is data. It cannot approve an action there, and what that tool sends back is staged at the lowest trust until you review it.
- **Your repository stays clean.** State lives in `~/.delphi`; builds happen in separate worktrees; an optional OS sandbox (`sandbox-exec` on macOS, `bubblewrap` on Linux) is available.

The charter is [`GOVERNANCE.md`](GOVERNANCE.md) and the review rubric is [`REVIEW.md`](REVIEW.md). [Thesis](docs/thesis.md) explains why Delphi is built this way.

## Documentation

[`docs/`](docs/README.md) is the user documentation.

| For | Read |
| :-- | :-- |
| Your first session | [Getting started](docs/getting-started.md) |
| What it can do | [Features](docs/features.md) · [Thesis](docs/thesis.md) |
| A task | [Model access](docs/guides/model-access.md) · [Builds and Councils](docs/guides/builds-and-councils.md) · [Headless runs and CI](docs/guides/headless-and-ci.md) · [Away mode](docs/guides/away-mode.md) · [Org bundles](docs/guides/org-bundles.md) · [Other tools](docs/guides/using-delphi-from-other-tools.md) |
| Something broken | [Troubleshooting](docs/troubleshooting.md) |
| Every command, key and option | [Console and shell commands](docs/reference/console.md) · [Command reference](docs/reference/cli.md) · [Configuration](docs/reference/config.md) · [Roles and skills](docs/reference/catalog.md) |
| How it is built | [How it works inside](docs/how-it-works.md) · [Specifications](docs/specifications.md) · [`schemas/`](schemas/) |
| What changed, and contributing | [`CHANGELOG.md`](CHANGELOG.md) · [`CONTRIBUTING.md`](CONTRIBUTING.md) · [`AGENTS.md`](AGENTS.md) · [`llms.txt`](llms.txt) |

## Status and limitations

This is an early project built mostly by its own agents under one operator. The honest split (slice by slice: `delphi forge tracker`):

**Built and exercised for real:** install, self-update, rollback and attestation from real releases (`brew install` has not been run by a person); the console on the daemon, the single-agent loop, worktree builds with gates and audit, the model pool with quota failover, and Claude and `agy` harness seats; Councils across model families, run many times on this project's own specs; Panels run from Claude Code; the Claude Code, Copilot CLI and Codex plugins, installed and removed live on one machine (Claude Code 2.1.314, Copilot CLI 1.0.105, Codex 0.166.0); one live round trip each on a Codex and a Copilot seat; local hybrid knowledge search with measured recall; the document readers and writers, `delphi run`, timers, hooks, skill import and export, and `bundle validate`. The operator's go/no-go (three real tasks on a real project) was passed on 2026-10-25.

**Built, but proven only by tests, mocks or a pty:** the full-screen console in real terminals (Terminal.app, iTerm2, Ghostty, tmux, ssh); episodic memory, capture on contact and the digest; the central library, generated pages and the validator; project scopes and promotion; the agent registry; research jobs against the live web; connectors (Drive, Slack, Zoom), never run against the real services; the relay by email or Telegram; live Gemini OAuth; failover to a local Ollama model mid-task; signed releases; org bundles and the Xenia library, with no store run against a real organization. The Gemini CLI extension has not been run against a live Gemini CLI, and `delphi connect agy` has not been run against a live Antigravity session (its plugin passes agy's own strict check).

**Not yet measured:** whether memory, a larger knowledge base or the loop techniques improve results. The harness to measure them exists. Three pre-registered experiments have run. One found no effect from a change to how the orchestrator briefs outside agents. Two compared a Panel with a Council. The first was incomplete. The second did not support treating a single-family Panel as a Council's equal: it reached the same decision in five of six cases, but escalated and objected far less often.

**Approved, partly or not built:** role extensions that teach a built-in role an organization's craft, recoverable compaction and the rest of the context-management work, the Librarian role, Xenia phases 2 and 3, ambient watches and rewind. Federation, a direct OpenAI API driver and multi-terminal auto-spawn are deferred. Spec by spec: `delphi forge tracker`.

**Other limits:** git repositories only for builds; one operator per install; no Windows; harness seats are governed by each provider's terms for automated use of a subscription; CJK PDFs without a ToUnicode map read as empty and there is no OCR; the reranker was trained on MS MARCO, whose data terms you should weigh before commercial distribution.

## Development

Run the three gates before committing (details in [`CONTRIBUTING.md`](CONTRIBUTING.md)):

```sh
cargo test --workspace --locked
cargo clippy --workspace --all-targets --locked -- -D warnings
cargo run -q --locked -p delphi -- lint --repo .
```

Build only against an `approved` spec, one slice per pull request preferred (a trial, reviewed 2026-11-25, lets a busy PR carry several slices of the same spec; see [CONTRIBUTING.md](CONTRIBUTING.md)). When running the binary in a scratch setting always pass `--home <tmpdir>`: bare `delphi` and `delphi init` create a real workspace under `~/.delphi`. The repository layout is in [How it works inside](docs/how-it-works.md#repository-layout).

## License

[MIT](LICENSE). Delphi launches your own `claude`, `agy`, `codex` and `copilot` programs and never reads or stores their logins; each provider's terms govern automated use of a subscription.
