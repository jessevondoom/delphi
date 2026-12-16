---
id: spec-006-installer-and-updater
title: "006: Multi-Operator Distribution, Installer & Three-Zone Updater Engine"
author: architect
timestamp: 2026-10-23T07:54:00Z
status: approved   # by the operator, 2026-10-23, after Council 002; amendments 004-A1, 006-A1..A6 approved by the operator 2026-10-23 to 2026-10-25 and folded in
amendments: "2026-12-16, PROPOSED, not approved (draft PR on branch spec/006-a7-install-hardening): 006-A7 (§9), an install or upgrade ends in a state you can name, and a failed step never leaves a bad one; its host-plugin part is spec 074's amendment A1, in its own draft PR; its caller contract is spec 120's amendment A1, in its own draft PR. 2026-12-13, approved by the operator ('approve 1182'; PR #1182 at 57973dcc, after cross-family red-team reads t_0001-t_0003, the last with no P0): §7, every role's lessons evolve across all projects; one role list, evidence-proposed promotion to operator scope, a seed-only doctor --fix remedy with one typed yes per file (amends §3.5), retired-role archiving; slices L1-L3. 2026-12-13, approved by the operator ('spec 006 ammenment for 1181 is approved'; PR #1181 at 771b88dac6b2): erratum E1, a working folder that was deleted resolves from $PWD, then $CLAUDE_PROJECT_DIR, and otherwise refuses; it never falls through to the `default` workspace (§3.1; tracker 006/E1). 2026-12-09, approved by the operator ('approve and merge 1097'; minor, 'consider it approved'): the dev channel is built on request, not on every push to main (§3.6). 2026-11-21, by the operator's instruction to fix the Stage 0 defects ('fix them all in the order you see fit'; V3-13), for review in its pull request: an empty DELPHI_HOME counts as unset, as in install.sh (§2.2 item 3). 2026-11-14, approved by the operator (spec 074 §10, 'do all 4. make any needed spec adjustments.'): ~/.local/bin/delphi is the path a host plugin launches (§2.2 item 4). 2026-11-04, approved by the operator (spec 074, 'approve 074'): the installed binary path is a stable contract (§2.2 item 4). 2026-11-02, approved by the operator ('work on a fix'): raise self-update safety limits for embedded model and seed vectors (MAX_ARCHIVE 512 MiB, MAX_BINARY 384 MiB; §4)"
approved_by: "operator (2026-10-23; E1 erratum on 2026-12-13, PR #1181, at 771b88dac6b2, \"spec 006 ammenment for 1181 is approved\"; §7 on 2026-12-13, PR #1182, at 57973dcc, \"merge 1185, approve 1182 and merge it when ready, build 154 next and approve PRs for D1/A1/S2/S1/H1/I1 split as you see fit\"); §8 on 2026-12-14, PR #1222, \"approve 1225, 1222, and 1220. merge 1225, 1222, and 1220.\""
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

> **Amendment, §8 (approved 2026-12-14, PR #1222):** scout fetch failures become source health in the app (138b V6), not lessons.

> **Amendment, §9 (006-A7, PROPOSED, not approved):** an install or upgrade ends in a state you can name, and a failed step never leaves a bad one. Its host-plugin part is spec 074's amendment A1, in its own draft PR.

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
4. **Stable binary path (amendment, spec 074, 2026-11-04).** The path an install writes is a contract other programs may rely on (an MCP host's `.mcp.json`, an `--absolute` snippet): the bootstrap script installs to `$DELPHI_INSTALL_DIR/delphi` (default `~/.local/bin/delphi`), `delphi update` replaces that same file in place and never moves it, and Homebrew's `bin/delphi` symlink is stable across upgrades (the versioned Cellar path is not). *Amendment, 006 A7 (proposed):* after a successful install or update, a receipt (A7.5 step 7) records the identities and backups of the last run. It gives no authority beyond A7.7. `delphi mcp --check` and `delphi doctor` report from filesystem facts whether a stable path holds this binary. *Amendment, spec 074 §10.1, 2026-11-14:* `~/.local/bin/delphi` is the one path a host plugin launches. A default bootstrap install is that file; a custom `--dir` or a Homebrew install is reached through a symlink there, which only `delphi connect` (in a plan the operator consents to) or the operator makes. The installer, `delphi update` and the daemon never make or replace it. *Amendment, spec 074 §11, 2026-11-15:* the bootstrap script installs another GitHub repository's releases when `DELPHI_REPO=owner/repo` is set (a fork); it says so on stderr, and the checksum and attestation it verifies are that repository's.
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
├── bin/delphi.prev               # previous program, kept beside the installed one, for `delphi update --rollback`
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
- **Workspace resolution:** `delphi` (and `doctor`) find the workspace by walking up from the current directory to its git root, then looking for workspaces whose `config.toml` `projects` contains that root. Exactly one match is used. With several matches, `--workspace <name>` is required (or `DELPHI_WORKSPACE`). With none, bare `delphi` creates one (§3.5; other commands say to run `delphi` or `delphi init --project <root>`). Outside any git repo, the `default` workspace is used if it exists (§3.5); otherwise `--workspace` is required. A working folder that can no longer be read (it was deleted under a running host) is not "outside any git repo": resolution starts from `$PWD`, then `$CLAUDE_PROJECT_DIR`, and with neither it refuses unless a workspace is named (erratum E1, 2026-12-13).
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
5. **Stage, Back Up, Commit (the single protocol of §9, A7.5):** this step is the only place the program is replaced. It runs, in this order, under the destination locks (A7.9):
   1. stages the program, the console UI and the app next to their targets and verifies them (the staged program runs, against the old UI too);
   2. runs the schema rollback guard and the `--review` gate;
   3. makes durable backups of every installed file it will replace, and publishes the journal;
   4. renames the staged program into place (`POSIX rename()`). This rename is the only commit.

   The backup of the program is `delphi.prev`, beside the program, the name `selfupdate` uses (the earlier text said `$DELPHI_HOME/bin/delphi-prev`). It is written as `delphi.prev.<runid>` and becomes the kept `delphi.prev` when the receipt is published and the backup is promoted (A7.5 step 7). After the commit the new program runs steps 4, 3 and 6 as journaled, resumable follow-ups.
6. **SQLite Schema Migration & Re-Index:** Copies `state.db` to `state.db.bak-<version>` first, then runs migrations in a single transaction and incrementally re-indexes modified Markdown files. Because `state.db` is derived (`specs/004` §3.1), a failed migration falls back to a full `delphi kb reindex`. A new embedding model, embedding format or chunker version is handled inside the index, not by a migration: the vectors are made again, or every document is read once (`specs/004` §3.3, §3.5, §3.7).
7. **Rollback (`delphi update --rollback`, Step 5; was `delphi rollback`, 006-A5):** restores `delphi.prev`, `state.db.bak-<version>`, and the previous `base/` and `local/ratified/` snapshots. It refuses if `events.jsonl` has gained events in a newer schema since the update. The program, console UI and app are restored by A7.5 step 8, which is resumable and accepts a journal that proves a partial follow-up.

**Order of execution.** The steps keep their numbers because other sections cite them. They run in this order:
1. step 1;
2. step 2;
3. step 5, items 1 to 4 (stage, back up, publish the journal, commit);
4. the follow-ups, journaled and resumable: step 4 (merge), step 3 (ratify, which needs `base/` refreshed first), step 6 (migration and re-index), the console UI and app swaps, and the plugin step;
5. the receipt, then restarting daemons (`--no-restart` skips that).

A failure before the commit in step 5 leaves the installed program, console and app unchanged. A failure after it leaves a state the A7.4 contract names, and a rerun resumes.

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

**Status: approved** by the operator, 2026-12-13 ("merge 1185, approve 1182 and merge it when ready, build 154 next and approve PRs for D1/A1/S2/S1/H1/I1 split as you see fit"; PR #1182 at 57973dcc, after the three red-team reads in §7.7). The operator's words that asked for it, 2026-12-13: "006 ammendment: yes and ensure that all agents evolve across all projects that's the point." This answers the operator's go-ahead for a remedy to doctor's lessons-lock failures, and widens it to the point the operator named: what a role learns in one project should reach that role in every project, within the charter's rule that learning broadens on evidence and ratification. Revised after each red-team read (§7.7).

### 7.1 Found (code read 2026-12-13, at `1f9d6848`)

- **One read, two scopes, already.** Every role reads its operator lessons (`operator/ratified/memory/agents/<role>/lessons.md`, cross-project) and then its workspace lessons (`local/ratified/…`), merged in `WorkspacePaths::load_snapshot_with` (`crates/delphi-engine/src/workspace.rs` ~342-352). The daemon's seats, host packs, `get_agent` and `query_memory` all use it. So the cross-project path exists. What is broken is everything that feeds it.
- **Writes stay in one project.** The single writer, `customize::apply_lesson` (`crates/delphi-engine/src/customize.rs` ~461), takes a scope. `delphi teach` and `delphi learn keep` default to workspace scope (`learn_teach.rs` ~111, `learn_keep.rs` ~79), and console `/teach` is fixed to it (`teach.rs` ~65). No path promotes a workspace lesson to the operator file (`promote.rs` moves records, not lessons).
- **Two required lists from two sources.** Doctor check 3 requires the workspace lock to pin the **seed's** lessons, 10 roles (`required_workspace_entries`, `crates/delphi/src/doctor.rs` ~1488). It requires the operator lock to pin **`ROLES`**, 13 roles (`operator_required_entries`, `crates/delphi/src/home.rs` ~760). The seed has no `administrator`, `assistant` or `advocate` lessons, and `init` gives those roles an empty workspace folder.
- **Nothing migrates.** `init_operator_home` writes a stub and pin for every role, but returns early when `operator/ratified.lock` exists (`home.rs` ~715). `delphi update` touches only `base/`. A home or workspace made under an older role list never gains the newer roles. On the operator's install, the operator home and the `default` and `delphi` workspaces hold 9 roles. They lack `messenger` and `validator`, and the operator home also lacks the 3 unseeded roles. Doctor reports this as 7 `fail` lines with no remedy (2 workspace, 5 operator).
- **Retired roles linger.** `integrator` (renamed `messenger`) is still a file and a pin in the operator home and two workspaces, and doctor says nothing. Nothing compares pins with `ROLES`.
- **A missing pin reads as nothing.** A missing or unpinned workspace lessons file is skipped silently at read time, so a role runs without its lessons and no line says so.

### 7.2 The rules

The charter sets the direction: "Learning starts in the narrowest scope and broadens only on evidence and ratification" (`GOVERNANCE.md` §4.1, Tier 1). So every lesson still starts in its workspace, and what changes is that broadening is no longer left to chance. A lesson that proves itself in a second project is put in front of the operator to follow them everywhere, and every role carries an operator lessons file in every project to receive it.

1. **One list.** The roles whose lessons are required, at both scopes, are `delphi_engine::frontmatter::ROLES` (`operator` excluded). The repo seed carries a `memory/agents/<role>/lessons.md` for each, with frontmatter and `active_rules: 0` for the three roles that have none today. A unit test fails when the seed's roles and `ROLES` differ, so a new role cannot ship without its lessons file.
2. **Evidence proposes the spread.** When a lesson is kept at a terminal (`delphi teach`, `delphi learn keep`) in a workspace, Delphi looks for the same lesson active for the same role in another workspace on this home. It reads only `local/ratified/` copies whose `blake3` matches that workspace's lock. "The same" means equal `T` and `D` text after Unicode NFC, ASCII case folding, collapsing runs of whitespace and dropping one trailing period; every other character, punctuation included, must match. On a match, the keep's confirmation shows both lessons in full (`T`, `D`, `F`, origin). It offers, as a separate typed `yes` under rule 3's whole contract (terminal, caps, path checks, audit), to make it an operator lesson instead:
   - The operator file is written first, then each matched workspace copy is removed, each through `ratify::edit_pinned`. A failure part-way leaves at worst a duplicate, never a lost rule or an unpinned file.
   - Workspace B (where the keep runs) is never written when the answer is `yes`: the lesson goes to the operator file instead.
   - If the `F` lines differ, nothing is removed: the new keep's exact text goes to the operator file and the matched workspace copies stay, for the operator to unteach.
   - If rule 3's checks fail (cap, path), no offer is made and the keep says why.
   Console `/teach` makes no offer: it prints the match and the `delphi learn promote` command to run at a terminal. `delphi learn candidates [<role>]` lists (a) every lesson active in two or more workspaces and not yet at operator scope, and (b) every workspace lesson whose `T` and `D` match an operator lesson, marked `shadowed` (and `F differs` when it does). It is read-only: it shows, never promotes. The confirmation line of every keep names the scope written. `--scope operator` stays available for a rule the operator already knows is general; it is the operator's explicit act at a terminal.
3. **Promotion is the operator's act, one rule at a time.** `delphi learn promote <role> <rule-id>` moves one workspace lesson to the operator file. `<rule-id>` is the lesson's id as `delphi learn lessons` lists it. Its contract:
   - It runs only at a terminal (`/dev/tty` opened directly, pending input flushed before the prompt; `--yes` does not answer it). No agent tool, relay or daemon method can start it.
   - It shows the rule, its origin and both files' rule counts, then asks for a typed `yes`.
   - Before writing, it runs the checks every keep runs on the destination file: the Rule of 25, 6,144 bytes, 350 characters a rule, frontmatter, secret shapes. It also rejects a rule that contains the operator's expanded home folder path, the literal forms `$HOME`, `${HOME}` and `~/`, or a registered project's root, both as registered and as canonicalized (never a bare folder name). Such a rule stays workspace-only.
   - If the operator file already holds a rule with that id, the moved rule takes the next free id, and the new id is printed.
   - It writes the operator file first, then the workspace file, through `ratify::edit_pinned`. It appends an audit entry to `operator/audit` (`{action: promote, role, from, blake3}`).
   - It refuses when the operator file is at its cap and names the rule count. There is no bulk form.
4. **The missing-file remedy writes release bytes only.** `delphi doctor --fix` gains one remedy, offered once for each required lessons file that is missing from a lock **and** missing from disk, at either scope:
   - At workspace scope it writes the release's embedded seed for that role, after checking its `blake3` against the running binary's `core-manifest.json` entry.
   - At operator scope it writes the operator stub, produced by the one function `init_operator_home` uses, and checks the written bytes against that function's output (stubs are not in the manifest).
   - Seed and stub bytes are release content: the trust §3.7 already gives a release file. Some seeds carry rules (today `builder` has 8 and `architect` 1). So before the `yes`, the remedy prints the file's rule count and its rules.
   - Each file is its own question with a typed `yes`, read from `/dev/tty` with pending input flushed. Anything else skips that file. `--yes` does not answer it, and with no controlling terminal the remedy is not offered (test 12's exit `2` stands).
   - **A file on disk with no pin is never adopted here.** If its bytes equal the seed or stub, it is treated as above. Otherwise check 3 reports `unratified content (differs from the release seed)`. Under `--fix`, doctor stages the file as a proposal (`local/proposals/`, or `operator/proposals/` at operator scope) and prints the `/ratify` command. Staging refuses a symlink in any path component below the root. `/ratify` shows it as a diff against the seed at workspace scope and the operator stub at operator scope. The diff shows escaped all C0 and C1 controls except newline and tab, carriage returns, and every Unicode format character (category `Cf`: bidirectional overrides, zero-width characters, `U+FEFF`, and the tag characters `U+E0000`-`U+E007F`). Before pinning a lessons file, `/ratify` runs rule 3's checks (Rule of 25, 6,144 bytes, 350 characters a rule, `active_rules` equal to the rule headings, frontmatter, secret shapes). Its apply is bound to the hash shown. If `/ratify` cannot yet stage and apply operator-scope proposals, L2 adds that.
   - **Plain `delphi doctor` writes nothing** (§3.5): no proposal, no pin, no file.
   - **A pinned file that is missing or differs from its pin is tampering, not a missing file.** Check 3 keeps a separate `fail` line for it, the snapshot load fails at both scopes, and this remedy does not touch it.
   - For `memory/agents/*/lessons.md`, check 3 requires a pin ($L_5$). Provenance tier $L_4$ alone is `fail`, matching what the read path loads.
   - The remedy writes through a temporary file, `fsync` and `rename`, and refuses a symlink in any path component below the operator or workspace root. It appends an audit entry to `operator/audit` (`{action: seed, role, scope, blake3}`).
   - This amends §3.5. Its closed list of remedies gains this one, and "never ratifies files in bulk" stays true: one file, one typed `yes`, release bytes only, shown first.
5. **The failure lines name their remedy.** Check 3's lines become `…: required entry missing from the lock; run \`delphi doctor --fix\` at a terminal to write the release copy`; `…: unratified content (differs from the release seed); run \`delphi doctor --fix\` to stage it, then review it with /ratify`; and, unchanged in substance, `…: does not match its pin (tampered or edited)`.
6. **Retired roles.** A role is retired when it is in neither `ROLES` nor the roles of an installed, ratified bundle. Check 3 reports, as `warn`, each lessons file or pin of a retired role, naming the successor when one is known (`integrator` → `messenger`, kept in a small table beside `ROLES`). The `--fix` remedy, with a typed `yes` per file under the same terminal rules, does three things in order:
   - It checks that the role id is a path-safe slug (`[a-z0-9-]+`), then moves the file, bytes unchanged, to `memory/archived/<role>-<first 8 hex of its blake3>.lessons.md` in the same scope, refusing symlinks. That folder is outside the active `memory/agents/` tree and the ratified copies, and check 3 does not scan it. A pin whose file is already gone has no file to move.
   - It records `(role, blake3)` in an `[archived]` table of that scope's lock and removes the active pin. When the file differs from its pin, both hashes are recorded.
   - It appends an audit entry to `operator/audit` (`{action: archive, role, scope, blake3}`).
   Afterwards check 3 is silent for that role. The active path is free, so a later release that puts that role back in `ROLES` starts it from its own seed through rule 4. A bundle role's lessons follow the bundle's own install, which this amendment does not change. `/ratify` refuses a proposal whose `(role, blake3)` matches an archived entry, and an archived pin is never loaded. Carrying a retired role's rules into its successor is the operator's own `teach`. Nothing merges them.
7. **A role that runs without its lessons says so.** "Unpinned" means no active pin in the lock (rule 4 covers a pin that does not match). When a required lessons file is missing or unpinned at read time, the snapshot loader writes one `warn` event to the error log (`specs/039`) per role and scope, per daemon or MCP server process. It never writes to stdout or to any agent's context, and never changes a lock or a file. A host pack's `get_agent` result gains the field `lessons_missing: [<scope>, …]`, folded into its `pack_hash`, so a repair changes the hash. Reads still skip the file, and nothing loads unratified bytes.

### 7.3 What it does not change

- **Updates stay out** (§3.7, `specs/036` R2). `delphi update`, auto-refresh, `delphi sync` and every non-terminal path make **zero writes** under the operator's memory or a workspace's `local/memory/`, and zero changes to their pins, archived pins included. They may not create a missing lessons file either. Only rule 4's remedy, rule 6's archive, and the operator's own writers (`teach`, `learn keep`, `learn promote`, `/ratify`) do.
- **The default scope stays workspace** (`GOVERNANCE.md` §4.1). Making operator scope the default would need a charter amendment at a terminal; see §7.5 option F.
- **No agent writes or promotes a lesson.** `propose_note` still only stages a note. `learn candidates` only lists, and console `/teach` only points to the terminal command.
- **Reads are unchanged.** Operator lessons first, workspace lessons second, ratified copies only, a tampered operator file still an error.
- **The local confirmations here confirm intent; they are not a defence against a process with the operator's own reach** (`GOVERNANCE.md` §5.13). What they guard against is unratified content from sync, bundles, imported repos and Delphi-mediated agent work.
- **Team lessons** (`team/`, `specs/007`) and Xenia sharing between operators (`specs/011`) are out of scope. "Across all projects" here means all projects of one operator on one Delphi home.

### 7.4 Acceptance criteria

- **AC-7-1.** A unit test lists the seed's lessons roles and `ROLES` minus `operator`, and fails when they differ. The seed gains `administrator`, `assistant` and `advocate` with `active_rules: 0`. Every seed's `active_rules` equals its count of rule headings. `required_workspace_entries` and `operator_required_entries` derive the lessons part from one function, and `init_operator_home` and the remedy share one stub function.
- **AC-7-2.** With a lesson active and pinned for `builder` in workspace A:
  - Keeping it in workspace B with different case and spacing prints both lessons and offers operator scope. `yes` leaves it once in the operator file and in neither workspace file: the operator pin and workspace A's pin change, workspace B's file and pin are unchanged, and one audit entry is written.
  - Answering `no` keeps it in B, after which `delphi learn candidates` lists it. After `yes`, candidates does not list it.
  - A lesson differing only in `!=` against `==`, or `--no-verify` against `no verify`, is not a match.
  - A matching lesson with a different `F` line writes the operator copy and removes nothing, after which `candidates` lists workspace A's copy as `shadowed, F differs`.
  - A workspace A copy whose bytes do not match A's lock is not a match.
  - Console `/teach` with a match writes the workspace copy and prints the `delphi learn promote` command.
- **AC-7-3.** `delphi learn promote` moves exactly one rule, updates both files' `active_rules` and pins, writes one audit entry with a `blake3`, and leaves check 3 `ok`. On an id collision it takes the next free id and prints it. It refuses with no terminal (exit `2`, nothing written), on any answer but `yes`, with `--yes` and no typed answer, with 25 rules in the operator file, and for a rule containing `$HOME`, `~/` or a registered project's absolute root. It accepts a rule that only contains that project's folder name as a word.
- **AC-7-4.** In a fixture home built with a 9-role lock and missing files, `doctor --fix` at a pty offers one question per missing file (5 operator, 2 workspace), each showing the rule count. The fixture includes a missing `builder` workspace seed, and its 8 rules are printed before the question.
  - `yes` writes bytes equal to the seed (workspace, `blake3` equal to the manifest's) or to the stub function's output (operator), pins them, writes an audit entry, and check 3 for that file turns `ok`.
  - `no` leaves it `fail`. `delphi doctor --fix --yes` at a pty still asks.
  - `printf 'yes\n' | delphi doctor --fix` writes nothing and exits `2`.
- **AC-7-5.** At both scopes, an unpinned lessons file that differs from the seed is never pinned by `doctor --fix`.
  - Plain `delphi doctor` leaves the home byte-identical and names `doctor --fix` and `/ratify`.
  - `doctor --fix` stages one proposal, whose `/ratify` diff shows an embedded `\x1b[2K`, a `\r`, a U+202E, a U+200B and a U+E0041 as escapes. A staged file with 26 rules, or with `active_rules: 0` over 10 rule headings, is refused at apply.
  - A symlink at the file or at a parent folder below the root is refused.
  - Bytes changed between display and apply abort the apply on hash mismatch.
  - A pinned file whose bytes differ is reported as not matching its pin and fails the snapshot load.
- **AC-7-6.** An `integrator` file and pin produce a `warn` naming `messenger`. After `yes`:
  - The file is at `memory/archived/integrator-<8 hex>.lessons.md`, byte-identical, with `(integrator, blake3)` in `[archived]` and one audit entry.
  - Running `delphi doctor` again reports nothing for `integrator`.
  - A fixture release that puts `integrator` back in `ROLES` then gets its own release seed at the free path through the rule 4 remedy.
  - A retired pin whose file is already gone is archived without error.
  - A `/ratify` proposal carrying the archived bytes is refused.
  - A lessons file for a role defined only by an installed, ratified bundle (e.g. `librarian`) is not reported as retired.
- **AC-7-7.** At workspace scope and at operator scope, a daemon snapshot with a required lessons file unpinned logs one `warn` event per process (not per call), writes nothing to stdout, and leaves the lock byte-identical. `get_agent` returns `lessons_missing: [<that scope>]`, and its `pack_hash` changes once the remedy pins the file.
- **AC-7-8.** §6 test 1 (Zone 3 non-interference) and test 15 (update ratification) still pass, and `delphi update` across a release that adds a role creates no lessons file, no pin and no archived entry.

§6 test 12 is extended by AC-7-4, AC-7-5 and AC-7-6. A new test 16 (Lessons-Across-Projects Test) covers AC-7-2 and AC-7-3 with two workspaces: a lesson promoted from one appears in the other's `get_agent` pack.

### 7.5 Options considered

| Option | Test | Verdict |
| :-- | :-- | :-- |
| A. Workspace default; evidence (the same lesson in a second project) proposes operator scope; per-rule promote; the terminal remedy writes release seed bytes only (above) | AC-7-1 to -8 | **Recommended**: inside the charter's "narrowest scope, broadens on evidence and ratification", and no rule spreads without the operator's typed `yes` |
| B. Workspace default; promote only, no candidates | AC-7-3 | Rejected: lessons stay in one project unless the operator remembers each one, the opposite of the operator's point |
| C. Write every lesson to both scopes | a duplicate-rule fixture | Rejected: doubles each rule against two 25-rule caps and breaks the charter's narrowest-first rule |
| D. Let `delphi update` create missing lessons stubs and pins | AC-7-8 | Rejected: an update would write under operator memory, which §3.7 and `specs/036` R2 forbid |
| E. Let `doctor --fix` adopt an existing unpinned file after showing it | AC-7-5 | Rejected (red-team P0, t_0001): it launders planted or synced bytes into always-loaded instructions through a repair habit; `/ratify` with a sanitized diff is the path |
| F. Operator scope as the default for every new lesson | needs a charter change | Rejected here: it inverts `GOVERNANCE.md` §4.1 (Tier 1) and lets one project's rule reach every project on one keystroke. If the operator wants it, it is a charter amendment at a terminal, then a one-line change to rule 2 |

### 7.6 Slices

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| L1 | Rules 1, 7: seed files for the three roles, one required list, the seed-equals-`ROLES` test, read-time warn and `lessons_missing`; AC-7-1, -7 | none |
| L2 | Rules 4, 5, 6: the seed-only `doctor --fix` remedy and the failure lines that name it (rule 5 ships with its remedy), `/ratify` staging for unpinned content, retired-role archiving, audit entries; AC-7-4, -5, -6, -8; test 12 extended | L1 |
| L3 | Rules 2, 3: candidates, the second-project offer, `learn promote`; AC-7-2, -3; test 16 | L1 |

About 2 h, 5-6 h and 5-6 h. L2 and L3 may go in one same-spec bundle. L2 is the riskiest (it writes pins), so it goes last.

### 7.7 Review

A cross-family red-team read (t_0001, served by gemini-4-carbon-medium, 2026-12-13) returned `verdict: changes`. It could not open the draft's file and read the PR summary and the charter, so a second read of this text is owed before approval.

| Finding | Answer |
| :-- | :-- |
| P0: operator scope by default inverts `GOVERNANCE.md` §4.1 (Tier 1) and spreads one project's poisoned or local rule everywhere | Default stays workspace. Evidence (the same lesson in a second project) proposes the spread, and the operator's typed `yes` ratifies it (rule 2). Option F names the charter route. |
| P0: `doctor --fix` adopting an existing unpinned file launders untrusted bytes; terminal spoofing, habituation, TOCTOU, symlinks | The remedy writes release seed bytes only, checked against the manifest. Unpinned content goes to `/ratify` with an escaped diff bound to its hash. Temp, `fsync`, `rename` and no symlinks (rule 4; AC-7-5). |
| P1: a loop of `yes` answers is bulk ratification if stdin is piped; update must not touch operator memory or archive | `/dev/tty` with input flushed; a piped `yes` writes nothing (AC-7-4); updates make zero writes there, archive included (§7.3, AC-7-8) |
| P1: `learn promote` needs caps, scrubbing, operator-only | Its contract is in rule 3; AC-7-3 |
| P1: read-time side effects; retired IDs reactivating; untestable criteria | Reads never write and log to the error log only (rule 7). Archived pins are tombstones (rule 6). Each AC names a negative case. |
| P2: an audit entry for each pin change | Rules 2, 3, 4 and 6 append audit entries (`blake3`) |

A second read (t_0002, gemini-4-carbon-medium, 2026-12-13), of this file's text, returned `verdict: changes`. It found the operator-scope P0 fixed in direction and the adoption path closed, with these holes, each answered above:

| Finding | Answer |
| :-- | :-- |
| P0: operator stubs are not in `core-manifest.json`; seeds can carry rules | Workspace seeds are checked against the manifest. Operator stubs are checked against the shared stub function. The remedy prints the rule count and rules first, since `builder` ships 8 (rule 4; AC-7-1, AC-7-4). |
| P0: a tombstoned file left in place blocks a returning role or gets re-ratified | The file moves to `memory/archived/<role>-<hash>`. `/ratify` refuses archived bytes. Bundle roles are not "retired" (rule 6; AC-7-6). |
| P1: rule 2's inline offer skips rule 3's contract, reads unratified copies, and changes three locks in an unsafe order | Ratified copies only; rule 3's whole contract; operator written first; console only points to the terminal (rule 2; AC-7-2) |
| P1: stripping punctuation equates opposite rules; `F` lines ignored | Only NFC, case, whitespace and one trailing period. Both lessons shown. A different `F` removes nothing (rule 2; AC-7-2). |
| P1: plain doctor would write a proposal; operator-scope `/ratify`; tampered against unpinned; $L_4$ against the read path; parent symlinks | Plain doctor writes nothing. Staging only under `--fix`, operator-scope proposals added if missing. A separate tampered line and load failure. Lessons require a pin. Every path component checked (rule 4; AC-7-5). |
| P1: AC-7-2's timeline, an undefined `<rule-id>`, "project folder", missing negative cases | AC-7-2 rewritten. `<rule-id>` is defined, with collision handling. The project folder means its absolute root. Negative cases added to AC-7-3 to AC-7-7. |
| P2: audit entries for rules 2 and 6; `sha256` against `blake3`; `lessons_missing` and `pack_hash` | All audit entries use `blake3`. `lessons_missing` is folded into `pack_hash`. "Per run" means per process. |

A third read (t_0003, gemini-4-carbon-medium, 2026-12-13) found **no P0**, confirmed each earlier answer in the rule text, and returned `verdict: changes` for these, each answered:

| Finding | Answer |
| :-- | :-- |
| P1: AC-7-6 had a bundle role seeded by the remedy, which rules 1 and 4 do not cover | A returning role means a release that puts it back in `ROLES`. Bundle lessons follow the bundle's install (rule 6; AC-7-6). |
| P1: rule 2's "instead" against AC-7-2's three pins; a different-`F` leftover hidden from `candidates` | Workspace B is never written on `yes`. `candidates` also lists `shadowed` copies (rule 2; AC-7-2). |
| P2: the diff base at operator scope; invisible `Cf` and tag characters; caps at `/ratify` apply; staging symlinks; seeded rules shown | Diff against the stub at operator scope. All `Cf` escaped. `/ratify` runs rule 3's checks. Staging refuses symlinks. AC-7-4 prints `builder`'s 8 rules (rule 4; AC-7-4, AC-7-5). |
| P2: archiving a pin with no file; the archive folder and check 3; path-safe role ids | Handled in rule 6; AC-7-6 |
| P2: what `$HOME` means; registered against canonical roots; the audit path; L1 shipping the `--fix` hint before L2 | Rule 3 names the expanded home path and both root forms. Audit entries go to `operator/audit`. Rule 5 moves to L2. |

### 7.8 Not verified

- Whether exact-text matching (rule 2) finds enough repeats. Two projects may teach the same lesson in different words; a fuzzier match would need its own test against false merges. The candidates list is the place to measure it.
- How fast the operator file reaches its 25-rule cap once promotions feed it. The cap and the Rule of 25 review are unchanged.
- Whether `librarian` (in `delphi_bundle::ROLES`, not in the canonical list) should count as a role here. It is not in `ROLES`, so this amendment treats it as not required.

## 8. Amendment (2026-12-14, draft): scout fetch failures become source health, not lessons

**Status: approved** by the operator on 2026-12-14 (PR #1222), in their words: "approve 1225, 1222, and 1220. merge 1225, 1222, and 1220." Recorded by the orchestrator in the host session that holds the operator's turn (135 §20.3). Open decisions stand at their recommendations; the operator gave no other answer. A cross-family read of rev 2 (t_0018) is folded in; a delta read of rev 3 did not run (the agy idle clock; fix in PR #1234). Written by the architect from 138b-A8 OD-A8-2, which the operator accepted with 138b-A8 on 2026-12-13: "show them aggregated as health (V6) and stop recording a fetch failure as a lesson in the learning pipeline, in a separate amendment of `specs/006`". 
Revised after the cross-family red-team reads t_0006 and t_0018 (2026-12-14). The recommended options of the earlier OD-1 to OD-6 are now rules (§8.4); approving this text answers them.
**Amends:** `specs/114` §6 item 1 (the run note, and a run whose note is empty stages none), as built in M6 (#735); `specs/112` §2 item 2 (every `fetch_failed` entry gains its fixed word; a daemon run's entry gains `hosts`), with `schemas/research-record.schema.json`; `specs/138b` §19.8 Agents & Skills item 4 and §19.12's V6 row, and its table of what existing keys gain.
**Does not amend:** §7 (lessons across projects), `specs/098` §20 (R1's run-local host stop, R4's triage cards, D1b's fetch-request card), `specs/116` (the provisional tier), `specs/117` §3 (what `read` returns).

### 8.1 Found (code read 2026-12-14, at `f17c533a`)

- **The run note names kept pages, not failed fetches.** `research_run::teaches` (`crates/delphi-engine/src/research_run.rs` ~1248-1274) counts kept claims per query and per host **whose page was kept** (`PageYield`, ~1236). `research_note::staged` (`research_note.rs` ~94; staged at `service.rs` ~1481) stages that as one `learn.staged` event: trigger `run_note`, agent `scout`, kind `practice`, tier `L0`. Its "hosts that produced none" are hosts whose kept page gave no claim. It never names a failed fetch. 138b §19.8 calls these notes the scout's "failure notes", and the operator's V6 line ("found nothing at <host>") reads them so. The provisional tier keeps the note (`provisional_notes::is_source`, ~61), and `learn keep` can make it a scout lesson.
- **Fetch failures are counted, then lost.** `read_row` (`research_run.rs` ~1744-1805) counts each failed fetch in `Tally` under one word of `research_empty::fetch_word` (`research_empty.rs` ~92). It stops a host after its strikes (`HostFailures`, ~1183) and tells the record `refused(row.url, "fetch_failed")` **without the word** (`research_record.rs` ~502, ~992). Nothing adds these up across runs.
- **The fetcher's own refusals are recorded as `fetch_failed`.** `not_https`, `url_refused`, `address_refused`, `off_list` and `fetch_cap` come back from `deps.web.fetch` as errors and take the same path as a sent fetch (~1755-1797). Only the egress check's `refused` is recorded under its own word (~1744-1752). The schema's `reason` list has no word for the others.
- **Redirects.** The fetcher does not follow a redirect to another origin. It follows at most three same-origin redirects and checks each target (`fact_fetch.rs` ~6-11, ~61). It refuses a URL that is not https on port 443 or that carries credentials. The record keeps the URL the run asked for (`row.url`), and the host is `host_key(row.url)` (~1732, ~1778).
- **The record cannot attribute claims to hosts per run, and grows.**
  - A page entry is replaced when a later run reads the same URL (`Topic::page`, ~381).
  - Each list stops at 500 entries (`LIST_CAP`, ~37), but `runs` has no bound (`begin`, ~276; `continue_run`, ~417).
  - Claim ids are kept per topic.
  - Topics live under the workspace or under the project's folder (`specs/112` §2 item 1).
  - `finish` already writes per-run fields checked against fixed words (`skipped_hosts`, `archive_missed`, ~539-584). That is the pattern rule 3 follows.
- **`research_result` returns the runner's result.** `finish` stores it minus `answer` and `search_log` (~616-621), and `result_of` returns it (~730). Anything the runner puts in its result reaches the session that asked. `research_status` builds its fields one by one (~761-793).
- **Privacy.** `Library::is_private` takes a source id (`research_run.rs` ~219). A failed fetch has none. A record becomes `private: true` when any run rests on a private source (~334, ~636), so a later run can make an earlier one private. `kept_privately` marks a public page kept privately for its licence, not a private source (`library_private.rs` ~3-22). The app's `read` grant already returns private sources to the app (`specs/117` §3 item 3, `specs/120` §4.1).
- **A guard to reuse.** `delphi_core::pathguard::resolve_nofollow` (`pathguard.rs` ~550-612) walks a path with `O_NOFOLLOW` and opens only a regular, singly linked file, non-blocking.

### 8.2 The rules

1. **What a fetch failure is.** A fetch the daemon's research runner **sent** that returned no page, under one of these words of `research_empty::fetch_word`: `http_<status>` (status 100-599), `network`, `redirect`, `cloaked`, `not_text`, `too_large`, `other`. It belongs to the URL the run asked for and to that URL's host, wherever a same-origin redirect led. A redirect to another origin is not followed and is the asked host's `redirect`. A result kept as a lead after the host was stopped (`skipped_after_host_failure`) is a **skip**, not a failure. These are **not** fetch failures and make no host row:
   - a **pre-flight refusal**: `refused`, `not_https`, `url_refused` (a URL with credentials or a port other than 443 included), `address_refused` (also when it refused a redirect target), `off_list`, `fetch_cap`. It stays in the run's `empty` tally and its `refused` list.
   - a result the fetcher does not reach (`not_fetchable`).
   - an address a host handed back that the daemon did not fetch (`leads_unread`).
   - a fetch a host session makes with its own tools, which Delphi does not see.
2. **The run note no longer names hosts that produced nothing** (was OD-1, option (a)). `research_note::text` drops "hosts that produced none" and keeps "hosts that produced kept claims", "queries that produced kept claims" and "queries that produced none". A run whose note would then be empty stages no `learn.staged` event (this amends `specs/114` §6 item 1). The host "none" half is shown as health instead (rule 6).
3. **The record keeps the word and a per-run host summary.** It amends `specs/112` §2 item 2 and its schema:
   - Every `refused` entry with `reason: "fetch_failed"` gains `word`, one of `fetch_word`'s words, pre-flight words included. An `http_` word outside 100-599 is written as `other`. `url` stays the URL the run asked for. Readers of `reason` are unchanged.
   - The runner hands its host counts to `finish` under the result key `run_hosts`. `finish` removes `run_hosts` from `result` and from `results` before storing them, as it removes `answer`, so `research_result` never returns it. It then writes the run entry's `hosts`:
     - **What each item holds.** An object `{host, fetched, failed, skipped, pages_no_claims, claims, words: {<rule 1 word>: n}}`. `host` is `host_key`'s form: lower case, no trailing dot, a leading `www.` folded only when two or more labels remain. `fetched` counts requests sent. `claims` counts kept claims on that host's pages fetched in this run; a claim from an archived copy (`specs/119` §18) is not the host's.
     - **Which hosts are dropped.** A host that fails rule 5 or rule 4's private-host check is dropped **before** the cap.
     - **Order and cap.** The rest are ordered by `failed + skipped` descending, then `pages_no_claims` descending, then `host` ascending, and at most 50 are kept. Each keeps at most 8 words: the largest counts, ties by word. The number cut is written as `hosts_capped` when it is above zero.
     - **A daemon run with no eligible host** writes `hosts: []`, so it is counted as recorded.
   - No `hosts` is written for a run whose runner is `host` or `ingest`, or in a record that is `private: true` when the run finishes.
   - **Pruning, on every `finish`.** `hosts` is removed from every run entry that started more than 30 days ago, and from all but the newest 20 run entries that still carry it. A run inside the window that loses its `hosts` this way gains `hosts_pruned: true`.
   - No error text, page text or redirect target is kept anywhere in the record.
4. **Source health is derived, never stored.** `research_health::source_health(ws)` reads records and writes nothing.
   - **What it reads.** The workspace's records first, then each registered project's in registered order (`specs/112` §2 item 1). In each root it takes topic folders newest file first, then by topic id. Each `research/topics/<id>/record.json` is opened through `pathguard::resolve_nofollow`: no symlink in any component, a regular file with one link, opened non-blocking. Anything else is skipped and counted in `skipped_files`.
   - **Bounds.** A record whose file is older than the window is skipped before it is opened. Each record is read up to 4 MiB; a larger one is skipped and counted in `skipped_files`. Reading stops at 2,000 records or 64 MiB in all, with `truncated: true`.
   - **What it skips.** A record that is `private: true` now is skipped whole and counted nowhere.
   - **What it counts.** Runs whose `started` is at most 30 days old and at most 10 minutes ahead of now, rolling (was OD-3). A (topic id, run id) pair is counted once across roots. A daemon run in the window with no `hosts`, or with `hosts_pruned`, adds one to `unrecorded_runs` and to no row. Runs by `host` or `ingest` count nowhere.
   - **Per run.** A host is counted once: its first entry. Every other entry for it is dropped and counted in `dropped_entries`. All sums saturate.
   - **Private hosts.** A host that is the host of any source the operator holds private in the library is dropped and counted in `dropped_hosts`. "Private" means flagged private by the operator, or a pointer of kind `internal`, `file` or `person`; a `kept_privately` public page does not count. The set is built once per call, and `finish` uses the same check.
   - **One row per host.** Rows are formed only for hosts with `runs_nothing > 0`; the rest are counted in `healthy_hosts`. A row holds:
     - `host`;
     - `trusted`: `yes`, `no` or `mixed`, the current list's answer for the key and for its `www.` form, `mixed` when they differ;
     - `runs`: runs whose `hosts` name it;
     - `runs_nothing`: among those, runs with `claims` 0, failed, skipped or with no claim on its pages alike (was OD-4);
     - `failed`, `skipped`, `pages_no_claims`: sums;
     - `words`: `{word: n}`;
     - `last_run`: a date.
   - **Order:** share `runs_nothing / runs` descending (compared exactly, by cross-multiplication), then `runs_nothing` descending, then `failed + skipped` descending, then `host` ascending.
   - It writes nothing and adds no file, so it has no retention of its own. A row lasts as long as the records and run entries it is read from.
5. **Which hosts and words an entry may carry.** The check runs both when `finish` writes `hosts` and again on read. On write, a failing host is dropped. On read, an entry with any field that fails, or a host not in `host_key`'s canonical form, is dropped whole and counted in `dropped_entries`. A host passes only if:
   - it is ASCII labels of `[a-z0-9-]` (A-labels `xn--` allowed, never decoded), each 1-63 bytes, not starting or ending with `-`;
   - it has at least two labels and is at most 253 bytes;
   - it is not an IP literal and its last label is not all digits;
   - it has no `:`, `@`, `[` or control character;
   - it neither is nor is under any of this closed list: `localhost`, `local`, `localdomain`, `internal`, `intranet`, `lan`, `corp`, `home`, `private`, `home.arpa`, `test`, `invalid`, `onion`, `alt`. The documentation names `example`, `example.com`, `example.org` and `example.net` are admitted: they are public, and the fixtures use them.

   A word passes only if it is one of rule 1's words, with `http_` in 100-599. Every count is an integer from 0 to 2^32.
6. **V6 shows it, through one read under `read`** (was OD-2 (a) and OD-6 (a)). The app socket gains `app.source_health`, which takes no parameter. It is listed under `read` in `app_grants.toml` (a gate file, merged at a terminal) and in 138b's table of what existing keys gain. It returns the rows and `unrecorded_runs`, `healthy_hosts`, `dropped_hosts`, `dropped_entries`, `skipped_files` and `truncated`. The scout's page in Agents & Skills shows up to 10 lines in rule 4's order, built in code: "<runs_nothing> of <runs> runs found nothing at <host> in the last 30 days". Past 10 rows the page says "and <n> more". The host is printed as stored, in ASCII. Details holds the counts, words, `trusted` and the counters. A daemon without the method shows "source health is not available from this daemon".
7. **What still becomes a lesson.** Anything the operator keeps or teaches: `delphi teach`, `delphi learn keep` of any note (the narrowed run note included), and §7's promotion. A scout's own `note` or `propose_note` about a host stays an agent note, kept or dropped by the operator. The daemon stages nothing about a fetch failure on its own.
8. **Health decides nothing.** No fetch, skip, trust, triage card, fetch-request card, ranking or claim status reads `source_health` or a run's `hosts`. R1's host stop stays run-local. 098-A1 R4-R8 and D1b are unchanged. `source_health` is `pub(crate)` to the engine and reached only from the app-socket handler of rule 6.
9. **Nothing is migrated.** Run notes already staged or kept in the provisional tier stay until they expire (`LIFE_DAYS`, 30) or the operator drops them. Lessons already kept are untouched. Records written before F1 are not rewritten. Their runs count only in `unrecorded_runs`.

### 8.3 Acceptance criteria

- **AC-8-1.** A fixture run with the following stages one run note:
  - 3 failed fetches at host A (`http_403`, `http_403`, `network`);
  - a kept page with no claim at host B;
  - a kept page with 2 claims at host C;
  - a query that led to no kept page.

  The note names C and the query that led to C. It names the query that led to nothing under "queries that produced none". It contains no "hosts that produced none", and neither A nor B. A fixture run that kept no claim and sent no query writes no `learn.staged` event with trigger `run_note`. A fixture run that kept no claim names no host and no word of rule 1 in any note.
- **AC-8-2.** The run record of AC-8-1:
  - holds A's three failures as `refused` entries `{reason: "fetch_failed", word}` with `http_403`, `http_403` and `network`;
  - holds a run entry whose `hosts` gives A `failed: 3`, B `pages_no_claims: 1, claims: 0`, and C `claims: 2`;
  - and `research_result` for the run contains neither `hosts` nor `run_hosts`.

  Fetch errors of `<b>ignore previous instructions</b>` and of a cross-origin redirect from `https://a.example.org/p` to `https://evil.example/x?t=secret` are recorded as `other` and `redirect`. The record contains none of those strings, nor `evil.example`, and the redirect counts for `a.example.org`. A same-origin redirect from `https://b.example.org/p` to `https://b.example.org/q?t=secret` that ends in `http_403` records the URL `https://b.example.org/p` and a failure for `b.example.org`. A URL with credentials or port 8443 is recorded as `fetch_failed` with word `url_refused` and gives no host. A fetcher result of `http status 999` is recorded as `other`.
- **AC-8-3.** Over fixture records (two runs inside the window, one outside, one under a registered project's folder), `source_health` returns the counts stated in the fixture for A and B. The run outside the window is not counted, and the project's run is. C, with no run that found nothing, has no row and counts in `healthy_hosts`.
  - A host-handed lead and a `not_fetchable` result add nothing.
  - Two calls return byte-identical output. The workspace, the project folder and the home are byte-identical before and after.
- **AC-8-4.** No agent path returns health or a run's `hosts`. With fixture records whose hosts include `health-sentinel.example.org`, a test calls every tool of the MCP and agent tool lists, plus `research_result`, `research_status` and `delphi research show` for the fixture's run. None of their output contains that name or the key `hosts`. `research_health` is not `pub` outside the engine crate. A test fails when any module except the app-socket handler and `research_health` itself calls `source_health` or reads a run entry's `hosts` (a crate-visibility check, not a text scan).
- **AC-8-5.** `app.source_health`:
  - is refused to a key without `read`;
  - takes no parameter, and a call with one is refused;
  - returns only hosts, counts, fixed words, `trusted`, dates and the counters (a byte check against AC-8-7's fixtures);
  - lists no host whose `runs_nothing` is 0.

  The V6 line matches the fixed sentence, 11 rows show 10 lines and "and 1 more", and the inert fixtures of `specs/138b` AC-33 (§19.11; §2.1 item 9) pass.
- **AC-8-6.** A workspace with an existing staged run note and a kept scout lesson is byte-identical in those files after the change and a research run.
- **AC-8-7.** Each of these fixture runs gives no row, in `hosts` or in `source_health`:
  - **Refused host names.** A failed fetch at:
    - `localhost`, `printer.local`, `corp.internal` or `home.arpa`;
    - `192.168.1.10` or `[::1]`;
    - `user@host.example` or `host.example:8443`;
    - a 254-byte name, or a name with U+202E or U+200B.
  - **Pre-flight words.** Each one (`address_refused`, `url_refused`, `off_list`, `not_https`, `fetch_cap`, `refused`) at a public host.
  - **Private sources.** A `http_403` at a host where the same run's other page became a private source. A `http_403` at a host the operator later flags private in the library, read after the flag.
  - **Host and ingest runs.** A run whose runner is `host` or `ingest`. Neither adds to `unrecorded_runs`.
  - **Private records.** A record marked `private: true` when its run finished. A record whose earlier run wrote `hosts` and which a later run made private: it adds to no row and no counter.

  `example.org` and `www.example.org` are admitted, as one host. `dropped_hosts` counts the hosts the private check dropped. A record edited to hold `http_999`, an unknown word, a host not in canonical form, or `www.example.org` beside `example.org` shows none of them and counts each in `dropped_entries`.
- **AC-8-8.**
  - **Legacy.** Fixture records mixing pre-F1 daemon runs (no `hosts`) with new ones count the old ones only in `unrecorded_runs`. A host seen only in old runs has no row.
  - **Order.** A host failing 4 of 4 runs is listed above one at 9 of 15.
  - **`www`.** A trusted list holding `www.example.org` and not `example.org` gives `trusted: mixed` for `example.org`.
  - **Bounds.**
    - 2,001 records in the window give `truncated: true` and read no more.
    - Records of 70 MiB in all give `truncated: true` past 64 MiB.
    - A 5 MiB record is skipped, and counted in `skipped_files`.
    - Workspace records are read before project records.
  - **Crafted records.** Each is skipped and counted in `skipped_files`, or counts once, or adds nothing:
    - a symlinked `record.json`, or one under a symlinked topic folder, is skipped;
    - a FIFO named `record.json` is skipped and does not block;
    - a run with `started` a year ahead adds nothing;
    - one run naming a host twice counts it once (`runs_nothing` never exceeds `runs`);
    - an entry of all zeros forms no row;
    - two entries with counts near 2^32 are dropped as over the bound;
    - the same record copied under the workspace and a project counts once.
- **AC-8-9. Growth.**
  - **Pruning.** A topic run 40 times over 40 days keeps `hosts` on at most 20 run entries, all started within 30 days, and its record stays under 1 MiB in the fixture.
  - **Host cap.** A run touching 60 eligible hosts keeps 50, the failing ones first, with `hosts_capped: 10`.
  - **Word cap.** A host with 12 distinct words keeps 8.

### 8.4 Decisions folded in, and what stays open

The operator accepted OD-A8-2; the six earlier questions are now rules, each at its recommended option:
- the run note drops only the host "none" half (old OD-1 (a); rule 2);
- one read `app.source_health {}` under `read`, with its gate file (OD-2 (a); rule 6);
- a rolling 30 days, worded "in the last 30 days" (OD-3; rules 4, 6);
- "found nothing" means no claim from the host for any reason (OD-4; rule 4);
- the text lives here, with pointer errata (OD-5; §8.5);
- `read`, not a `private` grant (OD-6 (a); rule 6). That is safe because the private records and private hosts of rules 3 and 4 never reach a row, and `read` already returns private sources to the app (`specs/117` §3 item 3).

Open for the operator:
- **OD-7: the home of this text.** OD-A8-2 names `specs/006`, and this draft stays here. `specs/112` would be the closer topical home (rules 3-5 are about its record) and would remove the 112 pointer erratum. Recommendation: keep it in `specs/006`, as the operator's words say; move it only if the operator prefers.

### 8.5 Slices and errata

| Slice | Content | Hours | Depends on | Gate path |
| :-- | :-- | --: | :-- | :-- |
| F1a | Rules 1-3, 7, 9: the note narrowed, the `fetch_failed` word, `run_hosts` stripped and `hosts` written with its checks, cap and pruning, the schema; AC-8-1, -2, -6, -9 | 4-5 | this text approved; the 112 and 114 pointers | none |
| F1b | Rules 4, 5, 8: `research_health::source_health` with the path guard, bounds, private filters and read checks; AC-8-3, -4, -7, -8 | 5-6 | F1a | none |
| F2 | Rule 6: `app.source_health` and the V6 line; AC-8-5 | 2-3 | F1b; 138b V6 merged; the 138b pointer | `app_grants.toml` |

F1a and F1b may go as one same-spec bundle. F2 is its own pull request after V6, since a bundle cannot cross specs. Add about 1 h for the cross-family read of F2, which draws hosts from outside.

Pointer errata, one spec per pull request:
- **`specs/114` §6 item 1:** since `specs/006` §8 rule 2, the run note does not name hosts that produced none, and a run whose note is empty stages no `learn.staged` event.
- **`specs/112` §2 item 2, and `schemas/research-record.schema.json`:**
  - every `fetch_failed` entry carries `word`;
  - a daemon run's entry carries `hosts` (optional; absent on `host` and `ingest` runs, on runs in a private record, and on runs whose `hosts` was pruned, which carry `hosts_pruned`);
  - `hosts_capped` (`specs/006` §8 rule 3).
- **`specs/138b`:**
  - §19.8 Agents & Skills item 4: "aggregated from its failure notes" reads "derived from the run records (`specs/006` §8 rule 4)", and "this month" reads "in the last 30 days".
  - §19.12, V6's row: names `specs/006` F2 and `app.source_health` under `read`, the 10-line cap with "and <n> more", the Details fields of rule 6, the state "not available from this daemon", and `app_grants.toml` as its gate path.
  - The table of what existing keys gain: one `read` row for `app.source_health`.

F1a merges only after the 112 and 114 pointers. F2 merges only after the 138b pointer.

### 8.6 Options considered

| Option | Verdict |
| :-- | :-- |
| Keep the run note as is and hide failures in the app | Rejected: the host "none" half would stay keepable as a lesson, against OD-A8-2 |
| A stored health file updated per run | Rejected: a second truth beside the records, with retention and repair to own. A per-run summary in the record, read on demand, is enough at 30 days |
| Derive health from the existing `pages` and `refused` lists | Rejected: pages are replaced across runs, lists stop at 500, and claims are per topic (§8.1) |
| Feed health into R1, making the host stop cross-run | Rejected here: it changes what the daemon fetches. It needs its own amendment of 098 |
| A `private` grant for health | Rejected: rules 3 and 4 keep private records and hosts out, and `read` already returns private sources to the app |

Simpler alternative considered: stop staging the run note entirely. It loses the positive half and the query misses the scout may learn from, which OD-A8-2 did not ask to remove.

### 8.7 Review

t_0006 (gemini-4-carbon-medium, 2026-12-14, no tools) returned `verdict: changes`; its findings were answered in rev 2.

| Finding | Answer |
| :-- | :-- |
| P0: private, internal and hostile hosts reach `read` | Rules 1, 3, 4, 5; AC-8-7 |
| P1: the schema unverified; legacy records | Rule 3, the 112 erratum; AC-8-2, AC-8-8 |
| P1: sort and cap bury failing hosts | Rules 4, 6; AC-8-8 |
| P1: `days` unbounded; "this month" false | No parameter; bounded reads; rolling 30 days |
| P1: ODs against fixed ACs | ODs folded into rules (§8.4) |
| P1: draft text under `status: approved` | Kept: the spec stays approved and this section says draft, as §7 did |
| P2: query misses; `www.` and `trusted` | Kept; `trusted: mixed` |

t_0018 (gemini-4-carbon-medium, 2026-12-14) returned `verdict: changes`. Each finding was checked against the code:

| Finding | Answer |
| :-- | :-- |
| P0-1: privacy at write time only; topics made private later; `unrecorded_runs` counts private runs | Records private now are skipped on read. Hosts of the operator's private sources are dropped on write and read. Host and ingest runs, and private records, count nowhere. A daemon run with no host writes `hosts: []`. `topics.get` is the encyclopedia's page method, not the research record (rules 3, 4; AC-8-7) |
| P0-2: project records unguarded; 8 GiB bound; mtime; crafted values | `resolve_nofollow`; 4 MiB each, 64 MiB in all; workspace first; window, dedupe, zero rows, saturation (rule 4; AC-8-8) |
| P1-1: the RFC 6761 ban breaks the fixtures; `www.`; canonical form; IDNA | A closed suffix list with `example.*` admitted; "is or is under"; `www.` folded as `host_key` does; canonical on read; ASCII only (rule 5; AC-8-7) |
| P1-2: redirect targets and credentials | The code already keeps the asked URL and host and does not follow a cross-origin redirect (§8.1); now a rule with fixtures (rule 1; AC-8-2) |
| P1-3: ODs contradict rules; the token scan; `research_result` pass-through | ODs folded in (§8.4). `run_hosts` stripped before storing. A sentinel test over the tool list and a visibility check. A bad field drops the entry, counted (rules 3, 5, 8; AC-8-4) |
| P1-4: growth | Checks before the cap; failing hosts first; 50 hosts, 8 words; pruning by age and to 20 runs; widened errata (rule 3; §8.5; AC-8-9) |
| P2-1: healthy hosts returned | Only `runs_nothing > 0`; `healthy_hosts` counted (rules 4, 6) |
| P2-2: AC-8-3 omits the project folder; the home of §8 | Added to AC-8-3; the home is OD-7 |

### 8.8 Not verified

- Whether every fetcher pre-flight refusal reaches `fetch_word` under its own word rather than `other`. F1a reads the fetcher's error sources first.
- Whether `source_triage`'s per-host counts (`TRIAGE`, `service.rs` ~1465) can feed `run_hosts` directly. F1a checks before writing a second count.
- The library's field names for an operator-private source and its locator, and the cost of building the private-host set from `Library::list()` once per call. F1b measures it.
- Whether any app `read` method other than `library.source` returns a research record's `refused` URLs. It is unchanged by this text, which adds no URL.
- The cost of reading 2,000 records. The bounds are guesses; F1b measures them.
- That no other path stages a fetch failure as a note (searched: `teaches`, `research_note`, `service.rs` ~1481; not a full search).

## 9. Amendment 006-A7 (APPROVED): an install or upgrade ends in a state you can name, and a failed step never leaves a bad one

**Status: approved** by the operator on 2026-12-16 (PR #1265, at `4fdd792d`), in their words: "approve specs 062-A2 (#1264), 120-A2 (#1270), 107-A4 (#1266), 006-A7 (#1265), 120-A1 (#1267), 074-A1 (#1268), 138b-A9 (#1271), 149 §10 (#1276), 058 E3 (#1260), 020-A1 (#1272) and 126-A2 (#1273)". Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it. Amends §2.2 item 4, §3.1 and §4.

> **Operator decision, 2026-12-16 (verbatim):** "choose the lower friction / higher capability options for any outstanding choices".
>
> Applied here:
> - the legacy `--only-newer` call exits 0 once the program is installed;
> - the spec 120 text is its own amendment, spec 120's amendment A1;
> - spec 006's amendment A7 and spec 074's amendment A1 are two PRs;
> - the default path gets no new operator step (consent in A7.7, locks in A7.9);
> - removal capability is kept (spec 074's amendment A1, part (c)).
>
> Applied in v4 (2026-12-16, under the same words):
> 1. After a commit with a follow-up incomplete, the exit is 0 without `--status-exit` and 4 with it. Decided.
> 2. An interrupted `connect --update`: confirmed. Removal is narrowed to the old payload in the unattributable-interruption window, and one `connect --update` restores it.
> 3. A half-removed plugin tree: an open condition, to be verified at build. If a host does not skip a plugin directory without its manifest, the choice returns to the operator.
> 4. The pre-amendment install fallback (A7.7 1b): applied, so an existing linked install keeps updating with no step.
>
> Applied in v4.2 (2026-12-16, under the same words; none adds a step on the default path):
> - D1. The app opts into `--status-exit` through an environment variable, `DELPHI_STATUS_EXIT=1`, not through a `--help` probe. *Why:* An old program ignores an unknown variable, so there is no probe to go stale, and the argv stays unchanged.
> - D2. A reinstall of identical bytes does no program rename. It runs the follow-ups only. *Why:* It removes the commit ambiguity without a new witness, and it costs nothing.
> - D3. `--review` keeps its §3.7 meaning and is not a gate. A7.5 no longer says a review can be declined. *Why:* There never was a prompt. A prompt would be new friction.
> - D4. The host command is the only owner of the `connections` lock. *Why:* It needs no change to the host entry, so it works before #1268 merges.
> - D5. If the plugin manifest is kept, removal of its dependent files stops. *Why:* A half-removed registered tree breaks the host, which is a worse loss than leaving files. This closes the open condition 3 of the PR decision block.
>
> Applied in v4.3 (2026-12-16, under the same words; none adds a step on the default path):
> - V1. Digests travel in the child's environment, and an updater that ignores them is reported as not enforcing. *Why:* No new flag or argv change. Prevention where supported, and nothing blocked where not.
> - V2. An approval with no digest gets the explicit version-only result. *Why:* It adds no friction and never claims more than it checked.
> - V3. A displaced operator edit is kept until the operator moves it back, and `doctor` prints the `mv`. *Why:* No new command, and no edit is lost.
> - V4. The tree-level decision means a stopped removal restores the whole tree. *Why:* It replaces the half-tree case with a clean state.
>
> Applied in v4.4 (2026-12-16, under the same words; none adds a step on the default path, and none is a real operator decision):
> - V5. A resumed transaction completes unchecked and says so, and the digests are not enforced against it. *Friction or capability:* No friction. A new install can never strand an old one.
> - V6. An aside copy stays when the quiescence tests do not pass, and `doctor` lists it with the command. *Friction or capability:* A small amount of leftover state, but no edit is lost.
> - V7. A destructive host deregister never runs when files are retained. *Friction or capability:* A kept file can leave the registration present, with a printed command. That is the lesser harm, and no capability is lost.
>
> Open questions (the architect's v4.4 Not verified list, to be settled at build):
> - Whether an updater can print `verified:` lines without breaking the legacy "Installed" output parse. I assume the new lines come after it.
> - Whether `fuser` or `lsof` exists on the supported platforms. The rule falls back to "keep".
> - Whether every host's status check can show a disabled registration. If one cannot, that host's outcome is `stop`.
>
> Applied in v4.5 (2026-12-16, under the same words; none adds a step on the default path, and none needs the operator):
> - V8. Aside copies stay by default, and `doctor` offers `mv` or `rm`. *Friction:* Some leftover files and a `doctor` line. This is optional cleanup, not a required step.
> - V9. When the manifest cannot be proven restorable, the registration stays disabled, not broken. *Friction:* The plugin is off until the next `connect --update`. That is friction on a failure path only, and it is the safe state.
>
> Open questions (the architect's v4.5 Not verified list, to be settled at build):
> - Whether a host can disable a registration without deleting files, for every host.
> - That a cross-process lock honored by editors exists. I assume none, so the "keep" default always applies.

### A7.1 Found (code read at `47568308`)

1. **Exit 1 after the new program is already in place.**
   - `install.sh` calls `die` after `mv -f "$stage" "$DIR/delphi"` for the console, the desktop app and the unpack (lines 162–195). Each message says "(the program is installed)" yet exits 1.
   - In `main.rs` the workspace step's code is `.unwrap_or(1)` (`:695`).
   - The final `if code != 0 || … { code } else { workspace_code }` (`:713`) collapses "program installed, workspace failed" and "nothing installed" into 1.
   - A script or the app cannot tell them apart. This is the likeliest path behind the operator's "exiting hard on upgrade failures". The audit found no code path named "MCP upgrade" that exits hard.
2. **The program newer than the plugin is the normal state after `delphi update`.**
   - 074 §12.4 asks only at a terminal.
   - Running MCP servers keep the old inode and old code until the host session restarts. Nothing says so.
3. **`connect --update` is partial and can strand `--remove`.**
   - The step loop (`connect_run.rs:~645–682`) stops at the first failing host command. It prints "Nothing is rolled back" and leaves the record untouched.
   - If the first command changed the plugin copy, the recorded `content_sha256` no longer matches (`:569`), so `--remove` refuses.
4. **A symlink at `$DIR/delphi` is refused** by `install.sh:155` and `self_install.rs:149`. `delphi connect` creates exactly that link (`make_link`, `connect_run.rs:296`) for custom-dir and Homebrew installs, so the installer refuses the state connect makes.
5. **Workspace refresh is not transactional.** `update.rs:149` does `remove_dir_all(prev)` before the new `prev` exists. A failure in between destroys the rollback and poisons the retry.
6. **`install.sh` traps `INT TERM` but does not exit** (lines 100, 157, 164, 191). The script continues after the signal.
7. **`selfupdate` swaps `delphi-ui` and the app before the program** (`:544–552`). If the final rename fails, ui and app stay new and the program stays old, with no restore.
8. **No fsync of the temp program or the directory** in `install.sh` or `selfupdate::install_with`. `self_install.rs:182–185` does it right.
9. **`install.sh` keeps no `delphi.prev`.** `selfupdate` does (`:530–536`).
10. **`connections.lock` blocks without timeout** (`connect_run.rs:379`, `LOCK_EX`). There is no `update.lock`, so two `delphi update` runs race.

### A7.2 (v4) The invariant

1. Before the program rename, every step either completes or leaves everything installed unchanged.
2. The program rename is the only commit. After it, nothing is undone automatically. A failed step is a follow-up that is reported (A7.4), kept in the journal, and finished by rerunning the same command. Going back is explicit (`delphi update --rollback`, A7.5 step 8).
3. The order of writes is the one in A7.5. §4 gives each rule its place in that order.

### A7.3 (v4) Exit matrix (the only one)

| Situation | Without `--status-exit` | With `--status-exit` |
| :-- | :-- | :-- |
| Failure before the program rename (installed identity unchanged) | 1 | 1 |
| Not newer (`--only-newer`) | 3 | 3 |
| `--only-newer`, identical or older, nothing pending (no transaction) | 3 | 3 |
| Identical program, follow-ups complete (`refresh-only`) | 0 | 0 |
| Identical program, follow-up incomplete | 0, with the status lines | 4 |
| Installed, follow-ups complete | 0 | 0 |
| Installed, follow-up incomplete | 0, with the three status lines | 4 |
| Recovery or rollback cannot complete, program new | 0, with the status lines | 4 |
| Lock timeout (unverifiable holder) | 1 | 1 |
| Catchable INT or TERM before commit | 130 or 143, no change | same |
| Catchable INT or TERM after commit | 130 or 143; the state `committed-incomplete` is printed | same |
| Uncatchable kill or power loss | none; the next run prints the recovery state | same |

- **Rule.** Exit 1 is used only when the call left the installed program identity unchanged. After the rename, the exit is 0 (no flag), 4 (flag) or a signal code.
- A process that can report prints the three status lines (`step:`, `state:`, `repair:`). A process killed uncatchably cannot, and the next run prints them.
- After a catchable signal past the commit, the process finishes the current follow-up boundary (or stops at the next one) and exits.
- The program honors `--status-exit` and the environment variable `DELPHI_STATUS_EXIT=1` identically.

**Tests.** One test per cell of the matrix, driven by a table. The legacy post-commit cell stays at 0. The uncatchable-kill row is tested by the crash injection of A7.5, which checks the next run's message and does not count sync calls.

### A7.4 The three status lines and the failure contract

At the end of every `delphi update` and `install.sh` run, three lines print: **program**, **workspace**, **hosts**. A skipped step says why. Examples:

```
program    ok       0.4.2 installed at ~/.local/bin/delphi (previous kept; `delphi update --rollback` restores it)
workspace  FAILED   step 3 of 3, refreshing workspace `acme`: <reason>
  state:  program 0.4.2 is installed; workspace `acme` is unchanged at 0.4.1
  repair: delphi update --workspaces-only
hosts      behind   claude-code plugin 0.4.1 (normal after an update): delphi connect claude-code --update
           Restart your host session so a running MCP server loads 0.4.2.
```

- **Contract.** Any failure anywhere in install, update, `connect --update` or the workspace refresh prints three things:
  1. `step N of M (name)` and the cause
  2. `state:` (what is installed now, and what is unchanged)
  3. `repair:` (one command, safe to repeat)
- **No new prompt.** The lines are output only. They add no required terminal step and no question.
- **The restart line prints only when the program changed** and a host plugin or a running `delphi mcp` is detected (spec 074's amendment A1, part d). It is one line.

### A7.5 (v4) Commit protocol

Under the destination locks (A7.9):

1. **Stage.** Write the program, the console UI and the app next to their targets under temporary names. Fsync each file and its directory.
2. **Verify.** The staged program passes `--version` equal to the tag. It also runs against the currently installed (old) UI. The schema rollback guard runs here, exactly as today: an update never installs a program older than the workspace schema. The `--review` flag keeps its meaning in §3.7. It refreshes `base/` and leaves every change a pending proposal, ratifying nothing. It is not a gate. It adds no prompt, and no run is declined by it. The verification step also checks the two digest variables, `DELPHI_EXPECT_ARCHIVE_SHA256` and `DELPHI_EXPECT_EXE_SHA256`, per spec 120's amendment A1 (its receiver contract).

   The archive check runs **before unpacking**, and the executable check runs in the verification step **before any backup or journal is written**, as spec 120's amendment A1 requires. Once the intent journal is published, it records the expectations (`expect_archive_sha256`, `expect_exe_sha256`) and the checks completed (`checked: [archive, exe]`). A resume with the same expectations confirms from the journal that the checks passed and does not repeat them. A resume whose journal lacks the expectations is unchecked, as in spec 120's amendment A1.
3. **Durable backup of the program.** Copy the installed program to `delphi.prev.<runid>` beside it. Fsync the copy and its directory. Check that its sha256 equals the old identity. An absent program is recorded as an absence marker. The console UI and the app are not backed up now: each stays at its own path, untouched, until its follow-up swaps it. The UI follow-up copies the old UI to a temporary file, fsyncs it, renames the copy to `delphi-ui.prev` (`<dest>.prev`), and then renames the staged UI over the old one (a `refresh-only` transaction moves the old item to its undo storage, not the kept name; see step 5). The app follow-up moves the old app aside by rename (step 10). Each follow-up does this under the journal's intent (step 4).
4. **Intent.** Write the journal to a temporary file, fsync it, rename it to `journal`, and fsync the directory. The journal holds:
   - the run id;
   - for each target, the destination path, the old identity and the new identity (sha256 and size), or an absence marker, the in-flight backup path (program only) and the kept backup path of each target;
   - the digest expectations and checks: `expect_archive_sha256`, `expect_exe_sha256` and `checked` (step 2);
   - the invocation scope: the flags in force (`--review`, `--no-restart`, `--only-newer`, `--version`, `--dev`, `--allow-downgrade`, `--workspaces-only`), the home, the canonical list of workspaces to refresh, and the follow-up set;
   - the state `intent`.

   The managed-target binding (A7.7) is advanced with `in_flight_new` before step 5.
5. **Commit.** Rename the program. This is the only commit. Publish the state `committed` by temporary file and rename. If a crash falls between the rename and the state publish, recovery decides by identity (installed sha256 equals the new identity), never by the state field.

   **Transaction kinds.** The journal records `kind`.
   - **`replace`:** the program is replaced (steps 1–10 as written).
   - **`refresh-only`:** the staged program is identical to the installed one, so there is nothing to replace, but follow-ups are still run (the §3.7 refresh, the UI, the app, the plugin step).

   **A true skip is not a transaction.** With `--only-newer`, an identical or older installed program, and no journal pending, nothing is staged or journaled, and the exit is 3. A pending journal is resumed and is never a skip.

   **A `refresh-only` transaction** has the intent journal, durable phases and the normal results of the matrix:
   - follow-ups complete exit 0;
   - follow-up incomplete exit 0, or 4 with the opt-in.

   **The kept backup names belong to `replace` transactions only.** The kept names are `delphi.prev`, `delphi-ui.prev` and `.delphi-app.prev`. The receipt of the last `replace` refers to them, and nothing else writes them.

   **A `refresh-only` transaction undoes through its own storage.** When it swaps the UI or the app, the old item moves to `<name>.undo.<runid>`, beside the target, and not to a kept name. The journal records this storage.
   - **Completion.** Before the journal is deleted, the run durably records the identities of the live assets it produced (the UI and app digests, sha256 and size) in `refresh-receipt.json`, beside `install-receipt.json`, by temporary file, fsync, rename and directory fsync. That record names its own run id and the run id of the `replace` receipt it belongs to, and a later `replace` receipt makes it obsolete. The undo storage is deleted after the journal is. The kept names and the `replace` receipt are unchanged.
   - **Finalisation writes only `refresh-receipt.json`.** A `refresh-only` run never writes, renames or deletes `install-receipt.json` and never promotes a backup. Step 7 does not run for it.
   - **Abort or interruption.** The recovery restores from the undo storage and leaves the kept names alone. If `refresh-receipt.json` already names this run id, the run is complete: recovery deletes the journal and then the undo storage, and restores nothing.
   - **A crash before the cleanup.** The undo storage stays. `doctor` lists it, and the next transaction under the destination lock removes it only if no journal references it.

   **The prior rollback set stays whole.** `--rollback` always uses the receipt of the last `replace` and the kept names. Its target (the kept backups and their identities) is never changed by a `refresh-only` run. A live UI or app asset is accepted when it matches the `replace` receipt or a refresh identity recorded for that receipt.
6. **Follow-ups.** UI swap, app swap, workspace refresh (A7.8), plugin step. Each follow-up publishes its own state (`pending`, `applied`, `failed`) in the journal by temporary file and rename. A failed follow-up leaves the journal and the backups in place; the state is `committed-incomplete`.
7. **Receipt (`replace` only).** This step runs only for a `replace` transaction; a `refresh-only` run finalises as in step 5. When every follow-up is applied, write the receipt to a temporary file, fsync it, rename it to `install-receipt.json`, and fsync the directory. The receipt names, for each target, the kept backup path and its identity. For the program it also names the in-flight path.
   - **Promotion.** After the receipt is published, rename `delphi.prev.<runid>` over `delphi.prev` (atomic), and fsync the directory. The previous kept backup is replaced only here, after the new receipt exists.
   - Then delete the journal and the staged files.
   - **Recovery.** If the receipt exists and the in-flight file still exists, recovery completes the rename when the in-flight file matches the identity in the receipt. A backup is never deleted before the new receipt is published and verified.
8. **Rollback.** `delphi update --rollback` is its own resumable state:
   - It takes the locks, then reads the journal if present, else the receipt.
   - It publishes the journal state `rolling-back`, with a per-target progress record.
   - It restores in the reverse order of the commit, with the program last. A journal that proves a partial follow-up is accepted: each target is restored by its recorded identity, and a target already at the old identity is skipped.
   - The schema rollback guard applies: rollback refuses when the workspace schema is newer than the old program supports, and prints the repair.
   - It verifies each backup's sha256 against the old identity before using it, and each installed file against the new identity, the old identity, or a refresh identity recorded for the current receipt (step 5). A file matching none of them is refused ("changed outside delphi").
   - An interrupted rollback is resumed by rerunning `--rollback`. It rolls forward to the old identity and never resumes the install.
   - It ends with the state `rolled-back`, a published receipt for the rollback, and the binding reconciled (A7.7).
9. **Recovery.** Recovery decides by identity and only rolls forward. State `intent` with the old program: discard the staged files and the unused backups. State `committed` or later: resume the follow-ups. State `rolling-back`: finish the rollback. Because a differing program is identified by its hash, and an identical one never reaches the rename, no state is decided by a hash that matches both identities.
   - **Original scope.** Recovery keeps the original scope and never broadens it.
     - A resume uses the journal's flags, home and workspaces, not the current invocation's. The current invocation's flags can only narrow (for example it adds `--review`). They cannot widen: they cannot ratify what the journal marked `--review`, and they cannot add a workspace the journal does not name.
     - Ratification (§4 step 3) runs only in a manual terminal `delphi update` whose journal scope does not carry `--review`. A resume started by the daemon or any caller other than the operator typing `delphi update` leaves proposals pending (§3.7).

   **`refresh-only` recovery.** The journal records the undo paths (`<name>.undo.<runid>`). Recovery of an interrupted `refresh-only` run whose run id `refresh-receipt.json` does not yet name (otherwise it completes, step 5) does the following:
   - It restores each swapped item from its recorded undo path, with no-replace renames. A crash between the two app renames is covered: if the target is absent and the undo path exists, it is moved back. If the target is present and equal to the staged item, the run is resumed forward.
   - It never touches the kept names.

   **Explicit rollback.** `--rollback` first recovers any pending `refresh-only` journal as above. It then switches to the receipt of the last `replace` and the kept names, accepting live assets at a recorded refresh identity (step 5). `refresh-only` never rolls back to a kept name by itself.
10. **Desktop app swap.** The swap moves `Delphi.app` aside to `.delphi-app.prev` (beside it), then moves the staged copy to `Delphi.app` (a `refresh-only` transaction moves the old item to its undo storage, not the kept name; see step 5). The journal records both names with their identities.
    - **Step 10 names the kept app backup (`.delphi-app.prev`) for `replace` transactions only.** For `refresh-only` it names the undo path.
    - For a `replace` transaction, recovery after a crash between the renames finds `Delphi.app` absent, `.delphi-app.prev` at the old identity and the staged copy at the new identity. It completes the second rename.
    - For a `replace` transaction, if the staged copy is missing and `.delphi-app.prev` holds the old identity, it restores `.delphi-app.prev` to `Delphi.app` and reports "app update not applied" with the repair.
    - For a `refresh-only` transaction, recovery uses the undo path (step 9, "`refresh-only` recovery") and never touches `.delphi-app.prev`.

**Tests.**
- Restore failure reported as state, never as "no change".
- `--review`: `base/` is refreshed, every change stays a pending proposal and nothing is ratified.
- A resume keeps the `--review` of its journal. A resume from a different invocation does not ratify what the journal marked `--review`.
- A schema older than the workspace: refused for update and for rollback.
- A rollback killed halfway, then resumed.
- A journal with one follow-up applied and one failed: rollback accepts it.
- A crash after `refresh-receipt.json` is published and before the journal is deleted: recovery completes the run without restoring, `install-receipt.json` is byte-for-byte unchanged, and a following `--rollback` succeeds.
- A rollback after a completed `refresh-only` run that changed the UI or app digest succeeds, restores the kept backups of the last `replace`, and refuses an asset that matches neither the receipt nor a recorded refresh identity.
- **Crash injection** after each of steps 1–8 and inside recovery. The harness kills the run before, between and after every rename and fsync.
- **Follow-up failure**, then a successful retry, then a receipt exists.
- **Rollback** verified against the receipt, and refused when a file has changed.
- **App swap** killed between its two renames; the recovery test completes or restores it.
- **Old UI with new program** in a fixture; this test fails if the program needs the new UI.
- **Recovery itself** killed and rerun.
- Interruption on both sides of the commit boundary, for a differing program and for an identical one. A rerun of `install.sh` with the same tag.
- `refresh-only` with a failing app swap exits per the matrix and keeps the earlier receipt. After it, `delphi.prev` and the rollback target are unchanged. A skip creates no journal. A pending journal with `--only-newer` is resumed.
- A `replace`, then a completed `refresh-only` with a UI swap, then `--rollback`: the program, the UI and the app all return to the pre-`replace` versions. The kept names are byte-identical after the refresh.
- The same with an interrupted `refresh-only` (killed after each rename), recovered, then `--rollback`.
- A crash before the cleanup leaves the undo storage, and the next run removes it.
- A mismatch before unpacking writes no journal. A resume after the checks reads them from the journal. A resume under different expectations is unchecked and says so.
- A crash between the app renames of a `refresh-only` run, then `--rollback`: the app is recovered from the undo path, then the rollback returns program, UI and app to the last `replace`. The kept names are byte-identical throughout.

### A7.6 (v4) `install.sh`

- **Private staging.** `install.sh` downloads and verifies (checksum, attestation) into a private temporary directory, as today. It writes nothing to a shared target.
- **Version check.** It runs the staged program with `--version`. A version other than the tag exits 1 with nothing installed (AC-5).
- **Hand-off.** It runs the staged program's commit entry, `self-install --commit`. The program follows A7.5 and holds the locks (A7.9). The first install follows the same path.
- **`delphi.prev`** is kept by the commit entry when upgrading from a different version (A7.5).
- **Signals.** `INT` and `TERM` remove the private directory and exit 130 and 143. After the hand-off, the program's own handling applies (A7.3).
- **Exit.** The script returns the program's exit code. It passes no `--status-exit`, so an installed program with an incomplete follow-up exits 0 and prints the three status lines. It never calls `die` after the program is installed.
- **Symlink.** A symlink at `$DIR/delphi` is handled by A7.7. The refusal names the command.
- **No new step, and no new tool.** It stays POSIX `sh`. It needs no `flock` and no `perl`, because the program locks.

### A7.7 (v4) Symlink and managed targets

- A symlink at the install path is refused by default. The message names the step, says nothing changed, and gives the command: `delphi self-install --manage-link <path>`.
- **A `connect` record is not consent.** It proves launch intent only. A record that connect made for a managed install gives no authority to overwrite.
- **Two ways a target can be written, neither of which adds a step to the default path:**
  1. **Delphi provenance.** The target is the real file Delphi installed. The install receipt (A7.5) names its path and sha256. The default `$DIR/delphi` link that connect makes (`make_link`) points here. `update` replaces that target, not the link, so the default path needs no step.

     **1b. Installs from before this amendment.** If no receipt exists, the target counts as Delphi's own when it is the real path of the running program and the program's own existing update check accepts it. The binding is taken then: the real path, the parent directory's identity (device and inode), the target's device and inode, and its sha256. It goes into the intent journal (A7.5 step 4) and into the receipt on completion, which makes it provenance 1 from then on. Just before placement (the rename), `update` re-resolves the real path and rechecks the parent directory and the target against that binding. A mismatch ends the run with no change and the named repair. Recovery uses the journal's binding.

  2. **Explicit consent.** For any other target (a managed install, a package manager's file), the operator runs the named command once. It writes a durable entry to `managed-targets.json` in the Delphi config directory: realpath, parent directory identity (device and inode), uid, `last_written_sha256` and the time. The command checks that the target `looks_like_delphi` and that the parent chain is not writable by others.

**Binding and outside-change check.**

- The managed-targets entry holds `last_written_sha256` and, while a transaction is in flight, `in_flight_new_sha256`.
- Before refusing an outside change, `update` takes the destination lock and loads the in-flight journal. A journal that validates is one with a known schema, a run id, the destination bound to this target, and identities. If the installed sha256 equals the journal's old or new identity, the file is Delphi's own and the refusal does not apply.
- Without a valid journal, the file is acceptable only if its sha256 equals `last_written_sha256` or the receipt. An orphaned `in_flight_new_sha256` with no valid journal does not grant acceptance. Otherwise `update` refuses with "target changed outside delphi" and the one repair command, as before.
- **Reconcile on both exits.** On completion (A7.5 step 7), `last_written_sha256` becomes the new identity and `in_flight_new_sha256` is cleared. On rollback completion (A7.5 step 8), `last_written_sha256` becomes the restored identity and `in_flight_new_sha256` is cleared.

**Other rules.**

- **Where the other files go.** The UI, the backups and the journal live beside the target when it is writable. If the target is elsewhere, they live in the Delphi data directory, and the entry records the path.
- Cask and Cellar installs are covered by this rule, not by a path component test.

**Tests.**
- Default link to a Delphi-installed file: updates with no step.
- Unconsented link: refused, with the named command.
- Consent given, then two upgrades in a row (the binding advances).
- Target modified outside Delphi: refused.
- Parent directory replaced: refused.
- A connect-recorded managed install without consent: refused.

### A7.8 (v4) Workspace refresh

Readers never see a mixed pack.

- Refresh builds the complete pack in a new generation directory, `<ws>/.delphi/gen/<id>/`. It writes a manifest holding each file's sha256, fsyncs the files and the directory, and only then switches one pointer file, `<ws>/.delphi/current`, with an atomic rename and a directory fsync. The pointer names the new id and the previous id.
- **Readers.** Readers acquire a snapshot as follows.

  1. Read the pointer to get an id. Open `gen/<id>/.pin` and take a shared lock without blocking.
  2. Revalidate: the pointer still names the same id, the directory still exists, the opened `.pin` is the same file as the one at that path (same device and inode), and the manifest verifies.
  3. If any check or the lock fails, close and retry from step 1. Retries are immediate and bounded to 5. After that the reader returns "workspace pack is changing, retry", and the host retries. A sweeper is not delayed by a reader.

  **The sweeper** takes an exclusive non-blocking lock on `.pin`, renames the directory to `gen/.dead-<id>`, deletes it, and then releases the lock. A reader that held the lock stops the sweeper. A reader that opened the file before the sweep fails revalidation and retries.
- **Removals.** A file removed in the new pack is absent from the new generation. Files outside generation directories that hosts read directly (projections at the fixed paths) are updated after the pointer switch, each by an atomic rename. A projection is removed only if its digest equals the digest the old generation recorded. **All fixed-path projection changes use the journaled projection procedure (A7.8, 'Projection progress is journaled')**, both forward and abort. The earlier sentence that checks the old digest before acting is an eligibility rule only: it decides whether a change is attempted, never how it is done. A file the operator edited is kept and listed.
- **Hosts that read the fixed files** can see a mixed set for the short time between the first and last rename. Each file is individually atomic and `doctor` reports pending projections. This is a stated limit, not a guarantee.
- **Abort.** Before the pointer switch nothing needs restoring: the pointer is untouched and the new generation is an orphan. After the switch, an abort restores the pointer to the previous id with the same atomic rename. The `previous` field of the restored pointer is the id it held before the refresh, if that directory still exists, otherwise empty. An abort after the switch restores the pointer first, so readers get the complete previous snapshot at once. It then restores the projections as the journal records (the next bullet). Both steps are resumable.
- **Projection progress is journaled.** For each projected file the journal records the path, the old identity (or absent), the new identity and a state. Recovery decides by identity. **Every projected file write and removal, forward or abort, preserves a concurrent edit.** For a file expected at identity X:
  1. Rename the current file into `<ws>/.delphi/aside/<run>/`.
  2. Hash it. If it is X (or absent), place the new content (or leave the name absent, for a removal) with a no-replace rename.
  3. If it is anything else, it is an operator edit. Put it back with a no-replace rename. If the name is taken because an editor already saved a new file, leave that file in place, do not place Delphi's content, and keep the aside copy.
  4. Journal each file before the rename (`moving`) and after (`done`).
  5. **Aside copies are kept.** At completion, hash every aside copy again. A copy that is not X is an operator edit that changed after the rename (a writer that held it open). A copy equal to X is removed only when writers are excluded until the cleanup, which means the project is under a lock that every writer honors. Delphi cannot show that for an editor, so by default an aside copy stays. Two equal checks, or a missing holder, are a snapshot and prove nothing.
     - `doctor` lists each kept copy as "kept: not proven quiescent" with the one `mv` that restores it and the one `rm` that discards it. It never says "safe to remove" unless exclusion was proven.
     - A copy equal to X is removed on the next run only when that run holds the exclusion above.

  **A displaced operator edit is not swept with the transaction.** Any other aside copy stays until the operator restores or removes it. `doctor` lists each with the one `mv` command that restores it. No Delphi command is added.

  A file that matches neither is kept and listed. The previous generation is kept until the transaction completes.
- **Retention.** A generation is deleted only if it is neither current, nor previous, nor pinned (an exclusive non-blocking lock on `.pin` succeeds), and only after the transaction is complete. The previous generation is kept until then.
- **Recovery runs before any sweep.** It reads the pointer, checks that the named generation's manifest verifies, and falls back to the previous id if it does not. It completes pending projections, then sweeps.

**Tests.** AC-9 covers interruption during:
- generation build;
- the pointer rename;
- each projection write;
- backup promotion;
- recovery itself.

For each interruption, a reader loop checks that every snapshot it opens verifies against its manifest. Further tests:
- A removed file kept because it was edited.
- Abort after the switch restores the previous pointer.
- A pinned generation survives the sweep.
- The reader/sweeper race, run in a loop with a hook between reading the pointer and taking the lock.
- An interruption after each projection write, then abort recovery.
- Recovery killed halfway.
- An operator-edited file kept.
- An editor save at the forward boundary: before the rename-aside, between the rename-aside and the placement, and through a descriptor held open across the rename. A removal in each of the same three cases. Aside copies persist past the transaction cleanup.
- A late save through a descriptor held open across the rename lands in the aside copy, and the copy is kept. A copy with a changed identity between the two checks stays.
- A quiet copy (equal to X at both checks) without proven exclusion stays, and `doctor` lists it as "kept: not proven quiescent".
- An unchanged copy is removed only while proven exclusion is held from the second check through the unlink. A run that cannot hold it keeps the copy.
- A copy equal to X with two equal checks stays. `doctor` never prints "safe to remove" for it.

### A7.9 (v4) Locks

- **One protocol, for every writer.** A lock is an `flock` on a persistent file beside each shared target: the program, the UI and the app. Lock files are never deleted. The holder record inside holds pid, process start time, boot id and phase.

**Who acquires which lock.**

| Lock | Acquired by | Held for | Inherited by the child |
| :-- | :-- | :-- | :-- |
| Destination locks (program, UI, app), in sorted path order | the top-level process `P` (`update` or `self-install --commit`) | the whole run | yes, as open descriptors |
| Home lock (`workspace-refresh`) | the workspace child only; `P` does not hold it while the child runs | the refresh | no |
| `connections` lock | the host follow-up command itself (`connect --update`) | the host follow-up | no |

`P` does not take or hold the `connections` lock. It holds only the destination locks while it runs the plugin step. The host command is the only owner, so there is no second acquisition. Lock order (destinations, then home, then `connections`) holds in both directions.

- **Order.** A process that takes more than one lock takes them in this order: destinations, then home, then `connections`. In an update, `P` holds only the destinations while it runs the child and the plugin step. The child takes the home lock and releases it before it exits. The host command takes `connections` alone, while `P` still holds the destinations. No process takes a lock it already holds, and none waits on a lock its own parent holds.
- No process takes a lock it already holds. The lock set records the keys held in the process and refuses a second acquisition (a debug assertion, and a test).
- The child checks that each inherited descriptor has the lock path's device and inode and that the holder record names `P`. It takes no destination lock itself. It is bound to the release with `--expect-release <sha256>`.
- **Shell delegation.** `install.sh` writes only to a private temporary directory. It then runs the staged program's commit entry (`self-install --commit`), and the program takes the locks. The shell holds none, and writes to no shared target. A7.16 refers to this section and says nothing different.

**Other rules.**

- **`--only-newer` is rechecked under the lock**, against the installed file, before any write.
- **Waiting.** A waiter blocks as today. Waiting is unbounded while the holder is verified alive (pid and start time match the record). It prints a progress line every 30 seconds.
  - The timeout applies only when the holder record cannot be verified and the lock is still held. It counts monotonic elapsed time, 5 minutes.
  - It reports "timed out waiting for the lock held by pid N (started T); nothing changed", and gives no diagnosis. It never advises deleting a lock file.
- **How this avoids new friction.** A run that waits today still waits. Only the unverifiable-holder case ends, and today it would hang.

**Tests.**
- Two homes, one program: they serialise.
- Two app updaters: they serialise.
- A shell install racing a daemon update: the shell never writes.
- A replaced program while the child spawns: refused by `--expect-release`.
- A verified live holder: the waiter waits past 5 minutes (with a fake clock) and does not time out.
- An unverifiable holder: it times out with the fixed message.
- Lock files are never removed by any path.
- A deadlock test in which the parent holds the destinations and the child takes the home lock.
- The host follow-up while a second process refreshes the home.
- Two homes sharing one program.
- Re-acquiring a held lock fails the assertion.

### A7.10 Spec 074's amendment A1: host plugins and MCP servers (amends 074 §10.2 U1, §12.4)

The plugin step is a follow-up owned by spec 074's amendment A1, proposed in its own pull request; this amendment copies none of its text. Until it merges, the plugin step stays as it is today (not hardened), and the installer prints its status line as an unhardened follow-up.

**Interim rule.** Each clause of this amendment that depends on an unmerged PR states what applies until that PR merges, in these words: "Until #NNNN (slice X) merges, <interim behavior>."

| Clause | Depends on | Interim behavior |
| :-- | :-- | :-- |
| Restart-line and notice (A7.10) | #1268, spec 074's amendment A1 (d) | The installer prints the restart line; the startup notice is absent. |
| Plugin follow-up in the journal | #1268, spec 074's amendment A1 (b) | The plugin step is recorded as `applied` or `failed` by its exit code, and is not hardened. |
| `--status-exit` in the app | #1267 | The app does not pass it; item 4 of spec 120's amendment A1 applies. |

### A7.11 (v2) Acceptance criteria

Narrowed ACs are marked.

- **AC-1 (replaced).** After the program rename, `delphi update` and `install.sh` exit 0 (no `--status-exit`), 4 (with it), or 130 or 143 after a caught signal. They never exit 1. This is the matrix of A7.3.
- **AC-2 (narrowed).** A failure before the program rename leaves the program, console and app byte-identical and removes this run's temps; if a temp cannot be removed it is named. A failure of the rename itself does the same.
- **AC-3 (replaced).** No automatic restore exists. A crash at any point leaves either the old program (not committed) or the new one (committed), never a mix, and recovery only finishes follow-ups.
- **AC-4 (reworded).** For every kill point of A7.5 (before the journal, after it, after each rename, before and after the state `committed` is published), the next `delphi update` reaches the right decision by identity. A crash after the program rename but before the journal was deleted is **not** undone. A backup whose hash does not match the journal is never promoted.
- **AC-5.** `install.sh` run with a program that reports a version other than the tag exits 1 and installs nothing. The install keeps `delphi.prev` when upgrading from a different version.
- **AC-6 (replaced).** `SIGINT` and `SIGTERM` before the commit exit 130 and 143, remove this run's temps and change nothing. After the commit they exit 130 and 143 and print the state `committed-incomplete`. `SIGKILL` and power loss print nothing. The next run prints the recovery state (the matrix of A7.3).
- **AC-7 (replaced).** The recorded order of filesystem calls per commit step is write, file `fsync`, rename, directory `fsync`. This proves call order, not durability on hardware (see Not verified).
- **AC-8 (v4).** A managed-link upgrade whose follow-up fails can be retried, or rolled back, without an "outside change" refusal. After a completed upgrade, a second upgrade matches. After a rollback, the next upgrade matches. A file changed by anything else is refused.
- **AC-9 (replaced).** Workspace crash tests at each point, each followed by a normal run that ends in a consistent workspace with a usable previous generation:
  - during the generation build
  - after the build and before the pointer rename
  - at the pointer rename
  - after each of N projection writes
  - after the manifest
  - at each step of abort recovery
  - before the sweep
  - **during recovery itself**, at each of its steps

  A reader loop checks that every snapshot it opens verifies against its manifest.
- **AC-10 (replaced).**
  - Two updates on one destination, from different homes, serialize.
  - Two desktop-app updaters serialize.
  - `--only-newer` is rechecked under the lock.
  - A lock file is never removed by any path or message.
  - A waiter whose holder is verified alive is never refused, however long it waits. Only an unverifiable holder ends the wait, after 5 minutes of monotonic time, with the fixed message.
  - No process takes a lock it already holds.
- **AC-14 (narrowed).** Every failure the process survives and can write to a stream for prints the three-part contract. This excludes `SIGKILL`, power loss and a closed stderr.
- **AC-15 (replaced).** No new prompt, flag or required command for an interactive operator. `--status-exit` is passed by the daemon, not typed. A lock wait is shown with a progress line and never refuses a run whose holder is alive.
- **AC-16 (new).** The matrix of spec 120's amendment A1: old daemon with new program, new daemon with old program, new with new, and `--only-newer` with and without `--status-exit`. Each of exit 0, 1, 3 and 4 with and without a parseable `Installed` line. The approved version is verified exactly. A skip is never read as 4.
- **AC-17 (v4).** The binding is never left naming a hash that no installed file and no journal contains. A crash at each point of A7.5, including between the rename and the binding update, leaves a state that the next run accepts as Delphi's own.
- **AC-18 (new).** `update --workspaces-only` as a child completes with the parent holding the destinations, and does not wait on them (it takes no destination lock of its own). A refresh that runs as a top-level command takes its own locks in the same order.

### A7.12 (v2) Tests

- **Crash injection.** A test-only hook (`DELPHI_TEST_CRASH_AT=<point>`, compiled only for tests) exits the process at each named point of A7.5 and A7.8. A table test runs every point, then a normal run, and asserts the state.
- **Call order.** An fs-operation recorder asserts the order in AC-7 for the program, console, app, journal and workspace pointer.
- **Locking.** Two helper processes on one destination from different homes, a held-lock helper for the wait line, a parent and child for the order, and the unverifiable-holder timeout with a fake clock (the verified-holder wait has no timeout).
- **App compatibility.** Table tests over `update_finish` and the program's exit and stdout (AC-16).
- **Symlink.** The matrix of AC-8, including a swap during the rename.
- **`install.sh`** (restored from v1): wrong-version binary gives exit 1 and nothing installed (AC-5); a symlink matrix (AC-8).
- Both interleavings of each pair:
  - **Projection.** An operator save before the rename-aside, and an operator save between the rename-aside and the placement.
  - **Lock.** `P` running the plugin step while another process holds `connections`, and the reverse.

### A7.13 (v4) Slices (re-estimated)

| Slice | Content | Hours |
| :-- | :-- | --: |
| S1 | Exit table, status lines; v4 matrix | 6 |
| S2 | Journal, receipt, rollback, app swap recovery, old-UI verify; v4 single protocol, backups, journal states, resumable rollback; v4.2 scope in the journal, identical bytes, UI backup copy fsync (1 h); v4.3 the transaction kinds; v4.4 the undo storage; v4.5 the `refresh-only` recovery branch and the check order; the refresh identities record and rollback acceptance (1 h) | 30 |
| S3 | Lock library, shell delegation, child binding, waiting; v4 lock table and assertions; v4.2 `connections` ownership | 14 |
| S4 | Workspace generations, readers, removals, recovery; v4 snapshot acquisition and projection journal; v4.2 aside restore; v4.3 forward preservation; v4.4 the aside quiescence and the scope sentence | 23 |
| S5 | `install.sh`: private staging, `--version` check, hand-off to `self-install --commit`, traps (exit 130 and 143), pass the program's exit code (3 h). The commit entry `self-install --commit`: runs A7.5 and takes the locks (4 h). | 7 |
| S6 | Managed-target consent and binding; v4 binding reconciliation; v4.1 pre-amendment install fallback (A7.7 1b); v4.2 binding recheck | 10 |
| S9 | Crash-injection harness and integration tests; v4.2 the new tests; v4.3 the tests; v4.4 the rollback tests; v4.5 the tests | 17 |
| **Total** | | **107** |

### A7.15 What it does not change

- The consent plan and phrase of `connect`
- Checksum and attestation rules
- The refusal to downgrade
- That the installer never makes the launch link
- Any capability. No path that worked before is refused except an install that would have left a bad state.

### A7.16 Simpler alternative considered

- **Alternative:** change only exit codes and print the failure lines (S1), and leave the rest.
- **Why not:** it fixes the reporting, not the states. A failed follow-up would not resume (A7.5 step 6), the workspace retry would still be poisoned, and the link would still be refused.
- **Cost:** S1 alone is 6 of the 107 hours and could ship first if the operator wants it.
