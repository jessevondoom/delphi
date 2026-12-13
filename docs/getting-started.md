# Getting started

This page takes one path: a Mac with Claude Code. It ends with a first research question asked from Claude Code and kept in Delphi's knowledge base. Linux works too (x86_64 or aarch64, without the desktop app); Windows is not supported. Using another tool? See [Other ways in](#other-ways-in) at the end.

## 1. Install

```sh
gh release download --repo jessevondoom/delphi --pattern install.sh --output - | sh
```

The installer checks the download twice: against its SHA-256 checksum, and against GitHub's build record for it, which says the file was built by this project's release workflow. With the [GitHub CLI](https://cli.github.com) signed in (`gh auth login`, or a `GH_TOKEN`; a private repository needs it to download at all), `gh` verifies the record's signature. Without `gh`, when GitHub holds the release's build record, `curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | sh` looks the record up anonymously and reads it (its signature is not checked on your machine). The downloaded program is not run until one of these passes; otherwise the installer stops and installs nothing.

If neither works (a release with no build record, or GitHub cannot be reached), you can install on the checksum alone, with `curl -fsSL https://github.com/jessevondoom/delphi/releases/latest/download/install.sh | DELPHI_SKIP_ATTESTATION=1 sh`. The trade-off: a checksum proves the file arrived intact, but it comes from the same place as the file, so it cannot tell you who built it.

What you should see: `Checksum OK.`, then `Attestation OK (built by the release workflow).` (with `gh`) or `Build record found: ...` (without it), then the install. It puts `delphi` and `delphi-ui` in `~/.local/bin` and the desktop app in `~/Applications/Delphi.app`. If `~/.local/bin` is not on your `PATH`, it prints the line to add to your shell profile. Then it asks whether to run `delphi` now; you can say yes, or run it yourself in step 2.

Check it: `delphi --version`.

Other install options:

- `install.sh` takes `--dir <dir>` (or `DELPHI_INSTALL_DIR`), `--version vX.Y.Z`, `--no-setup` (do not offer to run `delphi`) and `--no-app` (or `DELPHI_NO_APP=1`: leave out the [desktop app](guides/desktop-app.md)).
- Homebrew, while the repository is public: `brew tap jessevondoom/delphi https://github.com/jessevondoom/delphi && brew install delphi`. Nobody has run this by hand yet.
- [From source](#from-source), below.

## 2. Run `delphi`

```sh
delphi
```

Run it from any directory; a Git repository is not needed. The first time, Delphi:

1. creates a workspace under `~/.delphi/workspaces/` (it writes nothing into the directory you are in);
2. looks for model access. If it finds none, it runs a guided setup that finds your `claude` program (and `agy`, if you have it) and asks only for what it cannot find. See [Model access](guides/model-access.md);
3. runs a health check (`delphi doctor`) and offers to fix what it can;
4. opens the desktop app. The terminal prints `opened the Delphi app on workspace "default"; delphi chat is the terminal interface`.

The app is a window on the team: who is working, the knowledge base and its pages, and what was produced ([guide](guides/desktop-app.md)). `delphi` also starts Delphi's background process, the daemon, which keeps running after the terminal closes; step 4 explains why that matters.

`delphi` runs `delphi chat`, a plain terminal console, instead of the app when the app is not installed (it is macOS only, so always on Linux) or when there is no display (over SSH, for example). You can always run `delphi chat` yourself. Run `delphi setup` later if you skipped model setup.

## 3. Connect Claude Code

```sh
delphi connect claude-code --dry-run   # optional: show the exact commands it would run, and run nothing
delphi connect claude-code
```

Run this in a normal terminal, not from inside Claude Code: `connect` refuses to run inside an agent. It shows its plan (the two `claude plugin` commands, the `claude` program it found and its checksum) and asks you to type a confirmation phrase. Then it adds Delphi's plugin from the `#stable` channel, which follows releases, and offers to install colours for the roles in Claude Code.

What you should see: both commands reported as run. Check it:

```sh
delphi mcp --check claude-code
```

It should say `configured` and `launchable: yes`; if not, it prints the command that fixes it. Then start a new Claude Code session so it loads the plugin (restart Claude Code to be sure).

Installing the plugin grants Delphi nothing and changes none of your Claude Code approvals.

## 4. Keep the daemon running

Research, Councils and Panels, help requests and anything Delphi keeps for you all go through the daemon. Without it, those tools answer `daemon_not_running`. Reading roles, skills, specs and memory works without it.

`delphi` (step 2) starts it. To start it without opening the app or a console:

```sh
delphi daemon start
```

To tell whether it is running, `delphi daemon status`, or `delphi status`, whose daemon line says `not running` when it is not.

## 5. Ask a first research question

In Claude Code:

```
› @delphi research how three competitors price their free tier
```

What you should see: Claude Code calls Delphi's research tool (it may ask your permission first, as for any tool). Claude Code searches the web itself and hands the pages back to Delphi, which keeps the sources and the claims read from them. The answer is labelled with the agent's badge and name and `via delphi`, lists its sources, and marks each claim as noted (not yet validated). At a terminal, `delphi research topics` lists what was kept and `delphi research show <topic-id>` prints one topic.

**If a Claude subscription is your only model access:** Delphi's own research runner needs a model it can send one question at a time, and a subscription used through `claude` does not give it one, so research keeps nothing. Run `claude setup-token`, then `delphi bridge setup claude`; it says first that these calls spend your subscription's quota. See [Troubleshooting](troubleshooting.md#every-endpoint-is-a-harness).

More to try in Claude Code:

```
› @delphi what do we already know about usage-based pricing?
› @strategist which of these options fits our goals?
› @delphi convene a panel: should the free tier be time-limited or feature-limited?
```

## 6. Answer the cards

Anything beyond reading asks you first, with a card. In `delphi chat`:

| Key | Meaning |
| :-- | :-- |
| `/y` | approve once |
| `/a` | approve similar actions for this task (Amber cards only) |
| `/n` | reject |
| `/d` | show the card's full payload |

Red cards (outbound calls, merges, new dependencies, destructive commands) always ask, and an unanswered card is a no after `[hitl] approval_timeout_sec` (600 seconds by default). A paired desktop app shows cards too ([guide](guides/desktop-app.md)). In Claude Code, Claude Code's own approvals apply.

## Building software

Delphi builds software only from an approved spec ("No Spec, No Build"), so a first build takes longer than a first question: ask the architect to draft a spec, read it, approve it, then build against it. In `delphi chat`:

```
› @architect draft a spec for the retry ladder
› /build implement specs/011-retry.md in @project/my-project
```

`/build` works in a throwaway worktree, runs your tests and checks as gates, has a second agent audit the exact commit, and ends with a card asking you to merge. [Builds and Councils](guides/builds-and-councils.md) walks through one. Builds need a Git repository.

**Projects.** A project is a registered directory, not necessarily a Git repository. `delphi project register` records it and writes only a small `.delphi-project` marker; `delphi project init` (asks first, or `--yes`) adds `specs/`, `plans/`, `context/`, `research/`, `work/` and a generated `_index.md`, creating only what is missing. Inside a project you see its context and the shared knowledge; outside any registered project, the default project is active.

## More about research

Each research run searches the trusted sources first, reads a few pages, and leaves a research record (a topic). What is kept is decided by code, never by a model:

- **Sources go to the library.** A page whose trusted-list entry allows reuse in full under an open licence has its text kept, with its pictures where each picture's own licence allows; any other page is kept as a pointer (its address and record, no text).
- **Claims are noted.** Each claim read out of a page, with the quote that supports it, becomes a library claim marked noted, not validated.
- **A weak source** (a host the validator's lists call weak) is kept as a pointer only and never counts as corroboration; with `[validator] weak_sources = "off"` it is not kept at all. A journal page counts only if its DOI is registered to a publisher at doi.org; a failed lookup is a no.
- **Registered project:** the record is kept in the project's own `research/topics/` and its claims are scoped to the project.
- **Continue a topic:** `delphi research continue <topic-id> [--note <text>]` asks the topic's question again, searches for what the record did not find, and does not re-read a page whose content has not changed. The desktop app's pages offer the same.
- **Due topics:** a topic is due when its newest run is older than `[research] refresh_days` (90 by default), or when a source it rests on has changed or been retracted. `delphi research topics --due` lists them with the reason. Nothing runs again until you or an agent asks: a run spends tokens and reaches the network.
- **Pages held by older versions** under `local/pending/web/` or a project's `research/web/` are still there; `/validate` in `delphi chat` lists and decides them.

In `delphi chat`, ask for research in plain words; the agent raises a card before a run starts.

## Look around, and keep it healthy

A **mission** is one piece of work: its own budget, notebook, knowledge and log. `delphi chat` opens today's mission or the one you name. `/new` starts a fresh conversation inside the same mission without losing the notebook or the knowledge.

| To | Run |
| :-- | :-- |
| see the live team in a window | the desktop app ([guide](guides/desktop-app.md)) |
| see the workspace, daemon, models and mission at a glance | `delphi status` |
| check the workspace and fix what is fixable | `delphi doctor --fix` |
| see which models are usable, exhausted or cooling down | `delphi models` |
| see your spend | `/usage` in `delphi chat` |
| reopen an earlier mission | `delphi missions`, then `delphi chat --mission <id>` |

## Updating

1. `delphi update --check` shows what an update would do.
2. `delphi update` downloads and verifies the newest release, replaces `delphi`, `delphi-ui` and the desktop app, refreshes the built-in agents, skills and themes (a file you changed is never overwritten; a changed default arrives as a proposal for you to accept), and restarts a running daemon.
3. If it says the Claude Code plugin is behind, it offers to run `delphi connect claude-code --update`; say yes, or run it yourself later.
4. Restart Claude Code so it loads the new skill text.

`delphi update --rollback` undoes an update. `delphi release` says whether your build is a signed release.

## From source

You need Rust 1.85 or newer (the repository pins a toolchain in `rust-toolchain.toml`):

```sh
cargo build --release                      # target/release/delphi (the daemon is `delphi __core`)
cd ui && npm ci && npm run build           # optional: ui/dist/delphi-ui, the older full-screen console (needs Bun from devDependencies)
```

Release builds also pass `--features embedded-model` to compile the search models in; a plain `cargo build` searches by keyword only unless you install the models under `$DELPHI_HOME/models/` (`dev/fetch-model.sh`). The desktop app is built separately; see its [guide](guides/desktop-app.md).

## Where things live

Everything is under `$DELPHI_HOME` (default `~/.delphi`): `workspaces/<name>/config.toml`, the mission logs, the knowledge index and your agents' memory. Nothing goes into a project except the marker and scaffold you asked for. When you try commands in a scratch setting, pass `--home <tmpdir>`: bare `delphi` and `delphi init` create a real workspace.

## Other ways in

- **Copilot CLI:** `delphi connect copilot`, the same steps as step 3.
- **Codex:** `delphi connect codex`.
- **Antigravity (`agy`):** `delphi connect agy`.
- **Gemini CLI:** `delphi connect gemini`.
- **By hand:** `delphi mcp --print-config <host>` prints the configuration snippet for any of these, if you would rather add it yourself.

Details, what each tool supports, and removal: [Using Delphi from other tools](guides/using-delphi-from-other-tools.md).

## Next

- [Model access](guides/model-access.md) to add or change what Delphi can call.
- [The desktop app](guides/desktop-app.md) to pair it and read the encyclopedia.
- [Builds and Councils](guides/builds-and-councils.md) for your first reviewed change.
- [Headless runs and CI](guides/headless-and-ci.md) to use it from a script.
- [Troubleshooting](troubleshooting.md) when something is off.
