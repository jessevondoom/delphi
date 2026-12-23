---
id: rewrite-install-and-update
title: "Releases, install and update"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, install]
---

# Releases, install and update

This chapter says how Delphi gets onto a machine, how it is kept current, and what is true after a step fails. Operators use it when they install or update. Maintainers use it when they make a release.

The parts fit together like this:

- A **release** is a signed, checksummed archive for one platform. It holds the **program** (`delphi`), its full-screen **console** (`delphi-ui`), and on macOS the **app** (`Delphi.app`).
- The program carries a **seed**: the constitution, roles, skills and other files it ships. These are the **release files**.
- The **installer** (`install.sh`) puts the first copy on the machine. `delphi update` replaces it later.
- The **Delphi home** holds all of Delphi's working state, outside every project. Inside it, each **workspace home** holds one workspace.
- Files are divided into three **ownership zones**, so an update never touches what belongs to a person or a team.
- To **ratify** a file is to accept its exact bytes as something agents may run under. A ratified file is **pinned**: its hash is recorded. A change that is not ratified waits as a **pending proposal**.
- `delphi doctor` reports whether the result is healthy.

Host plugins are covered in "The plugin, the launch path and delphi connect". A tester's first steps are in "First run, setup and capabilities".

## 1. What a release contains

**INST-1. One program with an embedded seed.** The `delphi` program embeds a read-only, hash-verified snapshot of its seed: `GOVERNANCE.md`, `SPEC.md`, `REVIEW.md`, `agents/`, `skills/`, `themes/`, `templates/`, seed `context/` and `memory/` templates. It is embedded at build time from the Delphi repository, which is the install source. `core-manifest.json` travels with it and records each file's `blake3` hash and provenance tier. That repository's `missions/` and `specs/` are Delphi's own design records and are not seeded. Building Delphi with Delphi works like any other project: an installed program, and a workspace whose `projects` entry points at the repository. [006/1#3, 006/2.1#2, 006/3.1#11]

**INST-2. Setup needs no network.** `delphi init` works fully offline. The embedding model for semantic search is compiled into the program, so nothing is downloaded. This makes the program about 130 to 160 MB, depending on the model, a size the operator chose. The release's checksums and build attestation therefore cover the model. The model's own origin (repository, revision, quantization) is in the package header and is shown by `delphi kb model info`. The release also compiles in vectors for the documents it ships, so a fresh workspace has semantic search on its first query. The release stops if those vectors do not cover the seed. [006/2.1#3]

**INST-3. The release snapshot is kept.** `delphi init` and every `delphi update` write the installed release's core files to `base/`, read-only. A three-way merge needs the ancestor's content, not only its hash. `base/manifest.lock` records the `blake3` hashes so that `doctor` can verify them. [006/2.1#4]

**INST-4. Platforms.** Delphi supports macOS and Linux, each on `arm64` and `x86_64`. Windows is unsupported because Unix sockets, `flock` and the sandbox are POSIX-specific. [006/2.2#8]

**INST-5. Program and console ship together.** The console is a standalone executable built per target. The archive holds both files. The installer, the Homebrew formula and `delphi update` install both in one run, the program first (INST-58b), and `delphi update --rollback` restores both. A release without the console leaves the installed one alone. With none installed, `delphi` uses the inline console. [006/3.5#9]

## 2. Where files live and who owns them

### The Delphi home

**INST-6. Delphi is an installed tool.** Its whole working state lives in the Delphi home, outside every project. Project repositories, including Delphi's own source repository, contain no Delphi files. [006/3.1#2]

**INST-7. Finding the home.** The home is `--home`, else `DELPHI_HOME`, else `~/.delphi`. An empty `DELPHI_HOME` counts as unset in every command and in the installer (`${DELPHI_HOME:-$HOME/.delphi}`), so the two never disagree on where the home is. [006/2.2#11]

**INST-8. Layout.** In every spec, `.delphi/…` means the workspace home, never a directory in the project. [006/3.1#3, 006/3.1#4]

| Path under `$DELPHI_HOME` | Holds |
| :-- | :-- |
| `run/` | sockets, PID files and lock files |
| `themes/<name>/` | the operator's theme packs (built-in packs ship in the program) |
| `operator/` | the operator's own cross-workspace files (INST-13) |
| `workspaces/<name>/config.toml` | project paths, providers, budgets |
| `workspaces/<name>/core/` | Zone 1: the operator's customizations of built-ins |
| `workspaces/<name>/base/` | Zone 1: the release snapshot, read-only, with `manifest.lock` |
| `workspaces/<name>/team/` | Zone 2: `REVIEW.md`, `context/`, `specs/`, `agents/custom/`, `skills/custom/`; optionally a git clone of a team registry, synced with `delphi sync` |
| `workspaces/<name>/local/` | Zone 3: `memory/`, `missions/` (with `events.jsonl`), `state.db` |
| `workspaces/<name>/local/ratified.lock` | the hash of every ratified file |
| `workspaces/<name>/local/ratified/` | copies of the ratified versions, which are what the daemon loads |
| `workspaces/<name>/local/proposals/<mission>/` | staged proposals, written by the daemon only |
| `workspaces/<name>/worktrees/<task-id>/` | git worktrees of the project, outside its checkout |

The previous program is kept as `delphi.prev` beside the installed program, not in the home (INST-60). `local/bundles.lock` is daemon state with history; see "Org bundles: format, trust and use". [006/3.1#3, 006/0#3, 006/4#16]

**INST-9. Logical paths.** Role manifests use logical paths, which `delphi-core` resolves: `missions/**` and `memory/**` to `local/`; `context/**`, `specs/**` and `REVIEW.md` to `team/`; `@worktree/**` to the task's worktree. [006/3.1#4]

### The three zones

**INST-10. Three owners, three update paths.** Upstream files, team files and personal state are kept apart. If one git repository held all three, updates would conflict constantly with local lessons, missions and config, and private plans or lessons could be pushed to a public repository. [006/1#5, 006/1.2#3]

| Zone | Paths | Owner | Updated by | Protection |
| :-- | :-- | :-- | :-- | :-- |
| 1, core | `GOVERNANCE.md`, `SPEC.md`, `agents/<role>/AGENT.md`, `skills/<builtin>/**`, and the release `context/heuristics.md` | the release | `delphi update` | compared with `base/`; conflict markers are never written into active prompts |
| 2, team | `REVIEW.md`, `context/**`, `specs/**`, `agents/custom/**`, `skills/custom/**` | the team or repository maintainers | `delphi sync` or git | untouched by a program upgrade |
| 3, operator | `memory/agents/**`, `missions/**`, `.delphi/worktrees/**`, `.delphi/state.db`, `.delphi/config.toml` | the operator | the operator and the local orchestrator only | `delphi update` and `delphi sync` may not overwrite or delete it |

A path allowlist compiled into the program enforces Zone 3 at run time. [006/3#2, 006/3#4, 006/3#5, 006/3#6, 006/3.3#2]

**INST-11. Team files.** Synced files merge by rule id and pass a taint gate. Incoming changes to `REVIEW.md` and `heuristics.md` arrive as proposals. A team override lives in `team/agents/custom/<id>/AGENT.md`. Precedence is the operator's `core/`, then team, then built-in. An override may only narrow the built-in role's scope. [006/3#5]

**INST-12. Built-ins.** A Zone 1 file with no local customization is read from `base/`. A copy appears in `core/` only when the operator customizes it. [006/3.1#5]

**INST-13. The operator home.** `$DELPHI_HOME/operator/` holds what belongs to one person across all workspaces: [006/3.2#2]

| Path under `operator/` | Holds |
| :-- | :-- |
| `profile.md` | preferences, written or ratified by the operator |
| `heuristics.md` | personal rules, ids `O-…`, under the Rule of 25 caps |
| `memory/agents/<role>/lessons.md` | personal lessons |
| `core/agents/<role>/` | personal overrides of built-ins in all workspaces |
| `skills/` | personal skills, with their scripts pinned |
| `base/` | the release ancestor for merging `operator/core/` |
| `ratified.lock`, `ratified/` | pins and copies, as in `local/` |
| `proposals/` | written by the daemon only |
| `locks/` | compare-and-swap locks for operator files |

**INST-14. The operator home across commands.** `delphi init` creates it if absent: an empty `profile.md` and `heuristics.md`, `base/`, and `ratified.lock` and `ratified/` seeded from the release. `doctor` checks 3, 4 and 8 and `delphi lint` validate it. `delphi update` merges `operator/core/` against `operator/base/`, and its ratification step covers operator files. `delphi update --rollback` restores `operator/base/` and `operator/ratified/` too. [006/3.2#3, 006/3.2#4]

**INST-15. Moving the operator home** (planned after v1, not built). `delphi operator export|import` moves it between machines as an encrypted bundle. [006/3.2#5]

**INST-16. Heuristics by scope.** The release heuristics are a Zone 1 file, `base/context/heuristics.md`, ratified with the release. `init` creates an empty team file `team/context/team-heuristics.md` and an empty workspace file `local/heuristics.md`, each with frontmatter and `active_rules: 0`. [006/3.3#2]

### What stays out of a project

**INST-17. The clean-repo rule.** A registered project is clean when it has no `.delphi/` directory and no file in its working tree was created or modified by Delphi, except through a merge the operator approved. The rule goes by who made a file, not by its content, so Delphi's own source repository is clean although it contains `GOVERNANCE.md` and `agents/`. [006/3.1#8]

**INST-18. Footprint in `.git/`.** Delphi's only traces are worktree metadata (`.git/worktrees/`) and checkpoint refs (`refs/delphi/checkpoints/*`, never pushed by default). `delphi gc` removes both when a task's worktree is pruned. [006/3.1#9]

**INST-19. Specs for project work** live in `team/specs/`. Implementation pull requests cite them as `Implements-Spec: <workspace>/specs/NNN-<slug>.md`, and the pull request body links the spec text. [006/3.1#10]

### Finding the workspace

**INST-20. Resolution from a project.** `delphi` and `doctor` walk up from the current directory to its git root, then look for workspaces whose `config.toml` `projects` contains that root. [006/3.1#7, 006/3.5#5]

| Matches | Result |
| :-- | :-- |
| exactly one | it is used |
| several | an error; `--workspace <name>` or `DELPHI_WORKSPACE` is required |
| none | bare `delphi` uses the `default` workspace, creating it if needed, and prints one line with the command that registers this folder; other commands say to run `delphi` or `delphi init --project <root>` |

**INST-21. Outside any git repository**, the `default` workspace is used. Bare `delphi` creates it on first use, with no registered projects; it holds only the built-in memories, context and agents. Other commands that resolve a workspace (such as `doctor`, `chat` and `kb`) use it when it exists and otherwise require `--workspace`. [006/3.1#7, 006/3.5#4]

**INST-22. A deleted working folder** is not "outside any git repository". If the folder can no longer be read because it was deleted under a running host, resolution starts from `$PWD`, then `$CLAUDE_PROJECT_DIR`. With neither, it refuses unless a workspace is named. [006/3.1#7]

**INST-23. A named workspace must exist.** `--workspace` with a name that does not exist is an error and never creates one. [006/3.5#5]

## 3. What an update ratifies

**INST-24. The daemon loads only ratified copies.** It loads only what is in `local/ratified/`. At startup it compares live files with `local/ratified.lock`. If they differ, for example after a raw `git pull` in `team/` or a hand edit, it keeps loading the last ratified copy and stages the difference as a Red-tier proposal. Replacing the program by any other route therefore cannot change active rules by itself. No other path, `delphi sync` included, can change what agents run under without ratification. The exceptions are release files under INST-26 and INST-29. [006/3.1#6, 006/4#4]

**INST-25. What is pinned.** `ratified.lock` records the `blake3` of: [006/3.1#6, 006/3.3#3]

- every ratified `GOVERNANCE.md`, `REVIEW.md` and `context/heuristics.md`;
- the team and workspace heuristics files;
- every `AGENT.md` and `SKILL.md` in use, whether built-in, `core/` or `team/`;
- every file under `skills/custom/**/scripts/**`;
- the active theme pack;
- every `memory/agents/*/lessons.md`;
- every operator-approved spec, keyed by its exact content hash. If an approved spec's hash no longer matches, `doctor` check 3 reports that it needs re-approval.

The spec pin is for specs inside a workspace's tree. Delphi's own repository, when built outside a daemon, needs no pin; see "Writing and approving a spec". [006/3.3#3]

**INST-26. Running the update is the approval.** Typing `delphi update` is the operator's approval of what that release ships. When the workspace step finishes, every pending proposal that is a release file held byte for byte as the release has it is ratified: the copy goes to `local/ratified/` and the pin to `ratified.lock`. "As the release has it" means the same `blake3` as the running program's `core-manifest.json`, or on `--rollback` as the restored `base/manifest.lock`. `GOVERNANCE.md`, `REVIEW.md`, manifests, skills and the built-in theme are covered. The release's charter is approved this way without a stop to show the difference, unless the operator asks to review (INST-30); the charter itself states this exception. `REVIEW.md` is approved only while the team's copy equals the release's, and an update never rewrites the team's copy, so its edits are safe. The update prints the names it ratified. The source is the release, not an agent. [006/3.7#3, 006/4#4, 036/2#4, review:g8-c31, review:g8-c32]

**INST-27. What an update or refresh never ratifies.** These stay pending proposals for `/ratify`: [006/3.7#4, 036/2#5]

- a file the operator customized (`core/`) or wrote (`team/`, `local/`);
- a file changed by `delphi sync` or a raw edit;
- any file whose bytes differ from the release's;
- endpoint, access or credential config (`config.toml#access`);
- a spec approval, a deleted pin, or an org bundle;
- anything under the operator's memory.

A customized file still gets the release's version beside it (INST-55).

**INST-28. Who starts an update, and what approves files.** The operator starts an update by running `delphi update` (or `--dev`). The app may start one with the operator's consent, and the installer may finish one. The app key's `update` permission is that consent: the typed code is optional, and there is no hourly wait between updates (decided, not built). The details, including keys that already hold the permission, are in "The app's boundary, key and grants". [review:g7-d05, review:g7-d06] No daemon, agent, hook, relay, timer or `delphi run` can start one on its own. Only an update the operator types approves files under INST-26 (decided, not built). An update started in the app leaves them pending; when the app has the operator's permission to ratify, it shows that approval as one action right after the update, so that no files wait in another place (decided, not built). `--check` writes and ratifies nothing. [006/3.7#5, review:g8-c34]

**INST-29. The start-time refresh.** In a signed build, the first interactive start after the program changed refreshes an older workspace and ratifies the release's own files, with nobody asked (decided, waits for the charter change). Until the operator ratifies a charter line for interactive starts, the charter's only exception is the operator running `delphi update`; today's program nevertheless ratifies at the first `delphi chat` or `delphi run`. The reason for the refresh is that operators should not have to ratify what the maintainers ship, and a verified signature tells a real release from a tampered one. A `delphi run` with nobody at a terminal accepts no new release files: it goes ahead on the files already approved and prints one line saying that new release files wait for `delphi update` (decided, not built). The reason is that unattended work must not approve the files that instruct agents. The cost is that a timer job uses the older files until the operator next updates or starts Delphi. [review:g8-d02] No daemon, agent, hook, relay, timer, narrator or `status` can start it. `DELPHI_NO_AUTO_UPDATE=1` turns it off. [036/1#2, 036/1#3, 036/2#4, 036/2#8]

**INST-30. Review first.** `delphi update --review` refreshes `base/` and leaves every change a pending proposal, so the operator can read the diffs before ratifying. It ratifies nothing for that run. It is not a gate: it adds no prompt, and no run is declined by it. [006/3.7#6, 006/9~A7-5-v4-Commit-protoco#4]

**INST-31. Rollback ratifies too.** `delphi update --rollback` ratifies the restored release in the same way, so the ratified copies and `base/` move together. [006/3.7#6]

**INST-32. Forward only.** A workspace newer than the program is left alone, unless the operator named the older version (INST-54). [036/2#9, review:g8-d14]

## 4. The release signature

The signature decides what an install may *ratify*. It does not decide whether a build may be *installed*, with one default exception: an unsigned tagged release (INST-39). There is no general refusal of unsigned builds.

**INST-33. What is signed.** The signature covers the manifest of seed files: `{"logical/path":"<blake3 hex>", ...}` for `GOVERNANCE.md`, `SPEC.md`, `REVIEW.md` and the `agents`, `skills`, `themes`, `context` and `memory` trees, keys sorted, no spaces. The signing tool builds it from the checkout and the program builds it from what it embeds; a test holds the two equal. [036/3#2]

**INST-34. The signature format.** Strict Ed25519 (RFC 8032) over the domain `xenia-release/1 \n version \n kid \n manifest hash \n signed_at`. The version is the verifier's own, so a signature for one release does not verify under another, and a development build is a different version from the release it grew from. The leading label stops a bundle, record or fresh-record signature from being used as a release signature, and the reverse. [036/3#3]

**INST-35. The trust list.** `release-keys.json` is compiled in. It lists public ids (`did:key`), each `active` or `revoked`. An empty list trusts nothing. [036/3#4]

**INST-36. What the signature does not vouch for.** It does not cover the Rust code or the executables. It says only that these seed files are what the maintainers' CI built from `main`. The code is protected by review, branch protection, and the checksum and build-record checks of INST-54. A signature does not make a hostile code change safe. [036/3#5, 122/5#3]

**INST-37. The three signature states.**

| Build | Behaviour |
| :-- | :-- |
| signed and valid | INST-26 and INST-29 apply |
| unsigned (built locally, or older than the key) | no start-time refresh; `delphi update` ratifies when the operator runs it; the lock records `unsigned-dev-build`; `doctor` check 2 reports `warn`, never `ok` |
| signature present but invalid | nothing is ratified; `delphi update` refuses before it reads the workspace; `delphi release` exits 1; `doctor` fails check 2 |

Invalid means that a file, the version, the key or the signature is not what was signed, or that the key is revoked or not in the trust list. An invalid build never falls back to "unsigned". A valid signature is recorded in the lock as `ed25519:<kid>`. Hash verification of `base/` applies in every state and fails on any mismatch. [036/2#6, 036/2#7, 006/3.4#2, 006/3.4#3, 036/6#2]

**INST-38. Requiring signed releases.** `--require-signed` on `delphi update`, `DELPHI_REQUIRE_SIGNED=1`, or `[update] require_signed = true` in a workspace's `config.toml` also refuses an unsigned build. The config setting is a ratified access block. It counts if either the live file or the ratified copy has it: adding it takes effect at once, and removing it takes effect only when the removal is ratified, so an organization's enforcement cannot be loosened by editing a file. A rollback is exempt, because it restores a release that was already ratified. `doctor` warns when a workspace requires signed releases and the build is not one. [036/2#7, 036/6#3]

**INST-39. An unsigned tagged release is refused by default** (decided, not built). `--allow-unsigned` is the way past, for people who build from source. A tagged release is a version with no `-dev.` part that is not a local build. Source builds, development builds and the dev channel are not affected, because refusing them would break people for no protection. The reason for the refusal is that what an install may bring onto the machine is input that is not the operator's; signed releases install as before. The condition for turning this on has two halves. Three consecutive signed releases exist: 0.7.3, 0.7.4 and 0.7.5. `doctor` must also show "signed release" on the operator's installs, and that is checked before the default changes. [036/8#3, review:g8-d03]

### Keeping the key

**INST-40. Making and storing the key.** [036/4#2, 036/4#3, 036/4#4]

1. On a trusted machine, run `cargo run -p delphi-release -- keygen --out <file>`. It prints the public id and refuses to overwrite a file. The key file has mode `0600` and is never printed.
2. Add the public id to `release-keys.json` in a reviewed pull request.
3. Store the key as the repository secret: `base64 < <file> | gh secret set RELEASE_SIGNING_KEY`. Keep an offline copy and delete the file from the machine.

`delphi-release` (`keygen`, `manifest`, `sign`, `verify`) is the maintainers' tool and is not shipped. [036/6#2]

**INST-41. Signing in CI.** The `sign` job in `dev.yml` and `release.yml` signs every build and runs `delphi-release verify` against `release-keys.json`. If the secret is set and its id is missing from the list, the workflow fails, so a mistake is loud. One step of one job reads the secret, writes it to a `0700` directory with `umask 077`, and removes it before the next command. [036/4#5, 036/5#4]

**INST-42. The committed signature stays empty.** `crates/delphi/release.sig.json` stays `{}` in the repository, and a test fails otherwise. A signature belongs to one build; a committed one would make every later build invalid. CI writes it into the build it signs and nowhere else. [036/5#3]

**INST-43. Rotation and compromise.** To rotate, add the new id, ship a release signed with both available, then mark the old id `revoked`. If a key is compromised, mark it `revoked` and ship; every build with the new list refuses what the old key signed. An install trusts the list it was built with, so a revocation reaches it only with its next update. [036/4#6, 036/7#8]

**INST-44. Reviewed trust files.** The actual control is `merge-gates.toml`, the list of merge paths that need the operator at a terminal; see "Merging to main". `.github/CODEOWNERS` is a marker. It names the files that decide what an install trusts: the trust list, the signing tool and verifier, the update and seed code, the workflows, the constitution, rubric, roles, skills, themes and heuristics, and the code that enforces ratification, provenance, paths, approvals, gates and execution. CODEOWNERS only *requests* a review. With one maintainer it cannot bind, because GitHub does not let an author approve their own pull request. [036/5#2, 076/6#4, review:g8-c36]

**INST-45. One key for both channels, until there are outside users** (split decided, not built). Dev builds are signed with the release key, so the maintainers' own installs take the real path. When the first outside operator appears, split the keys: the release key goes in a GitHub Environment `release` that requires the operator's approval and is used only by the tag-triggered run, and dev builds use a dev key from the ordinary secrets. Each key then gets a `channel` field; release builds trust only release keys and dev builds trust both. Before that, a second key adds nothing, because whoever can run a workflow on `main` and read secrets gets both. [036/8#2]

## 5. Channels

**INST-46. How Delphi is distributed.** [006/1#4, 006/2.2#6, 006/3.6#2, 122/10.2#2]

| Channel | How | Notes |
| :-- | :-- | :-- |
| stable | `install.sh`, then `delphi update` | the main path; never offers a prerelease |
| Homebrew | `brew install <org>/tap/delphi` | also installs completions (`zsh`, `bash`, `fish`) and manpages |
| development | `delphi update --dev` | a build of `main`, made on request |
| disk image | `Delphi-vX-<target>.dmg` | macOS fallback (INST-104) |

**INST-47. Homebrew.** If the program lives under a Homebrew prefix, `delphi update` prints the exact `brew upgrade` command and changes nothing, so that Homebrew's own records stay true (decided, not built). Homebrew works only while the repository is public, and the docs say so. [006/2.2#6, 076/1.1#3, review:g8-d29]

### The development channel

**INST-48. Builds on request.** A build of `main` is made when someone asks, not on every push, because a build took 75 to 110 minutes and competed with pull request checks for the capped macOS runners. To ask, push a tag named `dev-*` on a commit that is on `main`, or run the `dev` workflow from `main`. A run from another branch, or a tag on a commit not on `main`, stops at the workflow's `guard` job. [006/3.6#3]

**INST-49. What a dev build is.** It is published as the GitHub prerelease `dev`, replacing the previous one. Each archive is named for the exact version it reports, `delphi-v<crate version>-dev.g<commit>-<target>.tar.gz`, with a `.sha256` and a build-provenance attestation, and holds `delphi` and `delphi-ui`. `dev/stamp-version.sh` stamps the version into the build, so the version checks treat each dev build as a different release. A build older than the published one is not published; to go back on purpose, first run `gh release delete dev --cleanup-tag --yes`. While the release is being swapped, `--dev` briefly finds nothing. `install.sh` and Homebrew do not follow this channel. [006/3.6#3]

**INST-50. Using it.** `delphi update --dev` runs the same checks as a stable update, and `--check` works with it. It installs whenever the published build differs from the running one, not only when it is newer. It cannot be combined with `--version`. A plain `delphi update` moves a dev build to the stable release of its version, or any later one. [006/3.6#5]

**INST-51. Trust in a dev build.** It is whatever is on `main` at that moment, merged after review and CI, but it is not a release. The checksum and attestation protect against a damaged download, not against a compromised repository. [006/3.6#6]

## 6. Checking where a download came from

**INST-52. Origin, not signature, decides installation.** `install.sh` and `delphi update` install a release signed or not, as long as it comes from the originating repository through this main path. A source build and any release made before the key are unsigned by nature. INST-38 and INST-39 tighten this. [036/7#2, review:g8-c30, review:g8-c35, review:g8-d03]

**INST-53. The origin rule for updates.** When releases are read from the project's own API, only these assets count: its browser download address (`ORIGIN_DOWNLOADS`) and its asset API addresses under `https://api.github.com/repos/jessevondoom/delphi/releases/assets/`. A link to anywhere else in the answer is ignored, and if nothing is left the install stops with "no build for this machine". A mirror the operator named with `DELPHI_RELEASES_URL` is trusted, and `delphi update` says every time that it is reading from the mirror and not from the project's repository. The repository is named in `selfupdate.rs` (three constants) and in `install.sh` (`REPO`); a test fails if they disagree. [036/7#3, 036/7#4, 076/3.2#4, 076/3.2#5]

**INST-54. The checks.**

- `delphi update` requires the checksum to match before unpacking. It then runs the installer's build-record check by itself and asks nothing (decided, not built); the rule is FIRST-123 in "First run, setup and capabilities" [review:g8-d04]. After that the new program must run and report the version it claims. An archive may be at most 512 MiB (`MAX_ARCHIVE`) and an extracted program at most 384 MiB (`MAX_BINARY`), to prevent excessive memory use. [006/3.6#5, 006/4#2, 036/3#5]
- `delphi update` refuses a version lower than the installed one unless the operator named that version or passed `--allow-downgrade`. This defends against downgrade attacks. Naming a version is consent for the program and the workspace files together, with no second flag or question (decided, not built: today the workspace refresh still asks for `--allow-downgrade`). The schema guard of INST-62b still holds. [006/4#2, 036/2#9, review:g8-d14]
- `install.sh` requires the checksum, then accepts evidence in the order below. The checksum alone is not enough, because it comes from the same place as the file. For the same reason no text calls the checksum file, or a download that only matched it, signature-verified [review:g7-f01]. [076/3.3#3, 076/3.3#4, 076/3.3#5, 076/3.3#6, 076/6#3]

| Tier | Evidence | Rule |
| :-- | :-- | :-- |
| 1 | a verified build record: `gh attestation verify ... --signer-workflow` succeeds | Used when `gh` is signed in. If a record exists and does not verify, the install stops. It never falls through. |
| 2 | a build record looked up at `api.github.com` without `gh`, and read but not verified | Used only when `gh` is missing or not signed in. It is openly called weaker. |
| 3 | neither | Stop and install nothing, unless `DELPHI_SKIP_ATTESTATION=1`, which is noisy. |

The installer never runs the download to ask who made it, because a hostile program could simply print a good answer. The unpacked build is run only after a check has passed or was skipped, and only for `--version`. Tier 2 is weaker than tier 1 because the record's signature is not checked on this machine. It relies on GitHub's own access control over who can write records for the repository, and Delphi has not verified that. Attestations for a private repository need GitHub Enterprise Cloud, so a private copy on a personal account has no build record and needs `DELPHI_SKIP_ATTESTATION=1`. The full rules and messages are in "First run, setup and capabilities". [076/3.3#2, 076/3.3#6, 076/8#4, review:g8-c29]

### Private repositories

**INST-55a. Same install, existing credentials.** People with access install and update from a private repository with the credentials they already have for `gh`, with no loss in what is verified. A personal account and a GitHub Enterprise Cloud organization must both work. The host is `github.com`; GitHub Enterprise Server, `*.ghe.com` and Enterprise Managed Users are out of scope. [076/1#2, 076/1#3, 076/1.1#4]

**INST-55b. Finding a token.** The installer and the updater use one lookup: `GH_TOKEN`, then `GITHUB_TOKEN`, if set and non-empty; otherwise the output of `gh auth token`; otherwise none. With no token a public repository still works anonymously. [076/2#2, 076/2#3, 076/2#4, 076/2#5]

**INST-55c. Protecting the token.** It is sent only to `api.github.com` (and `github.com`). It is never sent to a mirror or to the storage host an asset redirects to, and never printed, logged, cached or written. Redirects are followed only over HTTPS, and the `Authorization` header is removed on any redirect to another host. The reason is that the token is a credential that now crosses a network client. [076/2#6, 076/1.1#5, 076/3.2#3, 076/6#2]

**INST-55d. How each tool downloads.** `install.sh` uses `gh api` and `gh release download` when `gh` is signed in or a token variable is set, and anonymous `curl` otherwise. It has no `curl`-with-token path, so `gh` is the one place it handles a credential. `delphi update` sends the token as `Authorization: Bearer` and uses each asset's API URL with `Accept: application/octet-stream`, because a private repository's browser URLs do not take a Bearer token. [076/3.1#2, 076/3.1#3, 076/3.2#2]

**INST-55e. What to tell the operator.** On 401 or 404 with no token: ``if the repository is private, run `gh auth login` (or set GH_TOKEN) and try again``. On 401, 403 or 404 with a token: `if the repository is in an organization with SAML single sign-on, authorize the token for it`. Neither message includes the token. [076/5#2, 076/2#5, review:g8-f38]

**INST-55f. Workflows and host marketplaces.** The attestation step in `release.yml` and `dev.yml` must not fail the build when the repository's plan cannot produce attestations; the signature step still runs. A host whose plugin marketplace cannot authenticate to a private repository is documented as unsupported, with no workaround. That proof has not been made. [076/3.4#2, 076/4#2, 076/7#5]

## 7. Installing

**INST-56a. The command.** The documented one-liner is `gh release download --repo $REPO --pattern install.sh --output - | sh`. The anonymous `curl` form stays documented for a public repository. [076/3.1#4]

**INST-56b. The install path is a contract.** The installer writes `$DELPHI_INSTALL_DIR/delphi`, by default `~/.local/bin/delphi`. `delphi update` replaces that same file in place and never moves it, because other programs, such as an MCP host's `.mcp.json`, rely on the path. Homebrew's `bin/delphi` link is also stable across upgrades; the versioned Cellar path is not. `delphi mcp --check` and `delphi doctor` report from the filesystem whether a stable path holds this program. [006/2.2#7]

**INST-56c. The launch link.** `~/.local/bin/delphi` is the one path a host plugin launches. An install elsewhere is reached through a symlink there, which only `delphi connect`, in a plan the operator consents to, or the operator makes. The installer, `delphi update` and the daemon never make or replace that link. [006/2.2#7, 006/9~A7-15-What-it-does-not#5]

**INST-56d. A fork.** `DELPHI_REPO=owner/repo` installs another GitHub repository's releases. The installer says so on stderr. The checksum and attestation it verifies are then that repository's. The install records where it came from. A plain `delphi update` always takes new versions from the project's repository. When that would move the install from the fork to the project, it says so in one line first and names the command that brings the old version back, `delphi update --rollback` (decided, not built). The reason is that Delphi does not start trusting a fork for every later update. The cost is that a fork user must name the fork each time. [006/2.2#7, review:g8-d31]

**INST-56e. Mirrors.** `DELPHI_API` and `DELPHI_DOWNLOAD` name a mirror for `install.sh`. A mirror must be HTTPS, is announced with a loud warning, and receives no token. [076/3.1#5, 076/1.1#2]

**INST-56f. Installer steps** (approved, not built). `install.sh`: [006/9~A7-6-v4-install-sh#2, 006/9~A7-6-v4-install-sh#3, 006/9~A7-6-v4-install-sh#4, 006/9~A7-6-v4-install-sh#5, 006/9~A7-9-v4-Locks#12]

1. detects the operating system and architecture; [006/2.2#3]
2. downloads and verifies into a private temporary directory, and writes nothing to a shared target;
3. runs the staged program with `--version`; if it differs from the tag, exits 1 with nothing installed;
4. runs the staged program's commit entry, `self-install --commit`, which follows section 10 and holds the locks. A first install takes the same path. The commit entry keeps `delphi.prev` when upgrading from a different version.

**INST-56g. Installer exits** (approved, not built). The script returns the program's exit code. It passes no `--status-exit`, so an installed program with an incomplete follow-up exits 0 and prints the status lines. It never reports failure through `die` once the program is installed, because a script or the app could not then tell "installed, follow-up failed" from "nothing installed". `INT` and `TERM` remove the private directory and exit 130 and 143; after the hand-off, the program's own handling applies. [006/9~A7-6-v4-install-sh#6, 006/9~A7-6-v4-install-sh#7, 006/9~A7-1-Found-code-read-a#6]

**INST-56h. No new tool.** The installer stays POSIX `sh`. It needs no `flock` and no `perl`, because the program does the locking. [006/9~A7-6-v4-install-sh#9]

### `delphi self-install`

**INST-57a. Purpose.** `delphi self-install` copies the running program to `~/.local/bin/delphi`, or to `DELPHI_INSTALL_DIR`. It writes under a temporary name, sets mode 0755, moves the file into place and prints what it did. It needs no terminal and starts no process. An agent may run it when the operator is present in the session and directs it; an unattended agent is refused, so that it still cannot install Delphi (decided, not built: today every agent seat is refused). The limits in INST-57a to INST-57c are for plain `self-install`; its commit mode, `self-install --commit`, follows section 10. [122/10.1#3, review:g8-d15, review:g8-c34]

**INST-57b. What it will not overwrite.** It never writes over a symbolic link, nor over a file that is not an earlier `delphi`. It takes a file for one when the file is machine code that holds a text every `delphi` carries. It reads the file and does not run it. [122/10.1#3]

**INST-57c. Versions.** Every `delphi` carries its version as the fixed text `\0delphi-version:<version>\0`, which `self-install` reads from the destination's bytes. A newer `delphi` is kept, and the command says so and names `--allow-downgrade`, which replaces it. A `delphi` without the text is "a different delphi" and is replaced. If the destination is already this same program but not at mode 0755, its mode is set to 0755 and the report says so. [122/10.1#7]

## 8. Updating

**INST-58a. One command.** `delphi update` replaces the program, has the new program refresh the workspaces' built-in files, then restarts running daemons (`--no-restart` skips that). With no newer program it still refreshes the workspaces. `--check`, `--version`, `--dev` and `--rollback` apply to the whole sequence. There is no separate `self-update` or `rollback` command. [006/3.6#4, 006/1#6]

**INST-58b. The order of work.** [006/4#19, 006/4#20, 006/4#21, 006/4#22, 006/4#23, 006/4#24]

1. Download and verify (section 6).
2. Drain and stop daemons (INST-58c).
3. Stage, back up, publish the journal, commit (section 10).
4. Run the follow-ups: merge core files, ratify (which needs `base/` refreshed first), migrate and re-index, swap the console and the app, and the plugin step.
5. Write the receipt, then restart daemons.

The program is replaced first, and the console and the app after it. A failed follow-up is reported and can be resumed (INST-60a). A bad app bundle stops the update before anything changes (INST-70c). This order holds once section 10 is built. [review:g8-c33]

**INST-58c. Draining.** The update finds every daemon under `$DELPHI_HOME/run/*.sock`. It asks each daemon to drain (finish the current turn, persist, release locks) and stops it. If a task or worktree build is running, the update waits for it with a progress line and asks nothing, so that unattended work in progress is not lost. It does not wait forever, because that would hang a script just as a question does: after a set time, or when a task is waiting for the operator's answer, it finishes everything else, leaves the busy workspace as it is, and prints the command that completes it. A flag goes ahead at once (decided, not built). [006/4#3, review:g8-d30]

**INST-55. Merging core files.** The update compares three hashes for each Zone 1 file: the local file, the old `base/` and the new release. [006/4#6, 006/4#7, 006/4#8, 006/4#9]

| Local file | New release | Result |
| :-- | :-- | :-- |
| same as old base | any | `base/` takes the new release |
| customized | same as old base | the customization is kept untouched |
| customized | changed | `<file>.upstream-vX.Y` is written beside the local file, and the operator chooses `[A]ccept upstream / [K]eep local / [M]erge in $EDITOR`; with no answer the local file is kept, which loses nothing |

**INST-59a. Automatic three-way merge** (planned after v1, not built). If both changed, merge in memory. A clean merge is staged for ratification. An overlapping conflict stages the `.upstream-vX.Y` file and asks the operator. [006/4#10, 006/3#4]

**INST-59b. Database migration.** `state.db` is copied to `state.db.bak-<version>` first. Migrations then run in one transaction and changed Markdown is re-indexed incrementally. Because `state.db` is derived, a failed migration falls back to a full `delphi kb reindex`. A new embedding model, embedding format or chunker version is handled inside the index, not by a migration. [006/4#17]

**INST-59c. Updating from inside the app bundle is refused.** `delphi update` run from a program inside a `*.app/Contents/` folder refuses before it reads a release and changes nothing. It names `"<that path>" self-install`, then `delphi update`. Rewriting the copy in place would break the bundle's seal and could swap the bundle it runs from. `--check` still runs. [122/10.1#6]

## 9. Exit codes and status lines

This section and sections 10 to 13 were approved on 2026-12-16 and are not built (approved, not built). The installer, `self-install` and the program step of `delphi update` do not carry them yet.

**INST-60a. The promise.** Before the program is renamed into place, every step completes or leaves everything installed unchanged. That rename is the only **commit**. After it, nothing is undone automatically. A failed later step is a **follow-up**: it is reported, kept in the journal, and finished by rerunning the same command. Going back is explicit, with `delphi update --rollback`. [006/9~A7-2-v4-The-invariant#2, 006/9~A7-2-v4-The-invariant#3, 006/9~A7-2-v4-The-invariant#4, 006/4#25]

**INST-60b. Exit codes.** [006/9~A7-3-v4-Exit-matrix-th#2, 006/9~A7-3-v4-Exit-matrix-th#3, 006/9~A7-3-v4-Exit-matrix-th#4, 006/9~A7-3-v4-Exit-matrix-th#5, 006/9~A7-3-v4-Exit-matrix-th#6, 006/9~A7-3-v4-Exit-matrix-th#7, 006/9~A7-3-v4-Exit-matrix-th#8, 006/9~A7-3-v4-Exit-matrix-th#9, 006/9~A7-3-v4-Exit-matrix-th#10, 006/9~A7-3-v4-Exit-matrix-th#11, 006/9~A7-3-v4-Exit-matrix-th#12, 006/9~A7-3-v4-Exit-matrix-th#13, 006/9~A7-3-v4-Exit-matrix-th#14]

| Situation | Without `--status-exit` | With it |
| :-- | :-- | :-- |
| failure before the rename; installed program unchanged | 1 | 1 |
| `--only-newer`, and the release is identical or older, nothing pending | 3 | 3 |
| identical program, follow-ups complete | 0 | 0 |
| identical program, a follow-up incomplete | 0, with the status lines | 4 |
| installed, follow-ups complete | 0 | 0 |
| installed, a follow-up incomplete | 0, with the three status lines | 4 |
| recovery or rollback cannot complete, program is new | 0, with the status lines | 4 |
| lock timeout, holder cannot be verified | 1 | 1 |
| `INT` or `TERM` before the commit | 130 or 143, no change | same |
| `INT` or `TERM` after the commit | 130 or 143, and `committed-incomplete` is printed | same |
| kill that cannot be caught, or power loss | none; the next run prints the recovery state | same |

**INST-60c. Exit 1 has one meaning.** It is used only when the call left the installed program unchanged. After the rename the exit is 0, 4 (with the flag) or a signal code. [006/9~A7-3-v4-Exit-matrix-th#15]

**INST-60d. Signals after the commit.** The process finishes the current follow-up boundary, or stops at the next one, and exits. [006/9~A7-3-v4-Exit-matrix-th#17]

**INST-60e. Asking for exit 4.** `--status-exit` and `DELPHI_STATUS_EXIT=1` mean the same. The app uses the variable: an old program ignores an unknown variable, so there is no probe to go stale and the arguments do not change. [006/9~A7-3-v4-Exit-matrix-th#18, 006/9#3]

**INST-105. `--only-newer` is the app's update flag.** With it, an update installs nothing and exits with its own code, 3, when the release is not newer than the installed program. A pending journal is still resumed (INST-63a). [006/9#3, review:g8-f41]

**INST-61a. Three status lines.** Every `delphi update` and `install.sh` run ends with three lines: **program**, **workspace**, **hosts**. A skipped step says why. [006/9~A7-4-The-three-status#2, 006/9~A7-4-The-three-status#3]

```
program    ok       0.4.2 installed at ~/.local/bin/delphi (previous kept; `delphi update --rollback` restores it)
workspace  FAILED   step 3 of 3, refreshing workspace `acme`: <reason>
  state:  program 0.4.2 is installed; workspace `acme` is unchanged at 0.4.1
  repair: delphi update --workspaces-only
hosts      behind   claude-code plugin 0.4.1 (normal after an update): delphi connect claude-code --update
           Restart your host session so a running MCP server loads 0.4.2.
```

**INST-61b. What every failure prints.** Any failure in install, update, `connect --update` or the workspace refresh prints: [006/9~A7-4-The-three-status#4, 006/9~A7-4-The-three-status#5, 006/9~A7-4-The-three-status#6, 006/9~A7-4-The-three-status#7, 006/9~A7-3-v4-Exit-matrix-th#16]

1. `step N of M (name)` and the cause;
2. `state:`, what is installed now and what is unchanged;
3. `repair:`, one command that is safe to repeat.

A process that was killed cannot print, so the next run does.

**INST-61c. Output only.** The lines add no prompt, question or required terminal step. [006/9~A7-4-The-three-status#8]

**INST-61d. The restart line.** One line tells the operator to restart the host session. It prints only when the program changed and a host plugin or a running `delphi mcp` is detected. A running MCP server keeps the old code until its host session restarts, and nothing else says so. [006/9~A7-4-The-three-status#9, 006/9~A7-1-Found-code-read-a#9]

**INST-61e. The plugin step** is a follow-up owned by "The plugin, the launch path and delphi connect". One `[Y/n]` covers the whole plugin update after a Delphi update (decided, not built). When the operator asks for it in a host session they attend, that session may run the refresh of the host's files, and the host's own permission prompt applies (decided, not built). [review:g3-d04, review:g3-d05] Until the hardened version there is built, it is recorded as `applied` or `failed` by its exit code, the installer prints it as an unhardened follow-up, and there is no startup notice. Until the app's side of the exit codes is built, the app does not ask for exit 4. Pull requests #1268 and #1267 merged on 2026-12-17 as spec text only, so those merges change nothing by themselves. [006/9~A7-10-Spec-074-s-amend#2, 006/9~A7-10-Spec-074-s-amend#5, 006/9~A7-10-Spec-074-s-amend#6, 006/9~A7-10-Spec-074-s-amend#7, review:g8-f40]

## 10. How the program is replaced safely

This is the single protocol for replacing the program. It runs under the destination locks (section 13). Its working record is the **journal**; its final record is the **receipt**. A **run id** names one run.

### Up to the commit

**INST-62a. Stage.** Write the program, console and app next to their targets under temporary names. Fsync each file and its directory. [006/9~A7-5-v4-Commit-protoco#2, 006/9~A7-5-v4-Commit-protoco#3, 006/4#11, 006/4#12]

**INST-62b. Verify.** The staged program's `--version` must equal the tag, and it must run against the console already installed. The schema guard applies: an update never installs a program older than the workspace schema. [006/9~A7-5-v4-Commit-protoco#4, 006/4#13]

**INST-62c. Expected digests.** If `DELPHI_EXPECT_ARCHIVE_SHA256` or `DELPHI_EXPECT_EXE_SHA256` is set, the archive is checked before unpacking, and the program is checked before any backup or journal is written. The journal records the expectations and the checks done. A resume with the same expectations confirms the checks from the journal and does not repeat them. A resume whose journal lacks them, or that has different expectations, completes unchecked and says so, so that a new install never strands an old one. The caller's side of this is in "The app's boundary, key and grants". [006/9~A7-5-v4-Commit-protoco#4, 006/9~A7-5-v4-Commit-protoco#5, 006/9~A7-5-v4-Commit-protoco#75, 006/9#3]

**INST-60. Back up the program.** Copy the installed program to `delphi.prev.<runid>` beside it, fsync the copy and its directory, and check that its sha256 equals the old identity. It becomes the kept `delphi.prev` only when the receipt is published. An absent program is recorded as an absence marker. The console and the app are not backed up here; each stays untouched until its follow-up swaps it. [006/9~A7-5-v4-Commit-protoco#6, 006/4#14, 006/4#16]

**INST-62d. Publish the journal.** Write it to a temporary file, fsync, rename it to `journal`, and fsync the directory. It holds: [006/9~A7-5-v4-Commit-protoco#7, 006/9~A7-5-v4-Commit-protoco#8, 006/9~A7-5-v4-Commit-protoco#9, 006/9~A7-5-v4-Commit-protoco#10, 006/9~A7-5-v4-Commit-protoco#11, 006/9~A7-5-v4-Commit-protoco#12, 006/9~A7-5-v4-Commit-protoco#13, 006/9~A7-5-v4-Commit-protoco#15]

| Field | Content |
| :-- | :-- |
| run id | names the run |
| `kind` | `replace` or `refresh-only` |
| targets | for each: destination path, old and new identity (sha256 and size) or an absence marker, and the kept backup path; for the program also the in-flight backup path |
| digests | `expect_archive_sha256`, `expect_exe_sha256`, `checked` |
| scope | the flags in force (`--review`, `--no-restart`, `--only-newer`, `--version`, `--dev`, `--allow-downgrade`, `--workspaces-only`), the home, the exact list of workspaces to refresh, and the follow-up set |
| state | starts as `intent` |



**INST-62e. Commit.** Rename the program into place, then publish the state `committed` by temporary file and rename. If a crash falls between the two, recovery decides by identity (the installed sha256), never by the state field. [006/9~A7-5-v4-Commit-protoco#14, 006/4#15]

### Two kinds of run, and a skip

**INST-63a. The kinds.** [006/9~A7-5-v4-Commit-protoco#16, 006/9~A7-5-v4-Commit-protoco#17, 006/9~A7-5-v4-Commit-protoco#18, 006/9~A7-5-v4-Commit-protoco#19, 006/9~A7-5-v4-Commit-protoco#20, 006/9~A7-5-v4-Commit-protoco#21, 006/9#3]

| Kind | When | What happens |
| :-- | :-- | :-- |
| `replace` | the staged program differs | every step runs |
| `refresh-only` | the staged program is identical | no program rename; the follow-ups run with the same journal, phases and exit codes |
| skip (not a run) | `--only-newer`, an identical or older release, and no pending journal | nothing is staged or journaled; exit 3 |

A pending journal is always resumed and is never a skip.

**INST-63b. The kept backups belong to `replace`.** The kept names are `delphi.prev`, `delphi-ui.prev` and `.delphi-app.prev`. The receipt of the last `replace` refers to them, and nothing else writes them. [006/9~A7-5-v4-Commit-protoco#22]

**INST-63c. `refresh-only` has its own undo storage.** When it swaps the console or the app, the old item moves to `<name>.undo.<runid>` beside the target, and the journal records it. Before the journal is deleted, the run durably writes `refresh-receipt.json` beside `install-receipt.json`. That file holds the sha256 and size of the live console and app, its own run id, and the run id of the `replace` receipt it belongs to. A later `replace` receipt makes it obsolete. The undo storage is deleted after the journal. A `refresh-only` run never writes, renames or deletes `install-receipt.json` and never promotes a backup. [006/9~A7-5-v4-Commit-protoco#23, 006/9~A7-5-v4-Commit-protoco#24, 006/9~A7-5-v4-Commit-protoco#25]

**INST-63d. Leftover undo storage.** After a crash before cleanup it stays, and `doctor` lists it. The next run under the destination lock removes it only if no journal refers to it. [006/9~A7-5-v4-Commit-protoco#27]

### After the commit

**INST-64a. Follow-ups.** The console swap, the app swap, the workspace refresh and the plugin step run after the commit. Each publishes its own state in the journal: `pending`, `applied` or `failed`. A failed one leaves the journal and backups in place, and the run's state is `committed-incomplete`. [006/9~A7-5-v4-Commit-protoco#29]

**INST-64b. Swapping the console.** In a `replace`, copy the old console to a temporary file, fsync it, rename the copy to `delphi-ui.prev`, then rename the staged console into place. [006/9~A7-5-v4-Commit-protoco#6]

**INST-64c. Swapping the app.** In a `replace`, move `Delphi.app` aside to `.delphi-app.prev`, then move the staged copy to `Delphi.app`. The journal records both names and identities. After a crash between the two renames, recovery completes the second one. If the staged copy is missing, recovery puts the old app back and reports "app update not applied" with the repair. A `refresh-only` run uses its undo path and never touches `.delphi-app.prev`. [006/9~A7-5-v4-Commit-protoco#50, 006/9~A7-5-v4-Commit-protoco#51, 006/9~A7-5-v4-Commit-protoco#52, 006/9~A7-5-v4-Commit-protoco#53, 006/9~A7-5-v4-Commit-protoco#54]

**INST-64d. The receipt** (`replace` only). When every follow-up is applied, durably write `install-receipt.json`. It names each target's kept backup path and identity, and the program's in-flight path. Only then rename `delphi.prev.<runid>` over `delphi.prev`, fsync the directory, and delete the journal and staged files. A backup is never deleted before the new receipt is published and verified. If the receipt and the in-flight file both exist after a crash, recovery completes the rename when the file matches the receipt. [006/9~A7-5-v4-Commit-protoco#30, 006/9~A7-5-v4-Commit-protoco#31, 006/9~A7-5-v4-Commit-protoco#32, 006/9~A7-5-v4-Commit-protoco#33]

### Recovery

**INST-65a. Recovery decides by identity and only rolls forward.** [006/9~A7-5-v4-Commit-protoco#42]

| What it finds | What it does |
| :-- | :-- |
| `intent`, old program installed | discards the staged files and unused backups |
| `committed` or later | resumes the follow-ups |
| `rolling-back` | finishes the rollback |

**INST-65b. A resume never widens.** It uses the journal's flags, home and workspaces, not the current call's. The current call's flags can only narrow, for example by adding `--review`. They cannot ratify what the journal marked `--review`, and cannot add a workspace the journal does not name. [006/9~A7-5-v4-Commit-protoco#43, 006/9~A7-5-v4-Commit-protoco#44]

**INST-65c. Who may ratify on a resume.** The update's ratification runs only in a manual terminal `delphi update` whose journal does not carry `--review`. A resume started by the daemon, or by any caller other than the operator typing `delphi update`, leaves proposals pending. [006/9~A7-5-v4-Commit-protoco#45]

**INST-65d. Recovering a `refresh-only` run.** If `refresh-receipt.json` already names the run id, the run is complete: delete the journal, then the undo storage, and restore nothing. Otherwise restore each swapped item from its undo path with a no-replace rename. If the target is absent and the undo path exists, move it back. If the target equals the staged item, resume forward. The kept names are never touched. [006/9~A7-5-v4-Commit-protoco#26, 006/9~A7-5-v4-Commit-protoco#46, 006/9~A7-5-v4-Commit-protoco#47, 006/9~A7-5-v4-Commit-protoco#48]

### Rollback

**INST-65e. What it restores.** `delphi update --rollback` restores the program, console and app, `state.db.bak-<version>`, and the previous `base/` and `local/ratified/`. It always targets the receipt of the last `replace` and its kept backups; a `refresh-only` run never changes that target. [006/4#18, 006/9~A7-5-v4-Commit-protoco#28]

**INST-65f. How it runs.** It takes the locks and first recovers any pending `refresh-only` journal. It then reads the journal if present, else the receipt, and publishes the state `rolling-back` with progress per target. It restores in the reverse order of the commit, program last, and skips a target already at the old identity. It accepts a journal that shows a partial follow-up. Interrupted, it is resumed by rerunning `--rollback`; it goes on to the old version and never resumes the install. It ends with the state `rolled-back` and a published receipt. [006/9~A7-5-v4-Commit-protoco#34, 006/9~A7-5-v4-Commit-protoco#35, 006/9~A7-5-v4-Commit-protoco#36, 006/9~A7-5-v4-Commit-protoco#37, 006/9~A7-5-v4-Commit-protoco#40, 006/9~A7-5-v4-Commit-protoco#41, 006/9~A7-5-v4-Commit-protoco#49]

**INST-65g. When it refuses.** [006/4#18, 006/9~A7-5-v4-Commit-protoco#38, 006/9~A7-5-v4-Commit-protoco#39]

- The workspace schema is newer than the old program supports, including when `events.jsonl` has gained events in a newer schema since the update. It prints the repair.
- An installed file matches neither the new identity, the old identity nor a recorded refresh identity ("changed outside delphi").
- A backup's sha256 does not match the old identity.

## 11. Links and files managed by something else

**INST-66a. What `delphi update` does with a link.** If Homebrew owns the program, INST-47 applies: nothing is changed. For any other link at the install path, the update prints one line naming the real file, then replaces that file and not the link (decided, not built). `install.sh` still refuses a link unless INST-66b or INST-66c covers its target; the message names the step, says that nothing changed, and gives the repair. [006/9~A7-7-v4-Symlink-and-ma#2, 006/9~A7-6-v4-install-sh#8, review:g8-d29]

**INST-66b. Delphi's own file needs no consent.** If the link's target is the real file Delphi installed, as named by path and sha256 in the receipt, `update` replaces the target, not the link. The link that `connect` makes falls here, so the default path needs no step. [006/9~A7-7-v4-Symlink-and-ma#4, 006/9~A7-7-v4-Symlink-and-ma#5]

**INST-66c. Installs with no receipt.** The target counts as Delphi's own when it is the real path of the running program and the program's own update check accepts it. The update records the real path, the parent directory's device and inode, the target's device and inode, and its sha256 in the journal, and in the receipt on completion. Just before the rename it checks them again. A mismatch ends the run with no change and the named repair. This keeps existing linked installs updating with no step. [006/9~A7-7-v4-Symlink-and-ma#6, 006/9#3]

**INST-66d. No consent step.** A link the operator made needs no approval before `delphi update` follows it, and Delphi keeps no list of consented targets. [review:g8-d29]

**INST-66e. Detecting an outside change.** Before refusing, `update` takes the destination lock and loads the journal. The file is Delphi's own if its sha256 equals the old or new identity in a *valid* journal: one with a known schema, a run id, a destination bound to this target, and identities. Without one, the file must equal the receipt; with no receipt, INST-66c decides. Otherwise `update` refuses with "target changed outside delphi" and one repair command. [006/9~A7-7-v4-Symlink-and-ma#9, 006/9~A7-7-v4-Symlink-and-ma#10, 006/9~A7-7-v4-Symlink-and-ma#11]

**INST-66g. Where the other files go.** The console, backups and journal live beside the target when that is writable. If the target is elsewhere, they live in the Delphi data directory and the receipt records the path. [006/9~A7-7-v4-Symlink-and-ma#14]

## 12. Refreshing a workspace

The files a workspace gets from a release are its **pack**. Each complete copy is a **generation**.

**INST-67a. Readers never see a mixed pack.** A refresh builds the whole pack in a new directory, `<workspace home>/gen/<id>/`, with a manifest of each file's sha256, and fsyncs it. Only then does it switch the pointer file `<workspace home>/current` with an atomic rename and a directory fsync. The pointer names the new id and the previous id. [006/9~A7-8-v4-Workspace-refr#2, 006/9~A7-8-v4-Workspace-refr#3]

**INST-67b. How a reader takes a snapshot.** [006/9~A7-8-v4-Workspace-refr#4, 006/9~A7-8-v4-Workspace-refr#5, 006/9~A7-8-v4-Workspace-refr#6, 006/9~A7-8-v4-Workspace-refr#7]

1. Read the pointer, open `gen/<id>/.pin`, and take a shared lock without blocking.
2. Check that the pointer still names the same id, the directory exists, the opened `.pin` is the file at that path (same device and inode), and the manifest verifies.
3. If the lock or any check fails, close and retry at once, at most 5 times. Then return "workspace pack is changing, retry", and the host retries.

**INST-67c. Deleting old generations.** A generation is deleted only when it is not current, not previous and not pinned, and the run is complete. The sweeper takes an exclusive non-blocking lock on `.pin`, renames the directory to `gen/.dead-<id>`, deletes it, then releases the lock. Recovery always runs before a sweep. [006/9~A7-8-v4-Workspace-refr#8, 006/9~A7-8-v4-Workspace-refr#21, 006/9~A7-8-v4-Workspace-refr#22, 006/9~A7-8-v4-Workspace-refr#23]

**INST-67d. Projections.** Some hosts read files at fixed paths outside the generations. These copies are **projections**. They are updated after the pointer switch, one atomic rename each. A projection is removed only if its digest equals the one the old generation recorded. A file the operator edited is kept and listed. Hosts that read the fixed files can see a mixed set for the short time between the first and last rename; this is a stated limit, and `doctor` reports pending projections. [006/9~A7-8-v4-Workspace-refr#9, 006/9~A7-8-v4-Workspace-refr#10, 006/9~A7-8-v4-Workspace-refr#21]

**INST-67e. A concurrent edit is never lost.** The journal records each projection's path, old identity (or absent), new identity and state, and recovery decides by identity. Every projection write or removal, forward or abort, does this for a file expected at identity X: [006/9~A7-8-v4-Workspace-refr#12, 006/9~A7-8-v4-Workspace-refr#13, 006/9~A7-8-v4-Workspace-refr#14, 006/9~A7-8-v4-Workspace-refr#15, 006/9~A7-8-v4-Workspace-refr#16]

1. Journal `moving`, then rename the current file into `<workspace home>/aside/<run>/`.
2. Hash it. If it is X or absent, put the new content in place with a no-replace rename, or leave the name absent for a removal.
3. If it is anything else, it is an operator edit: put it back with a no-replace rename. If an editor has already saved a new file there, leave that file, do not place Delphi's content, and keep the aside copy.
4. Journal `done`.

**INST-67f. Aside copies are kept.** At completion every aside copy is hashed again. One that is not X was changed through a file an editor held open. One equal to X may be removed, then or on the next run, only while every writer is provably excluded until the removal. Delphi cannot prove that for an editor, so by default the copy stays. Two equal checks, or finding no holder, prove nothing. `doctor` lists each copy as "kept: not proven quiescent" with the one `mv` that restores it and the one `rm` that discards it, and never says "safe to remove" without proven exclusion. Every other copy stays until the operator restores or removes it. There is no Delphi command for this. [006/9~A7-8-v4-Workspace-refr#17, 006/9~A7-8-v4-Workspace-refr#18, 006/9~A7-8-v4-Workspace-refr#19, 006/9~A7-8-v4-Workspace-refr#20, 006/9#3]

**INST-67g. Abort.** Before the pointer switch there is nothing to restore; the new generation is an orphan. After it, an abort first restores the pointer to the previous id, so readers get the complete old snapshot at once, then restores the projections from the journal. The restored pointer's `previous` field is the id it held before the refresh, if that directory still exists, otherwise empty. Both steps can be resumed. [006/9~A7-8-v4-Workspace-refr#11]

**INST-67h. Recovery** reads the pointer and checks the named generation's manifest, falling back to the previous id if it does not verify. It completes pending projections, then sweeps. [006/9~A7-8-v4-Workspace-refr#23]

**INST-106. What the design states before this is built** (decided, not built). [review:g8-c37]

- How generations relate to today's folders, such as `base/` and `core/`.
- Which files hosts read directly, that is, the list of projections.
- Where the folders are that sections 10 to 13 use without giving a path, such as the Delphi data directory of INST-66g.
- What `--no-restart` leaves running.
- That a merge question nobody answers keeps the operator's copy (INST-55).

## 13. Locks

**INST-68a. One lock protocol.** A lock is an `flock` on a persistent file beside each shared target: program, console and app. The file holds the holder's pid, process start time, boot id and phase. Lock files are never deleted, and no message advises deleting one. [006/9~A7-9-v4-Locks#2, 006/9~A7-9-v4-Locks#17]

**INST-68b. Who holds what.** A process that takes more than one lock takes them in the order of this table. [006/9~A7-9-v4-Locks#4, 006/9~A7-9-v4-Locks#5, 006/9~A7-9-v4-Locks#6, 006/9~A7-9-v4-Locks#7, 006/9~A7-9-v4-Locks#9]

| Order | Lock | Taken by | Held for | Passed to the child |
| :-- | :-- | :-- | :-- | :-- |
| 1 | destination locks (program, console, app), in sorted path order | the top-level process (`update` or `self-install --commit`) | the whole run | yes, as open descriptors |
| 2 | home lock (`workspace-refresh`) | the workspace child only | the refresh; released before the child exits | no |
| 3 | `connections` lock | the host command itself (`connect --update`) | the host follow-up | no |

**INST-68c. No double locking.** No process takes a lock it already holds, and none waits on a lock its parent holds. The top-level process never takes `connections`; the host command is its only owner. A second acquisition is refused by a debug assertion and a test. [006/9~A7-9-v4-Locks#8, 006/9~A7-9-v4-Locks#9, 006/9~A7-9-v4-Locks#10]

**INST-68d. The child proves its parent.** The child checks that each inherited descriptor has the lock path's device and inode and that the holder record names the parent. It takes no destination lock. `--expect-release <sha256>` binds it to the release. [006/9~A7-9-v4-Locks#11]

**INST-68e. Recheck under the lock.** `--only-newer` is checked again under the lock, against the installed file, before any write. [006/9~A7-9-v4-Locks#14]

**INST-68f. Waiting.** While the holder is verified alive (pid and start time match), a waiter waits without limit and prints a progress line every 30 seconds. Only when the holder cannot be verified and the lock is still held does it stop, after 5 minutes of monotonic time, with "timed out waiting for the lock held by pid N (started T); nothing changed" and no diagnosis. Without this limit that case would hang. [006/9~A7-9-v4-Locks#15, 006/9~A7-9-v4-Locks#16, 006/9~A7-9-v4-Locks#17, 006/9~A7-9-v4-Locks#18]

## 14. The desktop app in the release

What the app is and how it pairs are in "The app's boundary, key and grants". This section covers only how it is built, shipped and replaced.

### Building it

**INST-69a. Built only in the release.** The release workflow builds `Delphi.app` for its two macOS targets. Neither pull request CI nor the dev channel builds it; the operator said "only on release". Linux archives are unchanged, and no Linux app has been made. [122/1#3, 122/1.1#2, 122/1.1#4, 122/2#2, 122/2#10]

**INST-69b. One archive.** The app travels in the same archive as the program, as `delphi-vX-<target>/Delphi.app/`, so exactly the same checks verify it and the program and app never come from different releases. The cost is about 15 MB more per macOS download, which is why a separate asset was not chosen. [122/1.2#2, 122/2#7, 122/5#3]

**INST-69c. Build steps**, on the macOS entries of the `build` job in `release.yml`: [122/2#3, 122/2#4, 122/2#5, 122/2#6, 122/2#7]

1. Set up Node at the version CI's console job pins (the app needs 22.12 or newer).
2. Run `npm ci --ignore-scripts`, so no install script runs, then `npm run check`.
3. In `app/src-tauri`, run `cargo test --locked` and `cargo clippy --locked --all-targets -- -D warnings`. The headless-Chrome diagram check and the smoke test of the built app stay local, because they need a browser and a display.
4. Build with the version stamped in, without editing `tauri.conf.json`: `npx tauri build --target <target> --bundles app --config '{"version":"<version>"}'`. The x86_64 build is cross-built on the arm64 runner.
5. Package with `COPYFILE_DISABLE=1`, so macOS's `tar` adds no `._` files. Check that the archive holds `Delphi.app/Contents/MacOS/delphi-app` and no symbolic link under `Delphi.app/`.

**INST-69d. The dry run builds it too**, so that a release is never the first build. A change to `.github/**` is a gate path and is its own pull request; see "Merging to main". [122/2#9, 122/2#11, 122/10.6#5]

**INST-69e. The app carries the program.** `Delphi.app/Contents/Resources/delphi` is a copy of the release's program for the same target. It is put in before the ad-hoc seal (`codesign --force --deep --sign -`, then `--verify --strict`), and the workflow checks that its `--version` equals the release's. `delphi update` replaces the whole bundle, so the copy always matches the app. [122/10.1#2, 122/10.1#5]

**INST-69f. When no `delphi` is installed**, the app still is not a dead end. It looks in its own bundle last. Its empty state says "Install the delphi command" and shows `"<path to the bundled delphi>" self-install` with a copy button, to paste in a terminal. The app itself copies nothing and writes nothing outside its own folder. [122/10.1#4, 122/10#2]

### Installing and updating it

**INST-70a. Where it goes.** The only paths written are `~/Applications/Delphi.app` and `~/Applications/.delphi-app.prev`, in the operator's own home, never a path the archive names. The files carry no group or other write bit, because `delphi app` requires an executable that only the operator or root can change. If the app is absent, install and update add it. [122/1#4, 122/1#5, 122/4#4, 122/5#4]

**INST-70b. The installer checks the bundle.** If the archive has the app, `install.sh` extracts it alone into its temporary folder. It refuses the app when anything under it is a symbolic link or is neither a regular file nor a folder, or when the inner executable is not a regular, runnable file. The program is already installed by then, and the installer says so. An older release has no app, and nothing more happens. [122/3#2, 122/3#3, 122/3#4]

**INST-70c. The updater checks the bundle.** `delphi update` reads only entries under `<top>/Delphi.app/`: regular files or folders, with paths made only of plain names, each file within the per-file limit, at most 2,000 entries, and holding `Contents/MacOS/delphi-app`. A link, a device or any other entry type refuses the whole update before anything changes. [122/4#2, 122/4#3]

**INST-70d. Placing it.** The bundle is first written whole under a temporary name in `~/Applications`, on the same volume so that the moves are renames. Folders and executable files are 0755, other files 0644. It is written and checked before the program and console are replaced, so a failure there leaves all three as they were. The swap then follows INST-64c. The kept copy's name has no `.app`, so macOS does not take it for an application. A running app keeps running, and its next start uses the new build. [122/4#5, 122/3#5]

**INST-70e. What is left alone.** Anything at `~/Applications/Delphi.app` that is not a real folder, such as Homebrew's link, is left as it is with a line saying so; the program and console are still updated. A release without the app leaves an installed app alone. [122/3#5, 122/4#4, 122/4#7]

**INST-70f. Rollback** puts `.delphi-app.prev` back when it exists, with the program and console. [122/4#6]

**INST-70g. Nothing starts the app.** Installing or updating never starts, pairs or grants it anything. `delphi app` at a terminal remains the only start. [122/3#8, 122/5#2, 122/1.1#6]

**INST-70h. Two copies.** If `/Applications/Delphi.app` also exists, install and update say that `delphi app` starts that one first, and how to remove it or set `DELPHI_APP`. [122/3#7, 122/4#8]

**INST-70i. The app's key** is kept in a file, so an updated build reads the key the previous build stored and no keychain prompt follows. [122/5#6]

**INST-71a. Skipping the app.** `--no-app` on the installer, or `DELPHI_NO_APP=1` for the installer or the updater, skips it once. [122/3#6, 122/4#4]

**INST-71b. A lasting opt-out.** `delphi app opt-out` writes `<home>/app/opt-out`, an empty file of mode 0600; `delphi app opt-in` removes it. While it exists, `install.sh` and `delphi update` leave the app alone and say so in one line. An installed app is not removed. [122/10.3#2]

### Homebrew, Apple signing and the disk image

**INST-72a. Homebrew.** On macOS the formula installs `Delphi.app` into its prefix when the archive has one. Its caveats give the line that links it where `delphi app` looks: `ln -sfn #{opt_prefix}/Delphi.app ~/Applications/Delphi.app`. That link follows `brew upgrade`. There is no cask. [122/2#8, 122/1.1#5]

**INST-72b. No Apple signing.** There is no Apple Developer ID, so the app has only its ad-hoc signature and is not notarized. Do not plan on that approach. The one-line installer is the smooth path, because files written by `curl` and by `delphi` carry no quarantine flag. A browser download does, and macOS stops it the first time. [122/1.1#3, 122/5#5, 122/10#2, 122/10.2#3]

**INST-104. The disk image is a fallback.** Each macOS target also publishes `Delphi-vX-<target>.dmg` with its own `.sha256` and the same attestation. It holds `Delphi.app`, a link `Applications` to `/Applications`, and `READ ME FIRST.txt`. The read-me and the guide say that macOS asks for Open Anyway in System Settings (Privacy & Security), and give the line that removes the flag: `xattr -dr com.apple.quarantine /Applications/Delphi.app`. The guide puts the one-line installer first. `install.sh` and `delphi update` never read the image. [122/10.2#2, 122/10.2#3, 122/10.2#4]

## 15. Setting up a workspace

**INST-73a. Bare `delphi` is the one command.** `delphi chat` is its explicit alias. It runs a preflight, then opens the desktop app when the app is installed, a display is there and this is a terminal, and otherwise `delphi chat`. See "First run, setup and capabilities" and "delphi chat and retiring the console". The preflight, in order: [006/3.5#3, review:g8-c59]

1. Resolve the workspace (INST-20).
2. If none registers the project, use the `default` workspace, creating it if needed, and print one line with the exact command that registers this folder. It never asks, and it writes nothing into the project. [review:g8-d44]
3. If the workspace has no endpoints, run the guided model setup.
4. If this install has not passed the doctor for this release, run it and offer its fixes.

A workspace made for a project takes the project directory's name, with `-2`, `-3` and so on if it is taken.

**INST-73b. A healthy install pays no cost.** The doctor result is remembered per workspace and release in `local/onboarded`. A new release or a changed settings file clears it, and it is never written while any check fails. It covers nothing else; see "First run, setup and capabilities". [006/3.5#7, review:g8-c60]

**INST-73c. Without a terminal**, with `--no-onboard`, or with `DELPHI_NO_ONBOARD`, the workspace is still created but nothing is asked. The scripted forms are `init --non-interactive` and `setup --yes`. [006/3.5#6]

**INST-74a. `delphi init [--non-interactive] [--workspace <name>] [--project <path>]`** creates the workspace home, seeds it from the program and registers one or more projects by path. It writes nothing into any project and needs no network. [006/2.2#9, 006/2.2#10]

**INST-74b. First ratification.** `init` writes `base/` and `base/manifest.lock` from the release, and `local/ratified.lock` and `local/ratified/` from `core-manifest.json`. Installing the release is what ratifies these files. From then on, anything that differs from those hashes needs ratification. [006/2.2#12, 006/2.1#2]

**INST-74c. Theme and model access.** `init` offers the built-in theme packs (Greek by default) and records the choice in `config.toml` `[theme]`. It configures endpoints and credential sources, which can also be done later with `delphi endpoints add` and `delphi auth login`. `--non-interactive` skips model access, and `doctor` then reports `warn: no endpoints configured`. See "Access, credentials and the tool bridge". [006/2.2#13, 006/2.2#14]

**INST-74d. Federation identity** (deferred). `init` does not make an Ed25519 identity key pair. [006/2.2#15, 006/1.1#7]

## 16. `delphi doctor`

**INST-75a. Fast, read-only and offline.** Each check reports `ok`, `warn` or `fail`; only `fail` makes the exit code `1`. A check that depends on something not present yet, such as a daemon or `state.db`, reports `skipped`. Plain `delphi doctor` probes no endpoint: it reads the stored probe results. `delphi endpoints test --probe`, or a fix the operator accepts, runs the probes. [006/5#2, 006/3.5#8, review:g8-f35]

**INST-75b. The checks.** [006/5#4, 006/5#5, 006/5#6, 006/5#7, 006/5#8, 006/5#9, 006/5#10, 006/5#11, 006/3.4#3, 122/10.4#2]

| Check | What it looks at |
| :-- | :-- |
| 1. Version match | Program and daemon versions over `$DELPHI_HOME/run/<workspace-hash>.sock`. With no daemon it reports `not running`, not a failure. |
| 2. Core manifest | `blake3` hashes of `base/`, unresolved `.upstream-*` files, and the release signature (INST-37). |
| 3. Taint audit | Every protected file (`context/heuristics.md`, `REVIEW.md`, `memory/agents/*/lessons.md`, manifests, skills, the theme) matches `ratified.lock` or has a provenance tier of L4 or higher. Anything else is `fail`. |
| 4. Rule caps | In `context/heuristics.md` and each `lessons.md`, every `### ` heading is one rule. Each rule has `T`, `D` and `F` lines totalling at most 350 characters. Each file has at most 25 rules, matching its `active_rules`, and at most 6,144 bytes. |
| 5. Pointers and links | Markdown links and `path#Lstart-Lend` pointers resolve; fenced code is excluded because it holds examples. Links to design records that are never seeded (`specs/`, `missions/`, and the source repository's `OVERVIEW.md` and `README.md`) are `skipped` in a workspace. Absolute home paths matching `/(Users|home)/[A-Za-z0-9._-]+/` are flagged. |
| 6. Search index | `state.db` WAL integrity and the FTS5 tables; `skipped` before the first daemon run. With an embedding model it also reports the model id, whether the vectors were made by it, and how many chunks have none (`warn` above zero; the fix is `delphi kb index`). The model may be compiled in, named by `DELPHI_EMBED_MODEL`, or at `$DELPHI_HOME/models/embed.dlphmdl`. No model, or `DELPHI_EMBED_MODEL=off`, reports `skipped`: search is lexical only. |
| 7. Model access | Each endpoint's authentication and features, from the stored probe results, and each subscription CLI installed and signed in. A missing or unreachable endpoint is `warn`, so a fresh offline install passes. `--require-providers` makes it `fail`. |
| 8. Hygiene | Orphaned worktree locks and stale `.git/worktrees/` entries, `0600` socket permissions, the clean-repo rule for every project, and live files against `ratified.lock`. Drift is reported as a pending proposal, not silently loaded. |
| `app` (macOS only) | Warnings only, never a failure: the app's path and whether it is a real folder, its version against the program's, a quarantine flag, an app in both places, the opt-out, and whether the program the app would find is the running one. No app and no opt-out is "not installed (optional)". The quarantine flag is read with `getxattr`; no process is started. |

**INST-75c. `delphi doctor --fix`** works at a terminal only; without one it refuses with exit `2`. It prints the report, lists the safe fixes and asks once for all of them, then reports again (decided, not built: today it asks before each fix). The reason is that a repeated question protects nothing. Ratification, sign-in, stored credentials and spending are not safe fixes in this sense: each keeps its own question. The remedies are: run the guided setup (no endpoints), sign in to Claude Code (installed but signed out), probe the endpoints (no results, or stale ones), and review a changed endpoint or access block with its diff. The last is Red tier, is never the default, and `--yes` does not imply it. [006/3.5#8, 006/6#13, review:g8-d14]

**INST-75d. No bulk ratification.** `--fix` never ratifies files in bulk. Changed or new protected files stay pending and are reviewed one at a time with `/ratify`, and the doctor says so. [006/3.5#8, 006/5#2]

**INST-75e. Linting a source repository.** `delphi lint --repo <path>` runs the file-level checks (schema and canonical roles, and checks 3 to 5) against a repository in the flat layout, such as Delphi's own. CI uses it. [006/5#3]

**INST-75f. Failed fetches are not lessons.** When the scout cannot fetch a source, that is counted in the weekly digest and is not recorded as a lesson. See "Reaching sources: connectors, triage and failed fetches". [006/0#4, review:g6-d27]

## 17. Release notes

These rules were approved in advance on a general instruction. The operator has not read the text. [036/9#2]

**INST-76a. One fragment per user-facing change.** A pull request that changes user-facing behaviour adds `changelog.d/<slug>.md` and does not edit `CHANGELOG.md`. When every pull request edited that one file they conflicted, and GitHub runs no CI on a conflicting pull request, so each conflict cost a hand merge or a refresh and a second CI run. Nothing checks that a fragment is present; that is review's job. [036/9.2#2, 036/9.1#2, 036/9.3#3]

**INST-76b. Fragment format.** [036/9.2#2, 036/9.3#4]

- The slug uses lowercase letters, digits, `-`, `_` and `.`. Name it after the spec and slice, so that two pull requests rarely pick the same name.
- The frontmatter is exactly one line: `section: <Added | Changed | Removed | Fixed | Security>`.
- The body is one or more Markdown list items and its first line starts with `- `. It has no heading, and no relative link, because the text moves to another folder and such a link cannot be right in both places.
- `changelog.d/README.md` is the one file there that is not a fragment.

**INST-76c. Checking.** `delphi release changelog` prints the next section under `## Unreleased` and changes nothing. `--check` only checks the fragments. `delphi lint --repo` fails a malformed fragment (check `changelog-fragment`), so it fails in the pull request that adds it and not at the release. [036/9.2#4]

**INST-76d. Folding them in.** In the version-bump pull request the release author runs `delphi release changelog --write <version> [--date <YYYY-MM-DD>]`. It builds `## <version> — <date>` with the subsections Added, Changed, Removed, Fixed and Security in that order, each only when it has entries, and entries in file-name order. It puts the section above the newest release in `CHANGELOG.md`, then deletes the fragments it used. The file is written whole and renamed into place before any fragment is deleted. The author then writes the release's summary by hand above the first subsection. [036/9.2#3, 036/9.3#2]

**INST-76e. When it writes nothing.** It refuses a version `CHANGELOG.md` already has. It writes nothing when any fragment is malformed, and nothing when there are no fragments; that section is then written by hand. [036/9.2#3]

**INST-76f. The workflow does not use it.** `release.yml` publishes the notes GitHub generates and never reads `CHANGELOG.md`. The repository keeps its own changelog because it carries per-spec summaries and stated limits that generated notes lose. Making the workflow refuse a tag while fragments remain would be a gate change for the operator. [036/9.3#2, 036/9.4#3]

**INST-107. A release step for flaky tests.** The agent preparing a release runs `dev/flaky_record.py` and gives each test that failed at random in two or more runs an owner. The operator does not have to do it. (decided, not built) [review:g5-d21]

## 18. Known limits and open questions

**INST-77a. Not built.** [036/7#6, 036/7#7, 076/8#4]

- Team and local seed files (`REVIEW.md`, `context/*`, `memory/*`) are seeded once and not refreshed by an update. A signed release could refresh the ones the operator has not touched, except `REVIEW.md`, which an update never rewrites (INST-26).
- A second signer (two of N), and an offline root that signs the list of release keys: the answer to a key stolen before it is revoked.
- An installer check based on the release signature. It needs an already trusted `delphi`, or a public key the installer carries, so that the download does not vouch for itself.

**INST-77b. Open.** [076/8#2, 122/9#3, 006/9#3]

- Which repository path, personal account or organization, is canonical. A repository has build records only where its plan supports them.
- How long an update waits for a running task, and the name of the flag that goes ahead at once (INST-58c).
- The app on Linux. When it is built, `delphi-app` would sit beside `delphi`, and `delphi app` would look there.
- To settle when section 10 is built: whether `verified:` lines can be printed without breaking programs that parse the "Installed" line (the assumption is that they come after it), and whether each host can disable a registration without deleting files.

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| A simulated major update leaves canary data in `memory/` and `missions/` byte for byte identical. [006/6#2] | INST-10 |
| (After v1) A local change to `authorized_skills` and an upstream change to another section merge with no conflict markers. [006/6#3] | INST-59a |
| One corrupted byte in the archive aborts the update before the installed program is touched. [006/6#4] | INST-54, INST-60a |
| An update with an idle daemon attached stops the old daemon before migration, and the next client reaches the new version. [006/6#6] | INST-58c, INST-59b |
| With networking off, `delphi init --non-interactive --project <repo>` creates `base/`, `base/manifest.lock`, `team/`, `local/ratified.lock`, `local/ratified/` and `config.toml`; `doctor` exits `0`; the project has no new, modified or untracked file. [006/6#7] | INST-2, INST-74a, INST-74b, INST-75a |
| Unratified edits to `team/REVIEW.md` and `core/agents/builder/AGENT.md` show as pending, and the daemon keeps loading the ratified copies. [006/6#8] | INST-24, INST-75b |
| `delphi lint --repo .` exits `0` on the Delphi repository. [006/6#9] | INST-75e |
| Two workspaces on one project: `delphi` asks for `--workspace`. One: it attaches. None: it uses `default`. [006/6#10, review:g8-d44] | INST-20 |
| Delphi's own repository passes check 8 as a project; adding `.delphi/` makes the check `fail`. [006/6#11] | INST-17 |
| In a fresh home, bare `delphi` creates `default`, in a repository or outside one. In an unregistered folder it asks nothing, prints one line with the command that registers the folder, and adds no file there. `--workspace <missing>` exits `2` and creates nothing. [006/6#12] | INST-21, INST-23, INST-73a |
| Doctor remedies come from findings; the safe ones are listed and asked about in one question, and ratification, sign-in, credentials and spending each keep their own; the access-block review is left out when setup is offered; changed protected files give only the `/ratify` hint; without a terminal `--fix` exits `2`. [006/6#13] | INST-75c, INST-75d |
| An update installs the console beside the program and keeps `delphi-ui.prev`; `--rollback` restores both; a release without it leaves the installed one. [006/6#14] | INST-5 |
| `--dev` installs the build whose name matches its version, keeps `.prev`, and does nothing when it is already installed. It refuses a `dev` release with no build for this machine or a non-dev version, and errors with `--version`. The stable channel skips prereleases. The stamped version builds with `cargo build --locked`, also for a commit starting with `0`. [006/6#15] | INST-49, INST-50 |
| An update ratifies the shipped `GOVERNANCE.md`. `--review`, `--check`, a customized `core/` file and an operator's `team/` file ratify nothing. `--rollback` ratifies the restored release. [006/6#16] | INST-26, INST-27, INST-28, INST-30, INST-31 |
| The signer and the program agree on the files. With a signed status an interactive start-time refresh ratifies release files once, leaves customized and operator-written files pending, and does nothing when unsigned, invalid or opted out. Changing one shipped file makes `delphi release` say invalid and `delphi update` refuse. [036/6#4] | INST-29, INST-33, INST-37 |
| Without a token a 404 gives the hint; the token goes only to GitHub's API and is dropped on a cross-host redirect; the asset API path is used; the repository names agree; a failed attestation does not fall through. [076/7#4] | INST-53, INST-54, INST-55c, INST-55d, INST-55e |
| One table-driven test per cell of the exit table. After the rename, neither command exits 1. The uncatchable-kill row checks the next run's message. [006/9~A7-3-v4-Exit-matrix-th#19, 006/9~A7-11-v2-Acceptance-cr#3] | INST-60b, INST-60c |
| A failure before the rename, or of the rename itself, leaves program, console and app byte-identical and removes the run's temporary files, or names one it cannot remove. [006/9~A7-11-v2-Acceptance-cr#4] | INST-60a |
| A crash at any point leaves the old program or the new one, never a mix. The next run decides by identity, and a crash after the rename is not undone. A backup whose hash does not match is never promoted. [006/9~A7-11-v2-Acceptance-cr#5, 006/9~A7-11-v2-Acceptance-cr#6, 006/9~A7-5-v4-Commit-protoco#70] | INST-62e, INST-64d, INST-65a |
| A test-only hook, `DELPHI_TEST_CRASH_AT=<point>`, stops the process at each named point of sections 10 and 12, before, between and after every rename and fsync and inside recovery. A normal run follows and the state is asserted. [006/9~A7-12-v2-Tests#2, 006/9~A7-5-v4-Commit-protoco#64, 006/9~A7-5-v4-Commit-protoco#69] | INST-65a, INST-67h |
| `install.sh` given a program with the wrong version exits 1 and installs nothing; upgrading from another version keeps `delphi.prev`. [006/9~A7-11-v2-Acceptance-cr#7, 006/9~A7-12-v2-Tests#7] | INST-56f |
| `SIGINT` and `SIGTERM` exit 130 and 143: before the commit nothing changed, after it `committed-incomplete` is printed. After `SIGKILL` the next run prints the state. [006/9~A7-11-v2-Acceptance-cr#8] | INST-56g, INST-60b, INST-60d |
| A recorder shows the call order write, file `fsync`, rename, directory `fsync` for the program, console, app, journal and workspace pointer. This proves order, not durability on hardware. [006/9~A7-11-v2-Acceptance-cr#9, 006/9~A7-12-v2-Tests#3] | INST-62a, INST-62d, INST-67a |
| The new program runs with the old console. [006/9~A7-5-v4-Commit-protoco#68] | INST-62b |
| A digest mismatch before unpacking writes no journal; a resume reads completed checks from the journal; one under different expectations is unchecked and says so. [006/9~A7-5-v4-Commit-protoco#75] | INST-62c |
| `--review` ratifies nothing, and a resume from another call does not ratify what the journal marked `--review`. [006/9~A7-5-v4-Commit-protoco#57, 006/9~A7-5-v4-Commit-protoco#58] | INST-30, INST-65b |
| A schema newer than the program is refused for update and for rollback. [006/9~A7-5-v4-Commit-protoco#59] | INST-62b, INST-65g |
| A failed follow-up, retried, ends in a receipt. A failed restore is reported as a state, never as "no change". [006/9~A7-5-v4-Commit-protoco#65, 006/9~A7-5-v4-Commit-protoco#56] | INST-61b, INST-64a, INST-64d |
| A rollback killed halfway resumes; one accepts a journal with one follow-up applied and one failed; one is refused when a file changed. [006/9~A7-5-v4-Commit-protoco#60, 006/9~A7-5-v4-Commit-protoco#61, 006/9~A7-5-v4-Commit-protoco#66] | INST-65f, INST-65g |
| An app swap killed between its renames is completed or restored. [006/9~A7-5-v4-Commit-protoco#67] | INST-64c |
| A `refresh-only` run with a failing app swap exits per the table and keeps the earlier receipt, `delphi.prev` and rollback target. A skip creates no journal. A pending journal with `--only-newer` is resumed. [006/9~A7-5-v4-Commit-protoco#71] | INST-63a, INST-63b, INST-63c |
| After a `replace` and then a `refresh-only`, complete or interrupted at each rename, `--rollback` returns program, console and app to the versions before the `replace`; the kept names are byte-identical throughout; an asset matching no recorded identity is refused. [006/9~A7-5-v4-Commit-protoco#63, 006/9~A7-5-v4-Commit-protoco#72, 006/9~A7-5-v4-Commit-protoco#73, 006/9~A7-5-v4-Commit-protoco#76] | INST-65d, INST-65e, INST-65g |
| A crash after `refresh-receipt.json` is published completes without restoring and leaves `install-receipt.json` unchanged. A crash before cleanup leaves undo storage that the next run removes. [006/9~A7-5-v4-Commit-protoco#62, 006/9~A7-5-v4-Commit-protoco#74] | INST-63c, INST-63d, INST-65d |
| A link to a Delphi-installed file updates with no step. Any other link is updated after one line that names the real file. A Homebrew program is left unchanged and the `brew upgrade` command is printed. A target changed outside Delphi, a replaced parent directory and a swap during the rename are refused. [006/9~A7-7-v4-Symlink-and-ma#17, 006/9~A7-7-v4-Symlink-and-ma#18, 006/9~A7-7-v4-Symlink-and-ma#20, 006/9~A7-7-v4-Symlink-and-ma#21, 006/9~A7-7-v4-Symlink-and-ma#22, 006/9~A7-12-v2-Tests#6] | INST-66a to INST-66e |
| Through a link, two upgrades in a row work, as do a retry or rollback after a failed follow-up and an upgrade after a rollback. A crash at any point leaves a state the next run accepts as Delphi's own. [006/9~A7-7-v4-Symlink-and-ma#19, 006/9~A7-11-v2-Acceptance-cr#10, 006/9~A7-11-v2-Acceptance-cr#31] | INST-66c, INST-66e |
| Interrupting a refresh during the build, after the manifest, before or at the pointer rename, after each projection write, during backup promotion, at each abort step, before the sweep or during recovery is followed by a normal run that ends consistent, with a usable previous generation. A reader loop verifies every snapshot it opens. [006/9~A7-11-v2-Acceptance-cr#11, 006/9~A7-11-v2-Acceptance-cr#12, 006/9~A7-11-v2-Acceptance-cr#13, 006/9~A7-11-v2-Acceptance-cr#14, 006/9~A7-11-v2-Acceptance-cr#15, 006/9~A7-11-v2-Acceptance-cr#16, 006/9~A7-11-v2-Acceptance-cr#17, 006/9~A7-11-v2-Acceptance-cr#18, 006/9~A7-11-v2-Acceptance-cr#19, 006/9~A7-11-v2-Acceptance-cr#20, 006/9~A7-8-v4-Workspace-refr#28, 006/9~A7-8-v4-Workspace-refr#30] | INST-67a, INST-67b, INST-67g, INST-67h |
| An abort after the switch restores the previous pointer. A pinned generation survives the sweep. The race between reader and sweeper is run in a loop. [006/9~A7-8-v4-Workspace-refr#32, 006/9~A7-8-v4-Workspace-refr#33, 006/9~A7-8-v4-Workspace-refr#34] | INST-67b, INST-67c, INST-67g |
| An operator save before the rename-aside, between it and the placement, or through a file held open is never lost, for a write and for a removal. An edited file is kept. [006/9~A7-8-v4-Workspace-refr#31, 006/9~A7-8-v4-Workspace-refr#37, 006/9~A7-8-v4-Workspace-refr#38, 006/9~A7-8-v4-Workspace-refr#39, 006/9~A7-12-v2-Tests#9] | INST-67d, INST-67e |
| An aside copy equal to X stays without proven exclusion, and `doctor` never calls it "safe to remove"; it is removed only while exclusion is held through the unlink. [006/9~A7-8-v4-Workspace-refr#40, 006/9~A7-8-v4-Workspace-refr#41, 006/9~A7-8-v4-Workspace-refr#42] | INST-67f |
| Two updates of one program from different homes serialize, and so do two app updaters. A shell install racing a daemon update writes nothing itself. `--only-newer` is rechecked under the lock. [006/9~A7-9-v4-Locks#20, 006/9~A7-9-v4-Locks#21, 006/9~A7-9-v4-Locks#22, 006/9~A7-11-v2-Acceptance-cr#22, 006/9~A7-11-v2-Acceptance-cr#23, 006/9~A7-11-v2-Acceptance-cr#24] | INST-56f, INST-68a, INST-68e |
| With a fake clock, a waiter on a verified live holder waits past 5 minutes; an unverifiable holder times out with the fixed message. No path removes a lock file. [006/9~A7-9-v4-Locks#24, 006/9~A7-9-v4-Locks#25, 006/9~A7-9-v4-Locks#26, 006/9~A7-11-v2-Acceptance-cr#25, 006/9~A7-11-v2-Acceptance-cr#26, 006/9~A7-12-v2-Tests#4] | INST-68a, INST-68f |
| `update --workspaces-only` completes as a child while the parent holds the destinations, and run at top level takes its own locks in order. Taking a held lock again fails. A program replaced while the child starts is refused by `--expect-release`. The plugin step runs correctly while another process holds `connections` or refreshes the home. [006/9~A7-9-v4-Locks#23, 006/9~A7-9-v4-Locks#27, 006/9~A7-9-v4-Locks#28, 006/9~A7-9-v4-Locks#30, 006/9~A7-11-v2-Acceptance-cr#27, 006/9~A7-11-v2-Acceptance-cr#32, 006/9~A7-12-v2-Tests#10] | INST-68b, INST-68c, INST-68d |
| Every failure the process survives and can write out prints the three-part contract. `SIGKILL`, power loss and a closed stderr are excluded. [006/9~A7-11-v2-Acceptance-cr#28] | INST-61b |
| An interactive operator meets no new prompt, flag or required command. A lock wait shows progress. [006/9~A7-11-v2-Acceptance-cr#29] | INST-61c, INST-68f |
| Old daemon with new program, new with old and new with new, each with exits 0, 1, 3 and 4, with and without a readable `Installed` line and `--status-exit`: the approved version is verified exactly, and a skip is never read as 4. [006/9~A7-11-v2-Acceptance-cr#30, 006/9~A7-12-v2-Tests#5] | INST-60b, INST-60e |
| Each macOS archive holds an app that runs on that architecture, with the release's version in `Info.plist`; Linux archives are unchanged; `ci.yml` and `dev.yml` build no app. A dry run of the workflow is unpacked and the app started once on arm64. [122/6#2, 122/6#3, 122/7#2] | INST-69a, INST-69c, INST-69d |
| `install.sh` leaves `~/Applications/Delphi.app`, `delphi app` finds it, and `--no-app` leaves none. It is run against a local mirror (`DELPHI_API`, `DELPHI_DOWNLOAD`, `DELPHI_INSECURE_TEST=1`). [122/6#4, 122/7#3] | INST-70a, INST-71a |
| `delphi update` replaces the app, keeps `.delphi-app.prev`, and `--rollback` restores it. An archive with a link, a `..` path or an odd entry changes nothing. One without the app, or `DELPHI_NO_APP=1`, leaves the installed app. [122/6#5] | INST-70c, INST-70e, INST-70f, INST-71a |
| A failure while writing the app leaves program, console and app as they were. [122/6#6] | INST-70d |
| The bundled program's `--version` equals the release's, and `codesign --verify --strict` passes. [122/10.5#2] | INST-69e |
| Each macOS target has a `.dmg` with checksum and attestation; mounted, it shows the app, the link and the read-me; the installer and updater do not use it. [122/10.5#3] | INST-104 |
| `self-install` installs atomically, refuses a link or a file that is not a `delphi`, works in an attended agent session, and is refused to an unattended agent. [122/10.5#4, review:g8-d15] | INST-57a, INST-57b |
| With the opt-out present, install and update leave the app and say why; `opt-in` undoes it. [122/10.5#5] | INST-71b |
| `doctor` on macOS prints the `app` check, never fails on it, and starts no process for the quarantine check. [122/10.5#6] | INST-75b |
| With no installed `delphi`, the app's empty state names the bundled `self-install` command. [122/10.5#7] | INST-69f |
| Unit tests cover fragment parsing, section order, folding, and refusing a repeat version or a bad fragment without writing. Lint fails a malformed fragment and passes the README. The repository's own fragments are well formed. [036/9.4#4] | INST-76b, INST-76c, INST-76d, INST-76e |
| After a signed upgrade, `delphi run` with no terminal ratifies nothing, runs on the approved files and prints the line that names `delphi update`. [review:g8-d02] | INST-29 |
| An unsigned tagged release is refused; `--allow-unsigned` installs it; a source build and a dev build are not refused. [review:g8-d03] | INST-39 |
| Naming an older version replaces the program and refreshes the workspace files with no second flag; a lower version nobody named is refused. [review:g8-d14] | INST-32, INST-54 |
| With a task running, the update prints progress and asks nothing. When the time is up, or the task waits for an answer, the rest is finished, the busy workspace is unchanged and the completing command is printed. The flag goes ahead at once. [review:g8-d30] | INST-58c |
| On an install made from a fork, a plain update prints the line about the switch, with the rollback command, before it changes anything. [review:g8-d31] | INST-56d |
| `install.sh` never runs the download to ask who made it. [review:g8-c29] | INST-54 |
| An edited `team/REVIEW.md` is neither ratified nor rewritten by an update. [review:g8-c32] | INST-26 |
| An update started by the app leaves changed release files pending. [review:g8-c34] | INST-28, INST-65c |
