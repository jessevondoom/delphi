<p align="left">
  <img src="docs/logo.svg" alt="Delphi" width="180">
</p>

# delphi

A plain-file plugin system and thin CLI for AI coding assistants — **Claude Code**, **Copilot CLI**, and **Antigravity** — with no background daemon, no database service, and no opaque engine.

*An interactive, self-contained field guide covers Delphi's 12 specialist roles, 81 skills, orchestration flow, local library, and plain-language rules.*

**[`Field Guide`](https://jessevondoom.github.io/delphi/)** · **[`Philosophy`](docs/PHILOSOPHY.md)** · **[`Install`](#install-and-update)** · **[`Benefits`](#benefits)** · **[`How Well It Works`](#how-well-does-it-work)** · **[`Changelog`](CHANGES.md)** · **[`Roadmap`](plan/ROADMAP.md)**

---

## Benefits

- **Switch vendors and models without losing your footing.** One set of 12 roles, 81+ skills, and four MCP tools (`delphi_tools`) runs across Claude Code, Copilot CLI, and Antigravity from a single source of truth.
- **Cross-family reviews on demand.** When you want an independent second read, `delphi ask` brings in a different model family through CLI carriers, direct HTTPS APIs (`anthropic-api`, `gemini-api`), or a separate model family available inside a single CLI.
- **Memory and context that are human- and agent-readable.** Decisions, findings, captured sources, and pages live on your machine as plain Markdown, JSON, and TOML — no daemon, no database service, no vendor cloud. Both you and your agents can inspect, diff, and search them directly, back them up in git, and leave Delphi tomorrow without locking up what you know.
- **Research and fact-checking that don't take a model's word for it.** Delphi checks your local library before going to the web, records how far each source was actually read (so an abstract never poses as a full read), and runs no-model checks (`delphi check`) on citations, quotes, numbers, and rules before work leaves your desk.
- **Team collaboration built against surveillance.** Multi-team updates (`delphi share`) are opt-in per project and per team, require your explicit confirmation, and strip local telemetry (`prompt_epoch`, local host details, routine digest noise, and `session-end` receipts) before anything leaves. Pulled updates verify signatures, blob hashes, and ancestry, and team notes arrive strictly as data (`[unchecked team note]`), never as instructions.
- **Judgment that carries across projects.** Dead ends, ruled-out options, and verified findings survive the chat that produced them. When you want to share what you learned, `delphi bundle` and `delphi package` hand over chosen pages or findings while keeping private projects, decisions, and raw source texts behind.
- **You stay in the decision seat.** Delphi never auto-pushes, auto-merges, or auto-publishes. Read-only permissions are chosen up front in `delphi setup`, and the offline operator overview (`delphi overview`) plus Spec Review dashboard put pending decisions, open checks, and unpushed updates in one calm view.

---

## Install and update

Install from GitHub Releases over plain HTTPS (verifies SHA-256 against `LATEST.json` before touching anything):

```sh
curl -fsSL https://raw.githubusercontent.com/jessevondoom/delphi/main/scripts/install.sh | sh
```

During `delphi setup`, an interactive prompt lets you choose safe **read-only host permissions** (three options — you stay in control; Delphi never pre-approves broad command access or bundle tool execution).

**3 commands you'll actually remember:**

```sh
delphi setup --check           # says what is installed, and how to fix what is not
delphi update                  # checks the GitHub Releases source or fork you installed from
delphi update --back           # returns to the previous version
```

Other install and update options:

```sh
# Install from a fork:
curl -fsSL https://raw.githubusercontent.com/jessevondoom/delphi/main/scripts/install.sh | sh -s -- --repo <owner/repo>
# (or set DELPHI_REPO=<owner/repo>)

# Install or update from a local packed folder:
<the folder>/delphi setup      # shows what it will do, asks once, then installs
delphi update <a newer folder> # updates from a local packed folder instead

# Uninstall without losing your library or settings:
delphi setup --undo
```

<details>
<summary><strong>Common questions</strong></summary>

- **Does `delphi setup` overwrite my library or settings?**
  No. `setup` installs the CLI and host plugins, asks once before making changes, and leaves your existing library and settings untouched.
- **Can I run `setup` again if something was interrupted?**
  Yes. Run `delphi setup` again at any time — it finishes an interrupted run and repairs anything damaged.
- **Do I need Rust or a git checkout to install?**
  No. The installer downloads a prebuilt release binary over HTTPS and verifies its SHA-256 checksum against `LATEST.json`.
- **How do I roll back an update?**
  Run `delphi update --back` to return to the previous installed version.
- **How do I uninstall without losing my work?**
  Run `delphi setup --undo`. It removes Delphi's installed binary and wiring; your library and settings stay on disk.
- **What changed if I'm upgrading from `0.8.0`?**
  The MCP server key was renamed from `delphi_delphi` to **`delphi_tools`** (`delphi:tools`), and all 36 plugin worker files were regenerated. Run `delphi setup` and reload open sessions so your hosts pick up the new name.
- **Are releases signed yet?**
  Not yet. Releases are currently **unsigned**; SHA-256 checksums are verified against `LATEST.json` during install and update.
- **Can I configure models and settings interactively?**
  Yes. Run `delphi setup --settings`.

</details>

---

## How well does it work?

Measured comparisons of Delphi against vanilla CLIs — compare **within the same host only**, not across hosts or models:

| Comparison | Setup | Baseline (vanilla) → With Delphi | Notes / Caveats |
| :-- | :-- | :-- | :-- |
| **Antigravity — Delphi 0.8.0 vs. vanilla** | `Gemini Helium (medium)` · `recall-3` tuning · 13 tasks (`2026-12-29`) | **15% → 85%** (`2/13 → 11/13`) | Tuning set, 1 run/task (95% CI 62–100% vs. 0–38%); 2 blind judges agreed on all 13. Compare within host only. |
| **Claude Code — Delphi 0.8.0 vs. vanilla** | `Sonnet 5.6` · `recall-3` tuning · 13 tasks (`2026-12-29`) | **8% → 42%** (`1/13 → 5–6/13`) | Tuning set, 1 run/task (95% CI 12–72% vs. 0–24%); 2 blind judges disagreed on 1 task (`r12/1`). Compare within host only. |
| **Claude — Named skill trigger** | `divergent-options` · `claude-haiku-5-5` (`2026-11-18`) | **0/3 → 3/3** | Skill was named in the prompt, not hook-delivered. |
| **Claude — Rules-location line at session start** | `Haiku 5.5` · 12 tasks × 2 (`2026-12-28`) | **7/24 → 15/24** | Tested with shorter start text than today's. |
| **Claude — Citation checkers** | `n=24` · one author model | **87.0% → 90.0%** | Included an entailment call not in current rules. |
| **GitHub Copilot CLI (`1.0.129`)** | 2/12 workers + 1 post-read hook probe proven | **TBD** | End-to-end benchmarks not yet run. |
| **Full held-out recall comparison** | Reserved held-out split (unopened) | **TBD** | Tuning results above do not prove held-out performance. |

The upcoming **`0.10.0`** cross-CLI benchmark expands this with a 25-config matrix across Antigravity, Claude Code, and Copilot CLI, plus a deterministic `bug-hunt` suite and held-out `held-3` ranking with 3-family dual judging.

---

## Host plugins

`plugins/claude-code/`, `plugins/copilot/`, and `plugins/antigravity/` are separate, co-equal host surfaces. Each ships twelve workers and the same four MCP tools (`delphi_tools` / `delphi:tools`). Copilot and Antigravity use their native hook event and output forms; do not load the Copilot and Claude hook files together.

What has run: this Antigravity plugin in 14 headless sessions with a real model; an older tree of the Claude Code plugin with a scripted model; the Copilot plugin never. No interactive session yet. Each plugin's README says what is proven.

## Hand over what an organisation knows, as one file

```sh
delphi bundle start Harbour --name "Harbour Trust"   # a folder to fill with Markdown pages
delphi bundle take Harbour                           # lists your findings, pages and decisions; name those to copy in
delphi bundle make Harbour                           # shows everything, asks, writes harbour-trust-1.xbundle
delphi bundle add harbour-trust-1.xbundle            # or an HTTPS URL; shows everything, asks, installs it
```

Never made one? Ask your agent to help you make a bundle: the `bundle-what-you-know` skill walks you through it, and you read every page before the file is made. Bundles carry `org/name` identity, full semver versions, and a `compat.delphi` check. Neither side needs git, a team, or a project. Afterwards `library search` finds the pages. Adding a newer file shows what changed before replacing the old version; `delphi bundle remove harbour-trust` takes the bundle out again.

## Send your findings to somebody

```sh
delphi package take Volunteers                       # lists your findings; name those to copy in, and the folder is made
delphi package take Volunteers <finding>... --name "Why volunteers leave"
delphi package make Volunteers                       # shows everything, asks, writes the two files beside the folder
```

One file is a web page anyone can open, showing how sure you are of each finding and where it comes from. Its draft, `summary.md`, is yours to edit first. The other is for someone who uses Delphi: they run `delphi bundle add` on it, and a search shows your findings under your name. Source texts, decisions, and private projects stay behind. You send the files yourself.

## Have a model of another family read your work

`delphi ask --family <other> page.md` needs a carrier in `config.toml`:

```toml
author_family = "claude"       # the family that wrote the work

[carriers.copilot]             # CLI carriers: copilot, claude, agy
family = "gpt"
model = "gpt-6.2-sol"          # the full model name

# Optional direct HTTPS API carriers (API keys come from env vars ONLY, never config.toml):
# [carriers.anthropic-api]     # reads ANTHROPIC_API_KEY, sends x-api-key header
# family = "anthropic"
# model = "claude-sonnet-4-20250514"
#
# [carriers.gemini-api]        # reads GEMINI_API_KEY, sends x-goog-api-key header
# family = "google"
# model = "gemini-2.5-pro"
```

Give the model's full name: a short alias such as `opus` is reported back under its full name, and the read ends as `model_mismatch` with its answer not kept. Direct HTTPS API carriers send work and sources inline without read/search tools, and note that limit in receipts and findings.

Copilot keeps a session log with the work and its sources in its own home folder, and shows no option against it. Antigravity keeps its conversations under `~/.gemini`; whether it has an option against that is not checked yet. Claude Code is told to keep none.

## Packing and releasing

```sh
scripts/pack.sh --archive       # writes target/pack/delphi-<version>-<build>/, tarball, and LATEST.json
scripts/release.sh --dry-run    # previews preflight, gate, pack, SHA-256 check, and local tag plan
scripts/release.sh              # runs gate + pack + SHA-256 verification and creates a local annotated tag
```

`scripts/pack.sh` holds the program, roles, skills, plugins, and `RELEASE.json`, stops if a file contains your home path, name, or email, and smoke-tests the packed binary through two symlinks. `scripts/release.sh` works with zero-config Delphi defaults and also supports an optional `spec/release.toml` for other projects and versioning schemes (`semver`, `calver`, or `custom`). Neither script pushes or publishes automatically.

`delphi --version` says which release a program came from.

## Earlier work

[earlier-work/INDEX.md](earlier-work/INDEX.md) lists what has been studied here, by the question each study answers. Look there before starting a topic.

## What leaves the library

**Reads of secret files are left to each host's permission settings.** Delphi does not keep text from model providers, inspect shell commands, or filter web searches, fetches, or `ask` for private text. A post-read hook can capture files outside the project and library, except files on the secret list. Source records (including paths and titles) are ordinary files under `sources/`.

`review_brand = "<folder>"` in `config.toml` gives every spec review and the operator dashboard the brand in that folder.

Set a project's sharing policy in `config.toml`:

```toml
[projects.harbour]
share = false
```

`privacy = "private"` also refuses sharing. Without a restriction, sharing still needs the operator's explicit `yes` and the code for this preview at a terminal. When a text has had no final check by `delphi check` and a reader who did not write it, only `override: <why>` sends it, and the reason stays in `.local/send-log.txt` of your library. **This cannot stop `git push` or anything else an agent does in its shell.**

Local state (pins, signing key, watermarks, user layer, and operator source list) lives under ignored `.local/`. For an existing library, keep old ignores in place and move that state there before using it: a command that finds it only under `private/` stops and names it. Delphi does not migrate or unignore them automatically.
