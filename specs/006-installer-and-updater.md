---
id: spec-006-installer-and-updater
title: "006: Multi-Operator Distribution, Installer & Three-Zone Updater Engine"
author: architect
timestamp: 2026-10-23T07:54:00Z
status: approved   # by the operator, 2026-10-23, after Council 002; amendments 004-A1, 006-A1..A6 approved by the operator 2026-10-23 to 2026-10-25 and folded in
amendments: "2026-12-09, approved by the operator ('approve and merge 1097'; minor, 'consider it approved'): the dev channel is built on request, not on every push to main (§3.6). 2026-11-21, by the operator's instruction to fix the Stage 0 defects ('fix them all in the order you see fit'; V3-13), for review in its pull request: an empty DELPHI_HOME counts as unset, as in install.sh (§2.2 item 3). 2026-11-14, approved by the operator (spec 074 §10, 'do all 4. make any needed spec adjustments.'): ~/.local/bin/delphi is the path a host plugin launches (§2.2 item 4). 2026-11-04, approved by the operator (spec 074, 'approve 074'): the installed binary path is a stable contract (§2.2 item 4). 2026-11-02, approved by the operator ('work on a fix'): raise self-update safety limits for embedded model and seed vectors (MAX_ARCHIVE 512 MiB, MAX_BINARY 384 MiB; §4)"
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: user_ratified
confidence: high
source_mission: 2026-10-23-foundational-design
tags: [spec]
---

# Spec 006: Multi-Operator Distribution, Installer & Three-Zone Updater Engine

> Folded 2026-10-30 (docs only, no change in behavior); amendment history in specs/history/006-installer-and-updater.md.

> **Outside amendments:** §3.1 `local/bundles.lock` is daemon state with history (ratified 2026-10-25). Lives in `specs/022` §5 and `specs/024` §4.1. See also `specs/036`.

## 1. Scope & Objectives
This specification defines how Delphi is packaged, distributed to multiple operators, initialized, and updated without ever corrupting operator-private memory or active worktrees:
1. **Single-Binary Embedded Seed Packaging (`delphi` / `delphi-core`):** Shipping the compiled runtime with an embedded, hash-verified snapshot of built-in `GOVERNANCE.md`, `SPEC.md`, `REVIEW.md`, `agents/`, `skills/`, `themes/`, `templates/`, seed `context/` and `memory/` templates.
2. **Multi-Operator Distribution Channels:** Signed binary installer (`curl -fsSL ... | sh`), Homebrew Tap, and GitHub Releases with Ed25519 / Minisign signature verification.
3. **The Three-Zone Ownership Model:** Strict separation between **Zone 1 (Core Upstream)**, **Zone 2 (Team-Shared Context & Specs)**, and **Zone 3 (Operator-Private Memory & Worktrees)**.
4. **Atomic Updater (`delphi update`), Team Sync (`delphi sync`), and Health Validator (`delphi doctor`).**

### 1.1 Phase Mapping (what approval of this spec authorizes)
| Roadmap step | Sections built and tested |
| :--- | :--- |
| **Step 1** | §2.1 embedded seed and `core-manifest.json` (unsigned dev builds; signing is Step 5, §3.4); §2.2 item 3 `delphi init` (offline, `--non-interactive`, no federation keys); §3 zones, §3.1 layout, `ratified.lock` bootstrap and pinning, workspace resolution, clean-repo rule; §5 `doctor` and `delphi lint --repo`; tests 6–10 |
| **Step 2** | `doctor` checks that need the daemon or `state.db` start reporting (checks 1, 6) |
| **Step 5** | §2.2 items 1–2 (bootstrap script, Homebrew); §4 `delphi update` in v1 `.upstream` mode, and `--rollback`; tests 1, 3, 4, 5 |
| **Step 6** | §4 in-memory diff3 merge; test 2; `delphi sync` (`specs/007` §4) |
| **Step 7 / deferred** | Federation identity keypair (`specs/007`) |

### 1.2 Simpler Alternative Considered
- **Alternative:** Distribute Delphi as a `git clone` repository where operators run `git pull` to update both the engine code and their local memory/context.
- **Why Rejected:** Mixing upstream engine updates with an operator's personal `memory/agents/*/lessons.md`, active `missions/`, and `.delphi/config.toml` causes constant Git merge conflicts and risks accidentally pushing private personal plans or local lessons to a public upstream repo. Separating the **Single Binary + Embedded Seed** (`delphi update`) from **Team Knowledge Sync** (`delphi sync`) and **Operator-Private State** guarantees zero merge friction across dozens of operators.

---

## 2. Multi-Operator Packaging & Bootstrap Installer

### 2.1 Embedded Core Seed (`core-manifest.json`)
The compiled `delphi` binary embeds the canonical read-only snapshot of all seed files alongside `core-manifest.json`. That manifest is signed with the release key and records each file's `blake3` hash and its provenance tier. Release files are tier $L_5$ by **release ratification**: the operator ratifies the release by installing a signature-verified build.
- **Benefit 1:** `delphi init` works 100% offline with zero network calls. No embedding model is downloaded: the one that powers semantic search is compiled into the binary (004-A1, 2026-10-24, which raised the binary from about 20 MB to about 130 to 160 MB depending on the model, a size the operator chose). The model is part of the binary, so the release's signed checksums and build attestation cover it; the model's own origin (repository, revision, quantization) is recorded in the package header and shown by `delphi kb model info`. The release also compiles in preloaded vectors for the documents it ships (004-A2, about 0.6 MB), so a fresh workspace has semantic search on its first query; the release stops if those vectors do not cover the seed.
- **Benefit 2:** `delphi update` has the pristine ancestor needed for deterministic **Three-Way Merges** if an operator customized a built-in agent manifest. diff3 needs the ancestor's *content*, not just its hash. So `delphi init` and every `delphi update` write the installed release's Zone 1 files to `base/` in the workspace home (§3.1; read-only). `manifest.lock` records their `blake3` hashes so `doctor` can verify them.

### 2.2 Distribution Channels & Cryptographic Verification
1. **Bootstrap Script (`curl -fsSL https://delphi.sh/install | sh` or GitHub raw release script):**
   - Detects OS (`darwin` / `linux`) and architecture (`arm64` / `x86_64`).
   - Downloads `delphi-<version>-<target>.tar.gz`, `.sha256`, and `.minisig` from GitHub Releases.
   - Verifies both SHA-256 and the **Ed25519 Minisign signature** before installing to `~/.local/bin/delphi`.
2. **Homebrew Tap (`brew install <org>/tap/delphi`):** Installs the binary, shell completions (`zsh`, `bash`, `fish`), and manpages. If the binary lives under a Homebrew prefix, `delphi update` does not swap it. It runs the Zone 1 merge only and tells the operator to run `brew upgrade`.
4. **Stable binary path (amendment, spec 074, 2026-11-04).** The path an install writes is a contract other programs may rely on (an MCP host's `.mcp.json`, an `--absolute` snippet): the bootstrap script installs to `$DELPHI_INSTALL_DIR/delphi` (default `~/.local/bin/delphi`), `delphi update` replaces that same file in place and never moves it, and Homebrew's `bin/delphi` symlink is stable across upgrades (the versioned Cellar path is not). No install receipt is kept. `delphi mcp --check` and `delphi doctor` report from filesystem facts whether a stable path holds this binary. *Amendment, spec 074 §10.1, 2026-11-14:* `~/.local/bin/delphi` is the one path a host plugin launches. A default bootstrap install is that file; a custom `--dir` or a Homebrew install is reached through a symlink there, which only `delphi connect` (in a plan the operator consents to) or the operator makes. The installer, `delphi update` and the daemon never make or replace it. *Amendment, spec 074 §11, 2026-11-15:* the bootstrap script installs another GitHub repository's releases when `DELPHI_REPO=owner/repo` is set (a fork); it says so on stderr, and the checksum and attestation it verifies are that repository's.
- **Platforms:** macOS and Linux only (`darwin`/`linux` × `arm64`/`x86_64`). Windows is unsupported, because Unix sockets, `flock`, and the sandbox are POSIX-specific (D-15, ratified 2026-10-23).
3. **Onboarding (`delphi init [--non-interactive] [--workspace <name>] [--project <path>]`):**
   - Creates the workspace home (§3.1), seeds it from the binary, and registers one or more project repos by path. It writes **nothing** into any project repo, and needs **no network**.
   - *Amendment, 2026-11-21 (defect V3-13):* the home is `--home`, else `DELPHI_HOME`, else `~/.delphi`. An empty `DELPHI_HOME` counts as unset, in every command and in the bootstrap script (`${DELPHI_HOME:-$HOME/.delphi}`), so the two never disagree on where the home is.
   - **Bootstraps ratification:** writes `base/` and `base/manifest.lock` from the release, and writes `local/ratified.lock` plus `local/ratified/` from the signed `core-manifest.json`. From then on, anything that diverges from those hashes needs operator ratification.
   - Offers the built-in theme packs (Greek by default) and records the choice in `config.toml` `[theme]`. Creating a new theme is post-v1 (`specs/001` §6.5).
   - Configures model access per [`specs/009`](009-model-access-and-auth.md): endpoints and credential sources (cloud platform credentials, gateway SSO, credential helpers, subscription CLIs, or API keys). Access can also be configured later (`delphi endpoints add`, `delphi auth login`). `--non-interactive` skips it, and `doctor` then reports `warn: no endpoints configured`.
   - *(Deferred to federation, Step 7: generating the Ed25519 identity keypair. It is not part of v1 `init`.)*
---

## 3. The Three-Zone File Ownership Architecture (`[REV-SEC-03]`)

```mermaid
flowchart LR
    subgraph Zone1 ["ZONE 1: Core System & Built-In agent\n(Upstream-Owned • 3-Way Merged on `delphi update`)"]
        Z1["GOVERNANCE.md\nSPEC.md\nagents/<role>/AGENT.md\nskills/<builtin>/**"]
    end

    subgraph Zone2 ["ZONE 2: Team-Shared Truth & Specs\n(Team-Owned • Synced via `delphi sync` / Git)"]
        Z2["REVIEW.md\ncontext/index.md\ncontext/domains/**\ncontext/heuristics.md\nspecs/**\nagents/custom/**\nskills/custom/**"]
    end

    subgraph Zone3 ["ZONE 3: Operator-Private & Runtime State\n(Operator-Sovereign • NEVER Touched by Updater)"]
        Z3["memory/agents/<role>/lessons.md\nmissions/**\n.delphi/worktrees/**\n.delphi/state.db\n.delphi/config.toml"]
    end

    Update["`delphi update`"] -->|"Atomic Binary Swap +\nDiff3 Merge via manifest.lock"| Zone1
    Sync["`delphi sync`"] -->|"Provenance-Gated AST Merge"| Zone2
    Update -.->|"Runtime path guard (compiled-in allowlist)"| Zone3
    Sync -.->|"Runtime path guard (compiled-in allowlist)"| Zone3
```

| Zone | Paths | Owner | Updated By | Merge & Protection Invariant |
| :--- | :--- | :--- | :--- | :--- |
| **Zone 1 (Core)** | `GOVERNANCE.md`, `SPEC.md`, `agents/<role>/AGENT.md`, `skills/<builtin>/**` | Upstream Release | `delphi update` | **3-Way Diff3 Merge** against the ancestor content in `.delphi/base/`. Never writes raw `<<<<<<<` markers into active prompts. **Exception:** `GOVERNANCE.md` never fast-forwards silently. Even when the local copy is unmodified, the upstream diff is shown as a Red-tier approval (GOVERNANCE §5.7). |
| **Zone 2 (Team)** | `REVIEW.md`, `context/**`, `specs/**`, `agents/custom/**`, `skills/custom/**` | Team / Repo Maintainers | `delphi sync` / `git` | **AST Rule-ID Merge + IFC Taint Gate (`[H-004]`)**. Preserved untouched during binary upgrades. Incoming changes to `REVIEW.md` and `heuristics.md` arrive as proposals ([`specs/007`](007-federated-mesh-and-sync.md) §4). Team overrides live in `team/agents/custom/<id>/AGENT.md`. Precedence is operator `core/` > team > built-in, and any override may only narrow the built-in role's scope (`specs/001` §2.3). |
| **Zone 3 (Operator)** | `memory/agents/**`, `missions/**`, `.delphi/worktrees/**`, `.delphi/state.db`, `.delphi/config.toml` | Local Operator (the **operator**) | Local **Orchestrator** / the **operator** only | **Strict Non-Interference (`[REV-SEC-03]`):** `delphi update` and `delphi sync` are forbidden from overwriting or deleting Zone 3 files. |

### 3.1 Physical Layout: Delphi Is an Installed Tool (D-03, revised 2026-10-23)
Delphi is installed and run as a tool. Its entire working state lives together in a **Delphi home**, outside every project repo. Project repos, including the Delphi source repo, contain **no Delphi files**.

```text
$DELPHI_HOME/                     # default ~/.delphi (override with DELPHI_HOME)
├── bin/delphi-prev               # previous binary, for `delphi update --rollback`
├── run/                          # sockets, PID and lock files
├── themes/<name>/                # user theme packs (built-ins ship in the binary; specs/001 §6)
└── workspaces/<name>/            # one per workspace; `.delphi/` in every spec means this directory
    ├── config.toml               # projects = ["/path/to/repo", …], providers, budgets
    ├── core/                     # Zone 1: operator customizations of built-ins (GOVERNANCE.md, agents/, skills/)
    ├── base/                     # Zone 1 release snapshot (read-only): ancestor for merges, source for uncustomized built-ins
    │   └── manifest.lock         # blake3 of every file in base/
    ├── team/                     # Zone 2: REVIEW.md, context/, specs/, agents/custom/, skills/custom/
    │                             #   (optionally a git clone of a team registry, synced via `delphi sync`)
    ├── local/                    # Zone 3: memory/, missions/ (incl. events.jsonl), state.db
    │   ├── ratified.lock         # hashes of every ratified constitutional file, manifest, skill, custom script and theme
    │   ├── ratified/             # copies of the ratified versions (what the daemon actually loads)
    │   └── proposals/<mission>/  # staged proposals, daemon-written only (specs/001 §2.2)
    └── worktrees/<task-id>/      # git worktrees of the project repo, outside the project checkout
```

- **Spec shorthand:** throughout the specs, `.delphi/…` denotes the workspace home above, never a directory in the project. Agent manifests use **logical paths**, resolved by `delphi-core` (`specs/001` §2.2): `missions/**` and `memory/**` resolve to `local/`; `context/**`, `specs/**` and `REVIEW.md` to `team/`; `@worktree/**` to the task's worktree.
- **Built-ins:** Zone 1 files with no local customization are read from `base/` (the release snapshot written at init or update). A copy appears in `core/` only when the operator customizes one.
- **Ratification pinning:** `local/ratified.lock` records the `blake3` of every ratified `GOVERNANCE.md`, `REVIEW.md`, `context/heuristics.md`, every `AGENT.md` and `SKILL.md` in use (built-in, `core/` or `team/`), every file under `skills/custom/**/scripts/**`, and the active theme pack. The daemon **only ever loads the copies in `local/ratified/`**. At startup it compares the live files against the lock. If they differ, for example after a raw `git pull` in `team/`, a hand edit, or a new release, it keeps loading the last ratified copy and stages the difference as a Red-tier proposal; the one exception is a release file the operator's own `delphi update` ratifies (§3.7, 006-A6). No other path, `delphi sync` included, can change what agents run under without ratification.
- **Workspace resolution:** `delphi` (and `doctor`) find the workspace by walking up from the current directory to its git root, then looking for workspaces whose `config.toml` `projects` contains that root. Exactly one match is used. With several matches, `--workspace <name>` is required (or `DELPHI_WORKSPACE`). With none, bare `delphi` creates one (§3.5; other commands say to run `delphi` or `delphi init --project <root>`). Outside any git repo, the `default` workspace is used if it exists (§3.5); otherwise `--workspace` is required.
- **Clean-repo rule (defined by provenance, not content):** a registered project is clean when it has no `.delphi/` directory, and no file in its working tree was created or modified by Delphi except through a merge the operator approved. Delphi's own source repo is therefore clean even though it contains `GOVERNANCE.md` and `agents/`.
- **Footprint in the project's `.git/`:** worktree metadata (`.git/worktrees/`) and checkpoint refs (`refs/delphi/checkpoints/*`, which are never pushed by default) are the only traces. `delphi gc` removes both when a task's worktree is pruned.
- **Specs for project work** live in `team/specs/`. Implementation PRs cite them as `Implements-Spec: <workspace>/specs/NNN-<slug>.md`, and the PR body links the spec text.
- **This repository is the install source.** Its `GOVERNANCE.md`, `SPEC.md`, `agents/`, `skills/`, `templates/`, seed `context/`, and `memory/` templates are embedded in the binary at build time. `delphi init` seeds a workspace home from them, and `delphi update` merges new releases. Its `missions/` and `specs/` are Delphi's own design records and are not seeded. Building Delphi with Delphi works like any other project: an installed binary, with a workspace whose `projects` entry points at this repo.

### 3.2 Operator Home (was 006-A1; D-20; approved 2026-10-23 after Council 003)
`$DELPHI_HOME` has a per-operator, cross-workspace directory (`specs/004` §5):
```text
$DELPHI_HOME/operator/
├── profile.md                 # operator preferences (operator-authored or ratified)
├── heuristics.md              # [O-…] personal rules (Rule of 25 caps)
├── memory/agents/<role>/lessons.md
├── core/agents/<role>/        # personal overrides of built-ins (all workspaces)
├── skills/                    # personal skills (scripts pinned)
├── base/                      # release ancestor for merging operator/core/
├── ratified.lock + ratified/  # pinned, as in local/
├── proposals/                 # daemon-only
└── locks/                     # CAS locks for operator files (specs/004 §2.1)
```
- **Step 1:** `delphi init` creates this directory if absent: empty `profile.md` and `heuristics.md`, `ratified.lock` and `ratified/` seeded from the release, and `base/`. `doctor` checks 3, 4 and 8 and `delphi lint` validate it from Step 1 on, which keeps the Step 1 definition of done passable.
- **Updates:** `delphi update` merges `operator/core/` against `operator/base/` (§4 step 4), and its ratification step covers operator files. `delphi update --rollback` restores `operator/base/` and `operator/ratified/` too.
- **Post-v1:** `delphi operator export|import` moves this directory between machines as an encrypted bundle.

### 3.3 Scope Files & Ratified Specs (was 006-A2; Council 004; approved 2026-10-23)
- **Heuristics by scope** (`specs/004` §2.1): the release heuristics `context/heuristics.md` move to **Zone 1** (`base/context/heuristics.md`, release-ratified). `init` creates an empty team file `team/context/team-heuristics.md` and an empty workspace file `local/heuristics.md`, each with frontmatter and `active_rules: 0`.
- **`ratified.lock` also pins:** every `memory/agents/*/lessons.md`, both new heuristics files, and **every operator-approved spec** (`team/specs/**` or, for Delphi's own design repo, `specs/**`), keyed by the spec's exact content hash. An approved spec whose hash no longer matches is reported by `doctor` check 3 as needing re-approval. (This is for specs inside a workspace's tree. Delphi's own repository, when built outside a daemon, approves its specs by frontmatter and the operator's recorded instruction and needs no pin; see `specs/003` §3.1.2 and `specs/094`.)

### 3.4 Release Signing Moves to Step 5 (was 006-A3; approved 2026-10-23)
- Release signing needs release keys and a CI release pipeline, which arrive with Step 5 packaging (roadmap Step 5: "signed release + Homebrew"). Step 1 therefore builds `core-manifest.json` / `base/manifest.lock` with every file hash but **no signature**, and records `signature: "unsigned-dev-build"`.
- `doctor` check 2 reports an unsigned build as `warn`, never `ok`. Hash verification of `base/` is unchanged and still `fail`s on any mismatch.
- Until Step 5, release ratification means the operator built or installed the binary from a commit they trust. From Step 5 on, `init` and `update` refuse unsigned builds unless `--allow-unsigned-dev-build` is passed, and test 3 (tampered binary) applies.

### 3.5 One-Command Onboarding (was 006-A4; approved 2026-10-24)
Replaces the "`init`, then `setup`, then `doctor`, then `chat`" sequence, and supersedes the older "offered `delphi init`" and "`--workspace` is required" clauses of workspace resolution (§3.1).
- **Bare `delphi`** (no subcommand; `delphi chat` is its explicit alias) runs a **preflight**, then opens the console. The preflight, in order: (1) resolve the workspace per §3.1; (2) if none registers the project, **create it automatically** and print one line saying so and where (never a prompt; nothing is written into the project); (3) if the workspace has no endpoints, run the guided model setup (`specs/009`); (4) if this install has not passed the doctor for this release, run the doctor and offer its fixes (below). A workspace name is the project directory name, suffixed `-2`, `-3`… if taken.
- **Outside any git repository** the `default` workspace is used (created on first use, with no registered projects). It holds only the built-in memories, context and agents. Commands that resolve a workspace (`doctor`, `chat`, `kb`…) fall back to it when it exists; otherwise they still require `--workspace`.
- **`--workspace` naming a workspace that does not exist is an error**, never a creation. Several workspaces registering one project is still an error asking for `--workspace`.
- **Non-interactive use** (stdin or stdout not a terminal, `--no-onboard`, or `DELPHI_NO_ONBOARD`): the workspace is still created, but nothing is asked. The user-facing commands keep their scripted forms (`init --non-interactive`, `setup --yes`).
- **A healthy install pays no cost:** the doctor result is remembered per workspace and release in `local/onboarded`; it is cleared by a new release and never written while any check `fail`s.
- **`delphi doctor --fix`** (terminal only) prints the report, then offers one remedy per fixable finding, asking before each: run the guided setup (no endpoints); sign in to Claude Code (installed, signed out); probe the endpoints (no or stale probe results); and review a changed endpoint/access block, showing its diff (Red tier, never defaulted or implied by `--yes`). It then reports again. It **never ratifies files in bulk**: changed or new protected files stay pending proposals and are reviewed one at a time with `/ratify`, and the doctor says so. Plain `delphi doctor` stays read-only and offline.
- **The full-screen console ships with the binary** (`delphi-ui`, a standalone executable built per target). The release tarball contains both files; `install.sh`, the Homebrew formula and `delphi update` install and replace them together, and `delphi update --rollback` restores both. A release without it leaves the installed console alone, and with none installed `delphi` uses the inline console.

### 3.6 The Development Channel (was 006-A5; approved 2026-10-25)
A second update channel follows `main`, beside the stable releases. Nothing about the stable channel changes.
- **Rolling build, on request.** A build of `main` is made when someone asks for one, not on every push (a build took 75 to 110 minutes and competed with pull request checks for the capped macOS runners): push a tag named `dev-*` on a commit that is on `main`, or run the `dev` workflow from `main` (Actions > dev > Run workflow). A run from any other branch, or a tag on a commit not on `main`, stops at the workflow's `guard` job. The build publishes the release matrix as the GitHub prerelease `dev` (`.github/workflows/dev.yml`), replacing the previous one. Each tarball is named for the exact version it reports, `delphi-v<crate version>-dev.g<commit>-<target>.tar.gz`, with its `.sha256` and a build-provenance attestation, and contains `delphi` and `delphi-ui` as a release does. The version is stamped into the build (`dev/stamp-version.sh`), so the daemon's and the console's version checks treat each dev build as a different release. A build older than the one already published is not published; to go back on purpose, delete the release first (`gh release delete dev --cleanup-tag --yes`). While the release is being swapped, `--dev` briefly finds nothing. `install.sh` and Homebrew do not follow it.
- **One command.** `delphi update` replaces the program, then has the new program refresh the workspaces' built-in files, then restarts running daemons (`--no-restart` skips that); with no newer program it still refreshes the workspaces. `--check`, `--version`, `--dev` and `--rollback` apply to the whole sequence. The former `self-update` and `rollback` commands no longer exist; wherever this spec or its tests say `self-update` or `rollback`, read `delphi update` and `delphi update --rollback`.
- **`delphi update --dev`** installs that build. It runs the same checks as a stable update (checksum before unpacking, the new binary must run and report the version it claims, old files kept as `.prev`, `delphi-ui` replaced with it, `--rollback` restores both) and `--check` works with it. It installs whenever the published build differs from the running one (not only when newer), and cannot be combined with `--version`. The stable channel is unchanged: it never offers a prerelease, and a dev build moves to the stable release of its version (or any later one) with a plain `delphi update`.
- **Trust.** A dev build is whatever is on `main` at that moment, merged after review and CI, but it is not a release: it is not a version tag and the formula and installer do not move. The checksum and attestation protect against a damaged download, as for releases, not against a compromised repository.

### 3.7 Running an Update Ratifies the Release (was 006-A6; approved 2026-10-25)
Supersedes the former "one Red-tier approval" in §4 step 3 and the "stages the difference as a Red-tier proposal" for a new release in §3.1; every other source of change is unaffected.
- **Tacit approval.** Typing `delphi update` is the operator's approval of what that release ships. When the workspace step finishes, every pending proposal that is a **release file held byte-for-byte as the release has it** (same `blake3` as the running binary's embedded `core-manifest.json`, or on `--rollback` as the restored `base/manifest.lock`) is ratified: the copy goes to `local/ratified/` and the pin to `ratified.lock`. `GOVERNANCE.md`, `REVIEW.md`, manifests, skills and the built-in theme are covered. The update prints the names it ratified; the signed release, not an agent, is the source.
- **What it never ratifies.** A file the operator customized (`core/`) or wrote (`team/`, `local/`), a file changed by `delphi sync` or a raw edit, any file whose bytes differ from the release's, endpoint, access or credential config (`config.toml#access`), a spec approval, a deleted pin, and anything under the operator's memory. Those stay pending proposals for `/ratify` exactly as before, and a customized file still gets its `.upstream-v<release>` copy beside it (§4 step 4).
- **Only the manual command.** The trigger is the operator running `delphi update` (or `--dev`). No daemon, agent, hook, relay, timer or `delphi run` can start it, and `--check` writes and ratifies nothing.
- **`--review`** keeps the old behaviour for one run: the files are refreshed in `base/` and every change stays a pending proposal, so the operator can read the diffs first. `delphi update --rollback` ratifies the restored release the same way, so the ratified copies and `base/` move together.
- **Unsigned builds.** Until Step 5 (§3.4), release ratification already means "the operator installed a binary they trust", which is what this relies on; from Step 5 an unsigned build is refused before any of this runs.

---

## 4. `delphi update` State Machine

1. **Download & Verify:** downloads the release and verifies its Ed25519 signature and `core-manifest.json`. Memory-safe upper bounds prevent excessive memory use: at most 512 MiB for the downloaded archive (`MAX_ARCHIVE`) and at most 384 MiB for an extracted binary (`MAX_BINARY`) (amended 2026-11-02 to accommodate the embedded model and seed vector cache). It refuses a version lower than the installed one unless `--allow-downgrade` is passed, which defends against downgrade attacks.
2. **Pre-Flight Drain & Stop (all workspaces):** finds every daemon under `$DELPHI_HOME/run/*.sock`. If any task or worktree build is running, it pauses and prompts the operator. Otherwise it asks each daemon to drain (finish the current turn, persist, release locks) and **stops it**.
3. **Ratify the Release (006-A6, §3.7):** running the update is the operator's approval of what the release ships. Once the workspace's `base/` is refreshed, the release's own files (constitution, manifests, skills, the built-in theme) are ratified into `local/ratified/` and `ratified.lock`, and the names are printed. Only files held exactly as the release has them qualify; customized files, config and everything else stay pending proposals. `--review` skips the ratification and leaves every change pending. Because the daemon loads only ratified copies, a binary swap by anything other than the manual command can never change active rules by itself.
4. **Zone 1 Merge into `base/` and `core/`:**
   - For each Zone 1 file, it compares `blake3(local)`, `blake3(base_lock)` and `blake3(new_release)`:
     - If `local == base_lock` → `base/` takes `new_release` (its active use was already ratified in step 3).
     - If `local != base_lock` and `new_release == base_lock` → the operator's customization is kept untouched.
     - **v1 (D-06):** if both changed, it writes `<file>.upstream-vX.Y` beside the local file and prompts the operator (`[A]ccept upstream / [K]eep local / [M]erge in $EDITOR`). There is no automatic diff3. The full merge below is the post-v1 design.
     - If both changed (post-v1) → in-memory 3-way merge. Clean merges are staged for ratification; overlapping conflicts stage `.upstream-vX.Y` and prompt the operator.
5. **Atomic Binary Replacement (`POSIX rename()`):** copies the current binary to `$DELPHI_HOME/bin/delphi-prev`, writes `.delphi-update.tmp` in the target directory, and renames it into place atomically.
6. **SQLite Schema Migration & Re-Index:** Copies `state.db` to `state.db.bak-<version>` first, then runs migrations in a single transaction and incrementally re-indexes modified Markdown files. Because `state.db` is derived (`specs/004` §3.1), a failed migration falls back to a full `delphi kb reindex`. A new embedding model, embedding format or chunker version is handled inside the index, not by a migration: the vectors are made again, or every document is read once (`specs/004` §3.3, §3.5, §3.7).
7. **Rollback (`delphi update --rollback`, Step 5; was `delphi rollback`, 006-A5):** restores `delphi-prev`, `state.db.bak-<version>`, and the previous `base/` and `local/ratified/` snapshots. It refuses if `events.jsonl` has gained events in a newer schema since the update.

---

## 5. `delphi doctor`: 8-Point Deterministic Health Check

Running `delphi doctor` executes a fast, read-only, offline verification suite. Each check reports `ok`, `warn` or `fail`, and only `fail` makes the exit code `1`. Checks that depend on something not yet present (no daemon, no `state.db`) report `skipped`. `delphi doctor --fix` adds interactive remedies to the same checks and never ratifies files in bulk (§3.5, 006-A4).

`delphi lint --repo <path>` runs the file-level checks (schema and canonical roles per `specs/001` §7 test 1, and checks 3–5 below) against a **source repository** in the flat layout, such as this repo. CI uses it.
1. **Binary $\leftrightarrow$ Daemon Version Match** over `$DELPHI_HOME/run/<workspace-hash>.sock`. If no daemon is running, this check is skipped and reported as `not running`, not as a failure.
2. **Zone 1 Manifest Lock Integrity** (checks `blake3` hashes and flags unresolved `.upstream-*` files).
3. **6-Tier Taint Audit (`[H-004]`):** every protected file (`context/heuristics.md`, `REVIEW.md`, `memory/agents/*/lessons.md`, manifests, skills, the theme) either matches `ratified.lock` ($L_5$ by ratification) or has a provenance-index tier ≥ $L_4$. Anything else is `fail`.
4. **Rule of 25 & Caps Audit:** in `context/heuristics.md` and each `memory/agents/<role>/lessons.md`, every `### ` heading is one rule. Each rule must have `T`, `D` and `F` lines totaling ≤ 350 characters. Each file must have ≤ 25 rules (matching its `active_rules` frontmatter) and ≤ 6,144 bytes.
5. **Pointer & Link Validator:** parses Markdown (excluding fenced code blocks, which hold illustrative examples) and verifies that links and `path#Lstart-Lend` pointers resolve. In workspace mode they resolve through the logical overlay (`specs/001` §2.2), and links to design records that are never seeded (`specs/`, `missions/`, `OVERVIEW.md`, `README.md` of the source repo) are `skipped`. It flags absolute home paths matching `/(Users|home)/[A-Za-z0-9._-]+/` (`[REV-SEC-05]`).
6. **Retrieval Index Health (004-A1):** verifies `state.db` WAL integrity and the FTS5 tables (`skipped` before the first daemon run). When an embedding model is available (compiled in, or named by `DELPHI_EMBED_MODEL`, or at `$DELPHI_HOME/models/embed.dlphmdl`) it also reports the model id, whether the vector table was made by that model, and how many chunks still have no vector (`warn` above zero, with `delphi kb index` as the fix). A build with no model, or `DELPHI_EMBED_MODEL=off`, reports `skipped`: search is lexical only.
7. **Model Access (`specs/009` §6):** probes each configured endpoint (authentication, features), and checks that each subscription CLI is installed and signed in. Missing or unreachable endpoints are `warn`, never `fail`, so an offline fresh install passes. `--require-providers` makes them `fail`.
8. **Worktree, Socket & Clean-Repo Hygiene:** orphaned worktree locks and stale `.git/worktrees/` entries; `0600` socket permissions (when a daemon runs); the clean-repo rule for every registered project (§3.1); and live files compared with `ratified.lock`, where drift is reported as a pending proposal, not silently loaded.

---

## 6. Verification Plan
1. **Zone 3 Non-Interference Fuzz Test:** Populate `memory/agents/orchestrator/lessons.md` and `missions/001/` with canary data, run `delphi update` across a simulated major version bump, and verify byte-for-byte identity of all Zone 3 files.
2. **3-Way Manifest Merge Test:** Modify `authorized_skills` in `agents/orchestrator/AGENT.md` locally while modifying `## 3. Known Blind Spots` in the simulated upstream release; verify `delphi update` cleanly merges both changes without conflict markers.
3. **Tampered Binary Rejection Test:** Corrupt 1 byte of a downloaded release archive or signature and verify `delphi update` aborts with a cryptographic verification error before touching `~/.local/bin/delphi`.
4. **Constitution Gate Test:** With an unmodified local `GOVERNANCE.md` and a changed upstream version, `delphi update` must stop at a Red approval showing the diff rather than fast-forwarding.
5. **Running-Daemon Update Test:** Run `delphi update` while an idle daemon is attached; the old daemon is stopped before migration, and the next client attaches to the new version.
6. **Fresh Offline Init Test:** with networking disabled, `delphi init --non-interactive --project <repo>` creates `base/`, `base/manifest.lock`, `team/`, `local/ratified.lock`, `local/ratified/` and `config.toml`. `delphi doctor` then exits `0` (warnings allowed), and `<repo>` has zero new, modified or untracked files.
7. **Drift Detection Test:** edit `team/REVIEW.md`, then `core/agents/builder/AGENT.md`, without ratifying. `doctor` reports both as pending proposals, and a daemon start keeps loading the ratified copies.
8. **Source-Repo Lint Test:** `delphi lint --repo .` exits `0` on this repository.
9. **Workspace Resolution Test:** with two workspaces registering the same project, `delphi` in that project refuses to guess and asks for `--workspace`. With one, it attaches. With none, it creates one (006-A4).
10. **Clean-Repo Test:** register this Delphi source repo as a project. `doctor` check 8 passes even though the repo contains `GOVERNANCE.md` and `agents/`. Creating `.delphi/` in it makes check 8 `fail`.
11. **Bare-Launch Test (006-A4):** in a fresh `$DELPHI_HOME`, bare `delphi` in a git repo with no workspace creates one named for the directory, prints one line saying so, opens the console, and leaves the repo with zero new files; run again, it prints no creation line. In a directory outside any repo it creates and uses `default`. `--workspace <missing>` exits `2` and creates nothing.
12. **Doctor-Fix Test (006-A4):** remedies are chosen from findings once each (no endpoints → setup; signed-out Claude → sign-in; stale probes → probe; changed access block → diff review, omitted when setup is offered). Changed protected files produce only the `/ratify` hint. Without a terminal, `doctor --fix` refuses with exit `2`.
13. **Console-Packaging Test (006-A4):** `self-update` installs `delphi-ui` beside `delphi` and keeps `delphi-ui.prev`; `--rollback` restores both; a release without `delphi-ui` leaves the installed one untouched.
14. **Dev-Channel Test (006-A5):** with a fake release server, `self-update --dev` installs the `dev` build named for the version it reports, keeps `.prev`, and does nothing when that build is already installed; it refuses a `dev` release with no build for this machine, or one that is not a dev version; `--dev` with `--version` is an error; the stable channel still skips prereleases. `dev/stamp-version.sh` yields a version `cargo build --locked` accepts, also for a commit starting with `0`.
15. **Update-Ratification Test (006-A6):** a workspace ratified at an older release is updated; the release's `GOVERNANCE.md` is then ratified (no proposal, `local/ratified/` holds the shipped bytes). With `--review` nothing is ratified and the change is pending. A customized `core/` file, a `team/` file of the operator's and `--check` ratify nothing. `--rollback` ratifies the restored release again.

---

## 7. Amendment (2026-12-13): every role's lessons evolve across all projects

**Status: draft.** The operator's words, 2026-12-13: "006 ammendment: yes and ensure that all agents evolve across all projects that's the point." This answers the operator's go-ahead for a remedy to doctor's lessons-lock failures, and widens it to the point the operator named: what a role learns in one project should reach that role in every project. It needs a cross-family red-team read (it changes what a terminal remedy may ratify) and then the operator's approval.

### 7.1 Found (code read 2026-12-13, at `1f9d6848`)

- **One read, two scopes, already.** Every role reads its operator lessons (`operator/ratified/memory/agents/<role>/lessons.md`, cross-project) and then its workspace lessons (`local/ratified/…`), merged in `WorkspacePaths::load_snapshot_with` (`crates/delphi-engine/src/workspace.rs` ~342-352). The daemon's seats, host packs, `get_agent` and `query_memory` all use it. So the cross-project path exists. What is broken is everything that feeds it.
- **Writes stay in one project.** The single writer, `customize::apply_lesson` (`crates/delphi-engine/src/customize.rs` ~461), takes a scope. `delphi teach` and `delphi learn keep` default to workspace scope (`learn_teach.rs` ~111, `learn_keep.rs` ~79), and console `/teach` is fixed to it (`teach.rs` ~65). No path promotes a workspace lesson to the operator file (`promote.rs` moves records, not lessons).
- **Two required lists from two sources.** Doctor check 3 requires the workspace lock to pin the **seed's** lessons, 10 roles (`required_workspace_entries`, `crates/delphi/src/doctor.rs` ~1488). It requires the operator lock to pin **`ROLES`**, 13 roles (`operator_required_entries`, `crates/delphi/src/home.rs` ~760). The seed has no `administrator`, `assistant` or `advocate` lessons, and `init` gives those roles an empty workspace folder.
- **Nothing migrates.** `init_operator_home` writes a stub and pin for every role, but returns early when `operator/ratified.lock` exists (`home.rs` ~715). `delphi update` touches only `base/`. A home or workspace made under an older role list never gains the newer roles. On the operator's install, the operator home and the `default` and `delphi` workspaces hold 9 roles. They lack `messenger` and `validator`, and the operator home also lacks the 3 unseeded roles. Doctor reports this as 7 `fail` lines with no remedy (2 workspace, 5 operator).
- **Retired roles linger.** `integrator` (renamed `messenger`) is still a file and a pin in the operator home and two workspaces, and doctor says nothing. Nothing compares pins with `ROLES`.
- **A missing pin reads as nothing.** A missing or unpinned workspace lessons file is skipped silently at read time, so a role runs without its lessons and no line says so.

### 7.2 The rules

1. **One list.** The roles whose lessons are required, at both scopes, are `delphi_engine::frontmatter::ROLES` (`operator` excluded). The repo seed carries a `memory/agents/<role>/lessons.md` for each, with frontmatter and `active_rules: 0` for the three roles that have none today. A unit test fails when the seed's roles and `ROLES` differ, so a new role cannot ship without its lessons file.
2. **The operator scope is where a role's lessons grow.** `delphi teach`, `delphi learn keep` and console `/teach` default to **operator scope**. `--scope workspace` (console: `/teach --workspace`) keeps a lesson to one project, for a rule that names that project's code, people or paths. The confirmation line names the scope it wrote to. The scope choice changes only where the file is written. The lesson is still shown and confirmed as today, and the Rule of 25 and byte caps (§5 check 4) still hold per file.
3. **Promotion.** `delphi learn promote <role> <rule-id>`, at a terminal, moves one workspace lesson to the operator file. It shows the rule and both files' rule counts, and asks for a typed `yes` (the `retro_cmd::confirm` prompt). It writes both files through `ratify::edit_pinned`, so both pins move together. It refuses when the operator file is at its cap and names the rule count. There is no bulk form.
4. **The missing-file remedy.** `delphi doctor --fix` gains one remedy, offered once for each required lessons file that is missing from a lock, at either scope:
   - With no file on disk, it writes the release's seed bytes for that role (the embedded seed, which by rule 1 always exists) and pins them.
   - With a file on disk that is not pinned, it shows the file in full and pins **those exact bytes**. It never edits them.
   - Each file is its own question with a typed `yes`. Anything else skips that file. `--yes` does not answer it, and without a terminal the remedy is not offered (test 12's exit `2` stands).
   - This amends §3.5. That section's closed list of remedies gains this one, and "never ratifies files in bulk" stays true: one file, one typed `yes`, with the operator at the terminal. Changed (drifted) protected files keep the `/ratify` hint only.
5. **The failure line names its remedy.** Check 3's line becomes `…: required entry missing from the lock; run \`delphi doctor --fix\` at a terminal to write and ratify it, one file at a time`.
6. **Retired roles.** Check 3 reports, as `warn`, each lessons file or pin whose role is not in `ROLES`. It names the renamed successor when one is known (`integrator` → `messenger`, kept in a small table beside `ROLES`). The same `--fix` remedy, with a typed `yes` per file, removes the pin and moves the file to `memory/agents/.retired/<role>/lessons.md` in the same scope. It never deletes the file. Carrying a retired role's rules into its successor is the operator's own `teach`; nothing merges them.
7. **A role that runs without its lessons says so.** When a required lessons file is missing or unpinned at read time, the snapshot loader writes one `warn` line to the error log (`specs/039`) per role and scope per daemon run. A host pack's `get_agent` result gains the field `lessons_missing: [<scope>, …]`. Reads still skip the file; nothing loads unratified bytes.

### 7.3 What it does not change

- **Updates stay out** (§3.7, `specs/036` R2). `delphi update`, auto-refresh, `delphi sync` and every non-terminal path still write, pin and ratify nothing under the operator's memory or a workspace's `local/memory/`. They may not create a missing lessons file either. Only rule 4's remedy and the existing writers (`teach`, `learn keep`, `/ratify`, rule 3's promote) do.
- **No agent writes a lesson by itself.** `propose_note` still only stages a note. Rules 2 and 3 move where an operator-confirmed lesson lands, not who confirms it.
- **Reads are unchanged.** Operator lessons first, workspace lessons second, ratified copies only, a tampered operator file still an error.
- **Team lessons** (`team/`, `specs/007`) and Xenia sharing between operators (`specs/011`) are out of scope. "Across all projects" here means all projects of one operator on one Delphi home.

### 7.4 Acceptance criteria

- **AC-7-1.** A unit test lists the seed's lessons roles and `ROLES` minus `operator`, and fails when they differ. The seed gains `administrator`, `assistant` and `advocate`. `required_workspace_entries` and `operator_required_entries` derive the lessons part from the same function.
- **AC-7-2.** `delphi teach <role> …` with no `--scope` writes the operator file and pin and prints `operator`. `--scope workspace` writes the workspace file. Console `/teach` behaves the same, with `/teach --workspace`. Existing tests that assume workspace scope are updated to pass the flag.
- **AC-7-3.** `delphi learn promote` moves exactly one rule. Both files' `active_rules` and pins update, and `doctor` check 3 stays `ok`. It refuses without a terminal (exit `2`), on any answer but `yes`, and when the operator file has 25 rules.
- **AC-7-4.** In a fixture home built with a 9-role lock (an older `ROLES`), `doctor --fix` at a pty offers one question per missing file (5 operator, 2 workspace). `yes` to one writes the seed bytes and pins them, and check 3 for that file turns `ok`. `no` leaves it `fail`. An existing unpinned file is pinned byte-for-byte after `yes`, and its bytes are unchanged. `--yes` answers none of them.
- **AC-7-5.** Check 3's missing-entry line contains `delphi doctor --fix`.
- **AC-7-6.** An `integrator` file and pin produce a `warn` naming `messenger`. After `yes`, the pin is gone and the file is at `memory/agents/.retired/integrator/lessons.md` with the same bytes.
- **AC-7-7.** A daemon snapshot with a required workspace lessons file unpinned logs one `warn` (not one per call), and `get_agent` returns `lessons_missing: ["workspace"]`.
- **AC-7-8.** Test 1 (Zone 3 non-interference) and test 15 still pass: `delphi update` across a release that adds a role creates no lessons file and no pin.

§6 test 12 is extended by AC-7-4 and AC-7-6. A new test 16 (Lessons-Across-Projects Test) covers AC-7-2 and AC-7-3, with two workspaces: a lesson taught in one appears in the other's `get_agent` pack.

### 7.5 Options considered

| Option | Test | Verdict |
| :-- | :-- | :-- |
| A. Operator scope by default, workspace by flag, promote per rule, terminal remedy per file (above) | AC-7-1 to -8 | **Recommended**: the operator's point holds by default, a project-only rule is still one flag away, and every new pin needs the operator's typed `yes` |
| B. Keep workspace default; add only promote | AC-7-3 | Rejected: lessons stay in one project unless the operator remembers to promote each one, the opposite of "that's the point" |
| C. Write every lesson to both scopes | a duplicate-rule fixture | Rejected: doubles each rule against two 25-rule caps and leaves two copies to drift |
| D. Let `delphi update` create missing lessons stubs and pins | AC-7-8 | Rejected: an update would ratify under operator memory, which §3.7 and `specs/036` R2 forbid |
| E. Let `doctor --fix` ratify all missing files with one `yes` | none | Rejected: bulk ratification, which §3.5 forbids; seven questions once is a small cost |

### 7.6 Slices

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| L1 | Rules 1, 5, 7: seed files for the three roles, one required list, the seed-equals-`ROLES` test, the failure line, read-time warn and `lessons_missing`; AC-7-1, -5, -7 | none |
| L2 | Rules 4, 6: the `doctor --fix` remedy and retired-role handling; AC-7-4, -6, -8; test 12 extended | L1 |
| L3 | Rules 2, 3: operator default scope, `/teach --workspace`, `learn promote`; AC-7-2, -3; test 16 | L1 |

About 2 h, 3-4 h and 3-4 h. L2 and L3 may go in one same-spec bundle. L2 is the riskiest (it ratifies), so it goes last.

### 7.7 Not verified

- Whether every existing operator lesson is safe to apply in every project. Lessons already in the operator file were written there on purpose. Rule 2 changes only the default for new ones.
- How fast the operator file reaches its 25-rule cap once every project feeds it. The cap and the Rule of 25 review are unchanged. If it fills, that is a reason to revisit the cap, not to split by project silently.
- Whether `librarian` (in `delphi_bundle::ROLES`, not in the canonical list) should count as a role here. It is not in `ROLES`, so this amendment treats it as not required.
