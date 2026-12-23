---
id: rewrite-plugins-and-connect
title: "The plugin, the launch path and delphi connect"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, hosts]
---

# The plugin, the launch path and delphi connect

Delphi runs inside other tools: Claude Code, Copilot CLI, Codex, Gemini CLI and Antigravity. This chapter calls each of them a **host**. A host reaches Delphi by starting its MCP server, `delphi mcp`. This chapter says how a host learns to do that, how the setup is kept current, and how it is taken away again. The reader is an operator who sets up a host, or a builder who works on that setup.

The parts fit together like this:

- **The plugin** is a small set of generated files that declares the MCP server and carries the text that tells the host when to consult Delphi. It holds no program.
- **The marketplace** is a manifest at the root of the Delphi repository. A host that supports plugins installs the plugin from it. Claude Code, Copilot CLI and Codex do. They are called **marketplace hosts** here.
- **The `stable` channel** is the branch that the marketplace is followed on. It moves once per release.
- **The launch path**, `~/.local/bin/delphi`, is the one path that every plugin runs.
- **The status check** (`delphi mcp --check`, `delphi doctor`) reads the host's files and says whether the plugin is there and current.
- **`delphi connect`** runs the host's own install, update or removal commands, after the operator has read a plan and confirmed it.
- **`delphi update`** updates the program, then names every host that was left behind.

For Codex (when connected by `delphi connect codex`), Gemini CLI and Antigravity, Delphi writes its own files into the host's folder. They are called **file hosts** here. Codex can be set up either way. What those files are, and how each host differs, is in "What differs by host".

Other terms:

| Term | Meaning |
| :-- | :-- |
| release version | `[package].version` in `crates/delphi/Cargo.toml` |
| connection record | what `connect` wrote after a verified success, in `$DELPHI_HOME/operator/connections.json` |
| plugin manifest | the host's own manifest file inside the plugin tree, which makes the host load it |
| delivery manifest | Delphi's list of the files it delivered to a host, with a hash for each |
| payload | the plugin files that a release ships for a host |

## Principles

- **PLUG-1. Host-native first.** Use each host's own install and marketplace mechanism. [071/2#3]
- **PLUG-2. The operator acts; Delphi never installs itself.** Nothing installs a plugin at `delphi` start-up, in the daemon or in the MCP server. The status checks only read. The plugin's fixed hook commands do run for an operator who installed the plugin, unless they turn them off (see "Role packs, worker files and session hooks"). [071/2#4, 071/2#5]
- **PLUG-3. Fail closed, and say so.** Where a state cannot be verified, the answer is `unknown` or `unverified`, never `ok`. [071/2#6]

  Note: the last word stands for any "all is well" answer; the check's own word for success is `configured` (PLUG-33).
- **PLUG-4. Installing grants nothing.** A marketplace entry, plugin or config only makes the existing MCP server reachable. It adds no tool, write path, network port, token or authentication, and does not change what a host may do. The documentation says that "installed" never means "approved": the operator's approvals are unchanged. [071/1.1#2, 071/4#8, 071/9#2]
- **PLUG-5. What a plugin carries is advice.** A plugin, skill or instructions file is data that a host loads. It cannot raise Delphi's trust, and what Delphi returns to the host stays advice. [071/1.1#2, 071/9#3]
- **PLUG-6. The MCP server is untouched by all of this.** The marketplace, the plugin and the checks add no MCP tool and leave `tools/list` unchanged. [071/1.1#5, 071/9#4, 071/14#6]

## The plugin and the marketplace

### Files

- **PLUG-7. One repository, one folder.** Plugin and marketplace files live in the Delphi repository under `ecosystem/`, plus the one file a marketplace host requires at the repository root. One repository keeps plugin, program, spec and tests in one pull request and one version, which is why there is no separate marketplace repository. [071/3#2, 071/3#4, 071/1.2#2, 071/12#6]

| Path | What it is |
| :-- | :-- |
| `.claude-plugin/marketplace.json` | the root marketplace manifest. The root folder exists only to hold it, because hosts read a marketplace manifest from the root of `owner/repo` |
| `ecosystem/README.md` | what is here, how to install, and the "generated: do not edit" rule |
| `ecosystem/claude-code/delphi/` | the plugin: `.claude-plugin/plugin.json`, `.mcp.json`, `skills/delphi/SKILL.md` and the hook declarations |
| `ecosystem/agy/delphi/` | the Antigravity plugin, with its logo `assets/logo.svg`. Its files are listed in "What differs by host" [review:g3-f07] |

- **PLUG-8.** Claude Code, Copilot CLI and Codex all read the same root manifest and install the same `ecosystem/claude-code/delphi` plugin unchanged. So there is no `ecosystem/copilot/` or `ecosystem/codex/`. [071/3#3, 071/14#10]
- **PLUG-9.** No directory is created for another host until its format has been proven on that host. The proof is a recorded transcript plus a fixture config, for a named CLI version. Gemini CLI does not accept the Claude Code directory; it needs its own `gemini-extension.json`. [071/3#8, 071/13#2, 071/14#10]
- **PLUG-10.** Each host directory is self-contained: a host that installs from a path or a git subdirectory needs nothing outside it. [071/3#5]
- **PLUG-11. No program in the plugin.** `ecosystem/` holds JSON and Markdown only, plus the Antigravity plugin's SVG logo. No binary, downloader, launcher script, wrapper or other executable is generated or shipped, and a plugin never downloads or runs a fetched binary. The program is installed by `install.sh` or Homebrew. A launcher script was considered and rejected. [071/1.1#6, 071/3#7, 071/5.2#5, 071/9#5, 071/12#8, 071/10#13, 074/1.1#2, 074/10.1#5]
- **PLUG-12.** The marketplace lists Delphi's own plugin only. Delphi hosts no public registry and accepts no third-party plugins there. Submitting to a vendor's public directory is out of scope for now. [071/1.1#3, 071/1.1#4]

### Contents

- **PLUG-13.** The plugin carries the MCP declaration (`delphi mcp`) and the instruction text that tells the host *when* to consult Delphi: the `delphi` skill in Claude Code, and an equivalent instructions file for other hosts. It uses role IDs only, never theme names. [071/5.1#2, 071/8#6]

  The other skills, worker files and hooks that it carries are in "Role packs, worker files and session hooks".
- **PLUG-14.** Each generated skill states the release it was generated for. MCP `initialize` returns the program's version as `serverInfo.version`. A host user therefore sees both. [071/5.4#6]
- **PLUG-15. The marketplace manifest.** The entry's `name` equals the `name` in `plugin.json`. Its `source` is relative to the repository root and contains no `..`; otherwise validation fails. [071/4#2, 071/4#3, 071/4#4]

| Field | Value |
| :-- | :-- |
| `name` | `delphi` |
| `description` | `Delphi for host agents: roles, project knowledge, Councils and memory over MCP` |
| `owner.name` | `jessevondoom` (a fork's own build changes it, PLUG-73) |
| `plugins[0].name` | `delphi` |
| `plugins[0].source` | `./ecosystem/claude-code/delphi` |
| `plugins[0].description` | `Delphi's roles, skills, project specs and memory, over MCP` |
| `plugins[0].version` | the release version |

The installed plugin is therefore named `delphi@delphi`: plugin `delphi` from marketplace `delphi`.

### Generated, never edited by hand

- **PLUG-16. One source of truth.** The files under `ecosystem/` and the root manifest are generated by `crates/delphi-engine/src/mcp_hosts.rs`, the same code that `--print-config` and `delphi plugin export` use, so they cannot disagree. They are checked in and never edited by hand. [071/2#2, 071/1#8]
- **PLUG-17. One version.** The plugin version, the marketplace entry's version and the release version must match; a mismatch fails the gate. The CLI passes the release version into the generator, and `mcp_hosts.rs` never hard-codes one. [071/2#6, 071/8#4]
- **PLUG-18.** Every generated file says that it was generated by `delphi docs ecosystem` and must not be edited, where its format allows comments. Where it does not, `ecosystem/README.md` says so. [071/8#3]

| Command | What it does |
| :-- | :-- |
| `delphi docs ecosystem --repo <repo> --check` | compares the generated tree and `<repo>/.claude-plugin/marketplace.json` with the checkout; writes nothing; exits non-zero on drift |
| `delphi docs ecosystem --repo <repo> --write` | regenerates exactly those paths |
| `delphi plugin export --host <h> --out <dir>` | writes one host's plugin files to a directory |

- **PLUG-19.** The commands behave as in the table. [071/8#2]
- **PLUG-20. Gates.** `cargo test -p delphi --test docs` is a required CI check. It fails when the files differ from the generated output or the versions differ. It validates both manifests against the vendors' required fields (`name`, `owner`, `plugins[].name`, `plugins[].source`). CI also runs `claude plugin validate` when the `claude` CLI is available; when it is absent, the step is skipped, not faked. [071/8#4, 071/8#5]

### The release channel

- **PLUG-21.** Hosts follow a branch named `stable` in `jessevondoom/delphi`, which points at the commit of the latest release tag. Only the release workflow moves it, by a fast-forward push after the release is published. `main` moves between releases and is not what a host follows. [074/10.4#2]
- **PLUG-22. Why a branch.** The operator decided that hosts get features and fixes at each release, not at every commit, with no version or commit pinned. A host cannot follow "the latest tag", so a branch that moves once per release is what makes the decision true. Host-side updates and automatic updates are permitted. [071/4#7, 071/12#10, 071/13#4, 074/10.4#3]
- **PLUG-23. The accepted weakness, named.** `stable` is a mutable ref. Whoever can move it, or re-point a release tag, changes the skill text that steers the host's model at the next update. The red-team's dissent against mutable refs is on record. These mitigations are required: [071/4#7, 071/4#9, 071/9#5, 071/8#7, 074/10.4#3]
  - release tags and `stable` are protected against force-pushes and deletion;
  - `CODEOWNERS` requires release-owner review of `.claude-plugin/`, `ecosystem/` and `crates/delphi-engine/src/mcp_hosts.rs`, and the branch is protected, because the skill text steers the host's model;
  - the required CI checks pass before a merge;
  - the release workflow regenerates `ecosystem/` and fails if the tree is dirty, and the release signature or manifest covers the root manifest, `ecosystem/**` and the generator;
  - the plugin carries no executable (PLUG-11).
- **PLUG-24.** If the workflow stops moving `stable`, hosts stop updating. [074/10.4#5]
- **PLUG-25.** Every printed install command names the channel. In Codex the branch is a separate argument, `--ref stable`, not `#stable`, and all printed text uses that one form. [074/10.4#4, 074/10.5#6, review:g3-f09]

| Host | Install by hand | Remove by hand |
| :-- | :-- | :-- |
| Claude Code | `claude plugin marketplace add jessevondoom/delphi#stable`, then `claude plugin install delphi@delphi` | `claude plugin uninstall delphi@delphi`, then `claude plugin marketplace remove delphi` |
| Copilot CLI | `copilot plugin marketplace add jessevondoom/delphi#stable`, then `copilot plugin install delphi@delphi` | see the guide |
| Codex | `codex plugin marketplace add jessevondoom/delphi --ref stable`, then `codex plugin add delphi@delphi` | see the guide |

- **PLUG-26.** The table's commands come from one place in `mcp_hosts.rs`, so that docs, help and output cannot disagree. The guide gives each host's documented one-line removal. It also says that Delphi can be turned off without removing it, with `[mcp] enabled = false` or `/mcp off`. [071/4#5, 071/5.4#3, 071/5.4#7, 071/14#10]

## The launch path

- **PLUG-27. One path.** A plugin launches `~/.local/bin/delphi`. The plugin's `.mcp.json` command is `${HOME}/.local/bin/delphi`, which the host expands without a shell. Each hook command is `"$HOME/.local/bin/delphi" mcp --hook <event> --host claude-code`, which the host's shell expands. One generator writes both, so they cannot disagree. The reason: a host started outside the operator's shell, such as from the desktop or as a service, may not have a `PATH` that finds a bare `delphi`. [074/10.1#2, 074/1#3, 074/10#3, 071/5.2#4]
- **PLUG-28. What is at that path.** [074/10.1#3, 074/2#3]

| Install | What `~/.local/bin/delphi` is |
| :-- | :-- |
| default `install.sh` | the program itself |
| custom directory | a symlink to `$DELPHI_INSTALL_DIR/delphi` |
| Homebrew | a symlink to `/opt/homebrew/bin/delphi` or `/usr/local/bin/delphi` |

  The link never points at a versioned Cellar path or a build tree. The installer writes to `$DELPHI_INSTALL_DIR/delphi` (default `~/.local/bin/delphi`), `delphi update` replaces that same file in place, and Homebrew's `bin/delphi` link stays the same across upgrades. Placement itself is in "Releases, install and update".
- **PLUG-29. Who makes the link.** Only `delphi connect <host>` and `delphi connect <host> --update`, as a line of the plan that the operator confirms, or the operator by hand with the command that `--check` prints. Nothing makes it at start-up, in `delphi update`, in the MCP server or in the daemon. An existing file or link there is never replaced. [074/10.1#3, 074/10.2#10]
- **PLUG-30. What the plan says about the link.** It says where the target came from: a standard install location, or the directory that `DELPHI_INSTALL_DIR` names in that shell, since an environment variable can choose it. It shows a caution when a component of the resolved path is owned by another user or writable by group or others. That is a caution and not a refusal, because the alternative is the same `ln -s` by hand with no plan and no audit. [074/10.1#3]
- **PLUG-31. The link stays.** It is not part of the connection record and `--remove` leaves it, because every host's plugin runs it. The plans say so. A step that fails after the link was made says that the link stays. Making the link, or failing to, is an audit event. [074/10.1#3]
- **PLUG-32. `launchable`.** `delphi mcp --check`, `delphi connect --status` and `delphi doctor` report whether the plugin can start Delphi, from filesystem facts only. They never run the program or consult a `PATH`. [074/10.1#4, 071/5.2#3]
  - `yes`: the path resolves to a regular executable file. A symlink is resolved and the resolved file is judged, which the Homebrew link needs. The line says whether that file is this program or a different `delphi`. It adds a caution when a component of the resolved path is owned by another user or writable by group or others.
  - `no`: anything else, with the reason and the cure.

### Limits of the launch path

- **PLUG-33.** Installed and launchable are separate states and are shown separately. [074/2#6, 071/7#3]
- **PLUG-34.** A Homebrew or custom-directory install whose plugin was installed with the host's own commands reads `launchable: no` until the link exists. If such an install receives a newer plugin by a host update, it stops launching Delphi until the link exists. `delphi update`, `doctor` and `--check` say so and print the cure, but the host itself fails quietly. This was accepted in exchange for a plugin that does not depend on `PATH`. The README records that no person has run the Homebrew install. [074/10.1#6, 074/10.7#16]
- **PLUG-35.** Codex has not been shown to expand `${HOME}` in a plugin's command. The hint for the Codex marketplace plugin says so and points at `delphi connect codex`, which writes an absolute path. [074/10.1#6, 074/10.5#6]

### Configuration placed by hand

- **PLUG-36.** `delphi mcp --print-config <host>` prints a snippet to paste, which runs a bare `delphi`. With `--absolute` it writes this program's own absolute path. `--absolute` refuses a path under `target/`, a versioned Cellar path, a relative path and an unset `HOME`. [071/10#4, 071/14#8, 074/2#4, 074/10.1#2]
- **PLUG-37.** The output ends with the host's documented install command for a host whose install is proven. For any other host it is the snippet only, labelled as such. [071/5.4#3, 071/14#8]
- **PLUG-38.** `--print-config`, the fix hints and the next-step hint print text for the operator to copy. They write no host file, run no host CLI and use no network. [071/5.4#2]
- **PLUG-39.** `install.sh` and `delphi init` end with fixed text: "Use Delphi from another tool: `delphi mcp --print-config <host>`", with the list of hosts. It detects nothing, reads no host file and changes no behaviour. [071/5.4#5, 071/14#9]

## Checking the setup

The status check answers one question: is the Delphi plugin in this host, enabled, and of this release? `delphi mcp --check <host>` prints it for one host, and `delphi doctor` includes it.

- **PLUG-40. States.** [071/7#3, 071/14#4]

| State | Meaning | What is printed |
| :-- | :-- | :-- |
| `configured` | the expected enabled plugin entry and version were read. It does not say that the program can be launched | |
| `missing` | the plugin is not set up | the install command |
| `stale` | the plugin is older than this program | the update command |
| `incompatible` | the plugin is newer than this program supports, so it could name tools that the program lacks | how to update the older of the two |
| `unknown` | the files are absent, unrecognised, or of another path, schema or version | |
| `unverified` | no check exists for this host | |

- **PLUG-41.** `--check` exits non-zero on anything but `configured`. `launchable` does not change that exit code. `delphi run` exit codes are unaffected. The check prints the command, not the snippet. [071/7#3, 074/10.1#4]
- **PLUG-42.** `doctor` and `--check` print the one command that cures `missing`, `stale` or `incompatible`. For `stale`, `--status` and `--check` also name `delphi connect <host> --update`, for a host that has an update command (PLUG-81). [071/5.4#4, 071/14#5, 074/10.3#2]
- **PLUG-43. Offline and read-only.** The check runs no program and uses no network. Only the host's own install and update commands do. It never infers a marketplace install from a project's `.mcp.json`. [071/7#2]
- **PLUG-44. Safe reads.** The check reads a fixed list of paths for each host. It opens each without following symlinks and accepts only a regular file, owned by the user, of at most 1 MiB, with bounded parsing. It inspects only the one expected entry. It never prints argument, environment, parse-error or unknown-field values, so a token in a hostile file cannot be echoed. A corrupt or malicious host file is never executed. [071/7#4, 071/9#6, 071/14#5]
- **PLUG-45. What is read.** [071/13#7, 071/14#10, 074/12.1#3, 074/12.1#6]

| Host | Files and fields |
| :-- | :-- |
| Claude Code | `~/.claude/plugins/installed_plugins.json` (schema `version: 2`, entry `delphi@delphi`) and `~/.claude/settings.json` `enabledPlugins["delphi@delphi"]`. A project-scope install is not checked and reads `unknown` |
| Copilot CLI | `~/.copilot/settings.json` `enabledPlugins`; the release from `~/.copilot/installed-plugins/delphi/delphi/.claude-plugin/plugin.json` (`version`) |
| Codex | `config.toml` `[plugins."delphi@delphi"] enabled`, and the release from the folder name under `plugins/cache/delphi/delphi/`, both in `$CODEX_HOME` when it is set to an absolute path, else `~/.codex` |

- **PLUG-46. Copilot's release.** The copied `plugin.json` is compared as Claude Code's is. An absent or unreadable file reads `configured`, with a note that no release was compared. A live run on Copilot CLI 1.0.123 showed `copilot plugin update delphi@delphi` rewriting that file across two releases, so an updated Copilot does not stay stale. The update question of PLUG-101 relies on the same proof. [074/12.1#6, 074/12.6#11, review:g3-f06]
- **PLUG-47. Codex, set up by `connect`.** When there is no marketplace plugin but Delphi's server entry or instruction block is found, Codex is judged by those: a block for another release is `stale`, cured by `delphi connect codex`. When both installs are present, both are reported, each with its own cure. [074/12.1#4]
- **PLUG-48. Gemini CLI** is judged by the release in `gemini-extension.json`. The line says that the extension is unverified on a live host, and names `delphi connect gemini`. Gemini CLI's own `gemini extensions update` does not apply, because the extension was not installed from a git source. [074/12.1#5]
- **PLUG-49. Antigravity** is also `stale` when its `adapter.json` has a different hash from this program's. The cure is `delphi connect agy`, the only update path, because Antigravity has no plugin update command and its remote marketplace install is unproven. [074/12.1#7]
- **PLUG-50. The launch-path line.** `--check` and `doctor` also say whether a `delphi` exists in the stable locations (`$DELPHI_INSTALL_DIR`, `~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`) and whether each one is this program, by the same device and inode or the same canonical path. It never claims what a host's own `PATH` contains. [074/2#5]

## Connecting a host

`delphi connect <host>` runs the host's own commands for the operator. It is a Red action: it writes another program's configuration and fetches, from the network, skill text that steers the host's model. The rules below are its controls. [074/3#20]

This section covers the hosts that install the plugin from the marketplace, Claude Code and Copilot CLI. `delphi connect codex`, `gemini` and `agy` write Delphi's own files; see "What differs by host".

- **PLUG-51. Fixed commands.** [074/3#2, 074/3#4, 074/10.4#4, 074/10.7#8, 071/14#10]

| Host | Commands, in order | Expected writes | Template |
| :-- | :-- | :-- | :-- |
| `claude-code` | `claude plugin marketplace add jessevondoom/delphi#stable`; `claude plugin install delphi@delphi` | `~/.claude/plugins/*`, `~/.claude/settings.json` | `claude-v3` |
| `copilot` | `copilot plugin marketplace add jessevondoom/delphi#stable`; `copilot plugin install delphi@delphi` | the plugin state under `~/.copilot/` | `copilot-v3` |

  A new or changed row needs a recorded proof against the real host, and a short Council re-review of the table. [074/4#7]

### Where it may run

- **PLUG-52.** `connect` runs at the operator's terminal. It also runs in a host session that the operator is driving, when the operator asks that session to connect or update Delphi: the session shows the change first and then makes it, and the host's own permission prompt applies. The reason is that the same session could run the host's own plugin command, or edit the same files, under its normal permissions. (decided, not built) Until that is built, `connect` needs a terminal on both stdin and stdout and refuses inside any agent session. [074/3#6, 074/1.1#5, review:g3-d05]

  It always refuses from the daemon and the seats the daemon runs, from the MCP server and Delphi's other tools, in an unattended run, and when the process was entered as `mcp` or `__core`. No environment variable can enable it. A plugin source other than the default needs the operator's typed phrase (PLUG-55). The session route covers connecting and updating, not removal. The app has its own route: the operator's click on one shown plan (decided, not built). [074/3#6, 074/1.1#5, review:g3-d05, review:g7-d01]
- **PLUG-53. The refusal is structural, not a flag.** The code that runs the host lives in the `delphi` binary crate, which the engine, MCP server and daemon crates do not depend on. Its run function takes a `ConsentProof`, a value with a private constructor that only the operator's confirmation can make. Today that is the `/dev/tty` confirmation alone. This is a **broker boundary**: no Delphi tool, MCP call or daemon path can run `connect` of its own accord. The one thing the daemon will pass on is the operator's consent from the app, which is tied to one plan and works once. `connect` accepts that consent from the daemon only, and there is no public command-line option that skips the question (decided, not built). [074/3#6, 074/3#21, 074/8#8, review:g3-d05, review:g7-d01]
- **PLUG-54.** `--dry-run` prints the plan and runs nothing. `--status <host>` is read-only and needs no terminal. It prints the status check, `launchable`, the launch-path line, a `source:` line, a `channel:` line and the next action. [074/3#7, 074/3#19, 074/10.1#4, 074/10.4#4, 074/11#10]
  - `source:` shows the repository that the host's `delphi` marketplace names, against the one expected.
  - `channel:` shows `stable`, or that the marketplace follows the default branch and how to switch. To switch, remove and connect again: the host has no command that changes a marketplace's ref in place.

### The plan and the confirmation

- **PLUG-55. The confirmation.** Delphi shows the plan and then asks one `[Y/n]`, the same for every host and for adding, updating and removing. At a terminal the prompt is read from and written to `/dev/tty`. (decided, not built) Until that is built, Claude Code and Copilot CLI need the exact phrase below for every plan. [074/3#7, review:g3-d04]

  An exact phrase is kept only for a plugin source other than the default: `CONNECT <host> <plan-hash>`, `UPDATE <host> <plan-hash>` or `REMOVE <host> <plan-hash>`. The reason is that another source loads other people's instructions into the host. The hash covers the whole plan, so a bare `yes` or the phrase of another plan does not pass. Pasting is allowed, because a terminal cannot tell typing from paste. [074/3#7, review:g3-d04, review:g3-f32]
- **PLUG-56. What the confirmation is for.** It prevents an accidental or stale-plan run, and records intent. It is not a defence against a process with the operator's own reach: a host agent can open `/dev/tty` and answer as the operator does. [074/3#7, 074/3#21]
- **PLUG-57. What the plan shows:** [074/3#8, 074/10.1#3, 074/10.2#4]
  - the host CLI's listed and resolved absolute paths, owner, permissions and SHA-256;
  - every argv element, escaped;
  - the working directory, a fixed private one, and the environment policy;
  - the marketplace source and what is known about what it resolves to;
  - the expected writes, and the network destinations as far as the host documents them;
  - the link line of PLUG-30;
  - the state found before the run;
  - what removal does, and what happens on failure, including that nothing is rolled back.
- **PLUG-58.** Every dynamic field is shown with its control characters escaped. [074/3#7]
- **PLUG-59. The plan states only what is known.** It says that the host fetches the marketplace at connect time and tracks it afterwards. It does not claim a commit, because it cannot know one. It says that the host's version was not probed, and names the version on which each set of commands was proven: the update commands carry their own. [074/3#9, 074/3#12, 074/10.7#8]

### Running the host's program

- **PLUG-60. No shell, fixed argv, nothing run before consent.** Every argv element except the source (PLUG-69) is a constant: nothing comes from the operator, an agent, the environment or a repository file. Delphi does not run `<host> --version` first, because that would run a program that the operator has not consented to. An unrecorded host version is therefore never a reason to refuse; the check after the run decides success. [074/3#9, 074/11#5]
- **PLUG-61. Finding the program.** The host CLI is looked for first in a fixed list of directories, in order: `~/.local/bin`, `~/.claude/local` (for Claude Code only), `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin`. When it is in none of them, Delphi looks on the operator's `PATH`, so that installs through nvm, mise or a custom folder work. The plan shows the resolved path. The reason is parity with the host: the operator already runs this program daily. (the `PATH` step is decided, not built; until then such a host is refused) A host found nowhere is refused, with the manual commands. [074/3#10, review:g3-d07, review:g3-f08]
- **PLUG-62. Which path is safe.** A symlink that the host's own installer made is resolved, and the plan shows both paths. Then every component of the resolved path must be a non-symlink, owned by the user or by root, and not writable by everyone. A component that its group can write passes with a caution (PLUG-63). The file must be regular and executable. [074/3#10, 074/13.2#3, 074/13.2#4, 074/13.2#7, 074/13.3#2, review:g3-d07]
- **PLUG-63. Folders that a group can write.** Such a component passes on every system, and the plan prints a caution that names it. What is given up is a small guard against another member of that group on a shared machine. Refusing would block ordinary installs: Homebrew, for one, makes its folders on macOS writable by `admin`. On macOS, a group-writable component that carries an extended ACL passes with the same caution, which also says that an ACL may let others write. [074/13.1#2, 074/13.1#3, 074/13.2#2, 074/13.2#6, review:g3-d07]

  (decided, not built) Until it is built, a group-writable component passes only on macOS, and only when its group's id is 80 **and** its name from the local group database is `admin`. A failed group lookup is refused, and so is any other group-writable component. [074/13.2#2, 074/13.2#5, 074/13.2#7]
- **PLUG-64. What that trusts.** It trusts every member of the group with the host CLI under that folder. For Homebrew's folders on macOS, that is every administrator account on the Mac. Group write needs no password, while `sudo` usually does, so this is not the same as "they can already act as root". It is accepted because on a one-person Mac the operator is the only administrator, and on a shared Mac another administrator can take root with their own password. Before consent the plan prints one line for each such component. For an `admin` folder it is: [074/13.1#4, 074/13.2#8, 074/13.2#10, review:g3-d07]

  `caution: <path> is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password.`

  `--status`, `mcp --check` and doctor's `launchable` show the same caution, not an unsafe verdict.
- **PLUG-65. The refusal's text.** For a folder that anyone can write to: `… is writable by others, so Delphi will not run the program under it. Fix the folder's permissions, or run the commands below yourself.` (decided, not built; today the text says "by group or others") The manual commands follow. No usable host program was found, so the exit code is 1 (PLUG-138). [074/13.2#9, 074/13.1#3, review:g3-d07, review:g3-f33]
- **PLUG-66.** The same path rule and caution apply to the file hosts and to the launch path's own checks. No other path check is loosened. [074/13.3#5]
- **PLUG-67. The digest is checked again.** The SHA-256 in the plan is recomputed from the opened file immediately before each run, and a mismatch aborts. [074/3#10, 074/8#8, 074/13.3#3]
- **PLUG-68. The limit, named.** macOS has no `fexecve`, so a short race remains between the check and the run. The path rule stops a different user or a swapped path component. It does not defend against a process of the same user that replaces a user-writable program, nor against another member of a group that can write a folder on the path (PLUG-63). The digest recheck still catches a swap made before it. The plan and the guide say so. [074/3#10, 074/13.3#4]

  Copying the verified program to a private folder and running the copy would close the race. It was rejected: a host CLI may look for its own files beside itself, and it would change how every host is launched. [074/13.5#7]

### Environment and source

- **PLUG-69. An allowlist, not a scrub.** The host CLI gets a fixed safe `PATH`, `HOME`, `LANG` and `LC_*`, `TERM`, and a private temporary directory. Everything else is dropped, including proxy, token, loader (`DYLD_*`, `LD_*`), Git, npm, Python, Ruby and `XDG_*` variables. A host that needs more is refused with the manual commands and a message, never given an implicit pass-through. The one addition is `CODEX_HOME` (PLUG-83). [074/3#11, 074/12.2#5]

The source is the marketplace repository. By default it is this build's repository at its branch `stable`. An operator can name another, such as a fork, or a copy that their organisation has reviewed: some organisations allow plugin marketplaces only from their own GitHub organisation.

- **PLUG-70. The one route to another source** is `delphi connect <host> --source owner/repo[#branch]`, typed as an argument of that command. It is never read from an environment variable, a configuration file, a project file or the MCP surface, and is never supplied by an agent. Those are places that an agent or a cloned repository can write, and the operator's consent would then cover a source they did not choose. For the same reason there is no setting that makes another source the default. [074/11#3, 074/11#5, 074/11#6, 074/11#12, 074/11#14, 074/3#12]
- **PLUG-71. What the value may be.** A GitHub `owner/repo` with an optional `#branch`: letters, digits, `.`, `_`, `-`, and `/` in a branch; no leading `.` or `-`; no `..`; at most 100 characters each. A URL, a path, a flag-like value, whitespace or a control character is refused before a host CLI is looked for, and a control character is never echoed. The value becomes exactly one argv element. `--source` without a value, or for Codex, is a usage error. [074/11#6, 074/11#13]
- **PLUG-72. The plan warns.** For another source, the add plan and the update plan carry a `WARNING` line that names both repositories and says that the skill text, hooks and server declaration that steer the host will come from the named one. The line is part of the hashed plan, and such a source always needs the typed phrase of PLUG-55. [review:g3-d04, review:g3-d05] A source follows the branch the operator wrote, or that repository's default branch if they wrote none. The plan says which, and calls a branch the release channel only when it is `stable`. [074/11#9, 074/11#11]
- **PLUG-73. A fork's own build.** `DELPHI_MARKETPLACE_REPO=owner/repo`, set when the program is compiled, changes the default source, every printed install command, the generated `ecosystem/README.md` and the owner in the marketplace manifest. The compiler reads it; the running program does not. [074/11#10]
- **PLUG-74.** The marketplace is always named `delphi`, so one host holds one Delphi marketplace at a time. [074/11#12]
- **PLUG-75. Installing the program from a fork.** `install.sh` takes `DELPHI_REPO=owner/repo`. The value is validated, announced on stderr, and the checksum and build attestation that are verified are that repository's. A program installed that way looks for its updates in the project's repository, unless `DELPHI_RELEASES_URL` is set for the run or the fork changed the constant. Delphi records where the install came from. When the next update would move it from the fork to the project, `delphi update` says so in one line first and names the command that brings the old version back (decided, not built). [074/11#11, review:g8-d31]

### Before and after the run

- **PLUG-76. Only what is absent is added.** Before the plan, `connect` runs the read-only check. If the plugin or a `delphi` marketplace is already there, whether installed, disabled or stale, it refuses to add it and prints the status and the cure. Copilot CLI differs: there Delphi shows what it found and goes on after a yes (HOST-40; decided, not built). [074/3#13, review:g3-d06]
- **PLUG-77. Verify after.** `connect` runs the check again and prints the result, with the installed plugin's release next to this program's. `configured` is success. Any other state is reported as the check's own state, with the manual cure: a host version that the check cannot read is `unknown`, not "failed". [074/3#12, 074/3#16]
- **PLUG-78. The connection record.** It is written only after a verified success, and holds: the host, the plugin release, the time, the template id, the marketplace's name, repository and ref, and, for Copilot CLI, a content digest of the installed copy. The host's version is not recorded, because it is never probed. The repository is the one the host itself recorded; if that differs from the one in the plan, no record is written. A failed or partial attempt is audited, is never a connection record and never authorises removal. [074/3#13, 074/3#14, 074/8#8, 074/10.2#9, 074/10.4#4, 074/11#7]
- **PLUG-79. The record file is protected.** `connections.json` is opened with no symlink in any component, in a directory that the user owns with mode 0700. The file is regular, mode 0600, at most 64 KiB, locked, and replaced atomically in the same directory. Malformed or unsafe data fails closed. [074/3#15]
- **PLUG-80. Failure and audit.** [074/3#14, 074/3#17, 074/3#18, 074/10.1#3]
  - With no network the host CLI fails. `connect` reports it, writes nothing of its own beyond the audit event, and does not retry.
  - If the marketplace was added and the install failed, `connect` reports `partial` and the exact manual cure. It does not roll back by itself.
  - Each attempt is one audit event: host, template id, executable digest and result. No host output is recorded beyond the exit status.
- **PLUG-138. Exit codes.** `connect` exits 2 for a refusal and 1 for a failure or a partial result. A host program that was not found, or that is not safe to run, counts as a failure. [review:g3-f33]

## Keeping a host current

A host's plugin does not update itself when the program does. Claude Code, for example, turns automatic updates off for a marketplace that the operator added. `delphi update` is the moment when Delphi says so. The MCP server needs nothing: it is the program at the launch path, so it is current once the host restarts it. [074/10#3, 074/12#4]

### `delphi connect <host> --update`

- **PLUG-81. The commands.** [074/10.2#4, 074/10.2#6, 074/10.2#7, 074/12.2#4]

| Host | Commands, in order | Why these |
| :-- | :-- | :-- |
| `claude-code` | `claude plugin update delphi@delphi` | refreshes a stale marketplace copy by itself |
| `copilot` | `copilot plugin marketplace update delphi`; `copilot plugin update delphi@delphi` | whether the second refreshes the catalogue alone was not established, so both run |
| `codex` | `codex plugin marketplace upgrade delphi` | refreshes the snapshot and the installed plugin together. `codex plugin add` alone leaves the old release in place |

- **PLUG-82. The same controls.** An update obeys every rule for an add: where it may run, consent, plan, fixed argv, executable identity, environment, offline behaviour and audit. Its confirmation is the one of PLUG-55. The link of PLUG-29 is a line of its plan too, because the updated plugin is the one that needs it. [074/10.2#4, 074/10.2#10, 074/12.2#2, review:g3-d04]
- **PLUG-83. When it may run.** The host's own state must show the plugin installed, and its `delphi` marketplace must be this build's repository, on any branch, or the source that the operator named or a record holds. No connection record is needed: an update removes nothing, and a plugin installed by hand is the common case. An absent plugin is refused, and the cure is a plain `connect`. Another repository is refused; the refusal names that repository and the command that accepts it. [074/10.2#8, 074/11#7, 074/12.2#5]

  For Codex, the check and the command must look at the same folder. When `CODEX_HOME` is set, it is passed to the command explicitly and shown as a line of the hashed plan. Otherwise both use `~/.codex`. [074/12.2#5]
- **PLUG-84. Which hosts have no update.** `--update` is refused for Gemini CLI and Antigravity, and for a Codex install made by `connect` alone. The cure there is a plain `delphi connect <host>`. [074/12.2#5, 074/10.2#11]
- **PLUG-85.** If the marketplace is not on `stable`, the update plan warns and says how to switch. It does not refuse, because a refusal would block an install made before the channel existed. This warning applies to this build's own repository only. [074/10.7#13, 074/11#11]
- **PLUG-86. After the update.** The check is printed. `configured` is success. `stale` after a clean run is reported as what it is: the marketplace has not published this program's release. The result also tells the operator to restart the host's session, and does not claim that a reload is enough (decided, not built). [074/10.2#9, review:g8-c64]
- **PLUG-87. The record follows only a copy it described.** The record is rewritten to the updated copy only when it described the copy installed before the update, and the host ended `configured` or `stale`. Otherwise it is left as it was and the result says so. So an update can never make removable what `--remove` refused before it. The record is read before anything runs, and an unreadable one stops the update there. [074/10.2#9]
- **PLUG-88.** The recorded source also serves `--update`, `--remove` and `--status`, without `--source` being typed again. A read-only check that prints an install command names the recorded source. [074/11#7, 074/11#10]
- **PLUG-89. The host's own automatic update.** Each successful `connect` or `--update` for Claude Code ends by printing how to turn it on: `/plugin`, Marketplaces, `delphi`, Enable auto-update. Claude Code documents only that interactive route, so Delphi neither sets nor reads the setting. [074/10.3#3, 074/10.7#14]
- **PLUG-90. Never automatic.** `connect --update` never runs by itself. It runs only on the operator's word: a confirmed plan, the question of PLUG-101, or a request in a session the operator is driving (PLUG-52). An unattended run prints the command and does not run it. [074/14#108, review:g3-d05]

### An update that was interrupted

- **PLUG-91. Rerun to resume.** `connect --update` is idempotent: running the same command again completes the update. There is no new command, flag or prompt, and the plan and its confirmation are unchanged. [074/14#11, 074/14#12, 074/14#28]
- **PLUG-92. What a failure prints.** The run goes on to the read-only check where that is safe, records its progress as `pending_update` in the record, under the lock, and prints: [074/14#13, 074/14#14, 074/14#15, 074/14#16]

  ```
  step 2 of 2 (copilot plugin update) failed: …
  state: marketplace refreshed; plugin still 0.4.1
  repair: delphi connect copilot --update (safe to repeat)
  ```
- **PLUG-93. The lock.** The host command is the only owner of the `connections` lock. Exit codes, status lines and lock timeouts are defined in "Releases, install and update". Until those are built, `connect --update` returns the codes of PLUG-138 and prints no status lines. `connect` waits 10 seconds for `connections.lock` and then refuses. [074/14#3, 074/14#4, 074/14#5, 074/14#6, 074/14#7, 074/14#8, review:g3-f34, review:g3-f33]

### `delphi update` names the hosts left behind

- **PLUG-94. The report.** After the workspace step, the program that is now installed checks every connected host. It prints one line for each host whose Delphi plugin or files are `stale`, with the command that cures it. It prints one line when a plugin is installed and `launchable` is `no`, or is `yes` for a different `delphi` than the one just updated. [074/10.2#3, 074/12.1#4, 074/12.1#5, 074/12.1#6, 074/12.1#7]
- **PLUG-95.** The report runs no host CLI, writes nothing and never changes the exit code. It prints nothing for a host without Delphi. [074/10.2#3, 074/12.1#2]

### `delphi update` refreshes the files Delphi owns

For the file hosts (Codex by `connect`, Gemini CLI, Antigravity), the cure would only rewrite files that Delphi itself wrote. So `delphi update` does that.

- **PLUG-96. What is rewritten.** The files in that host's Delphi install manifest whose state is `stale`, with the text that this release's `connect` would write. For Codex that means only the files in Delphi's own install record: the server entry in `config.toml` is reported, not rewritten [review:g3-f35]. Each rewrite is an audit event. The output says which host was refreshed, and that the host must restart its session to load the change. [074/12#3, 074/12.3#3, 074/12.3#13]
- **PLUG-97. Every one of these must hold:** [074/12.3#4, 074/12.3#5, 074/12.3#6, 074/12.3#7, 074/12.3#8]
  - **Unchanged since Delphi wrote it.** The bytes on disk hash to the value that the manifest recorded. Otherwise someone edited the file: it is reported as `modified`, left as it is, and the line names `delphi connect <host>`, whose plan shows the replacement first.
  - **No symlink on the path.** Every component from the host's root to the file is checked, and the root is a real directory that the operator owns. A symlink or foreign owner anywhere stops the step for that host. New text goes to a temporary file in the same verified directory and is renamed over the old one.
  - **Targets come from the plan, not from the manifest.** The files are those of this release's `connect` plan that also appear in the manifest. A manifest key only supplies a hash. A key with `..`, `.` or any component that is not a normal name is refused, and the same rule applies to `--remove`.
  - **The record is in Delphi's home.** `operator/<host>-installed.json` must name the host root and the hash of each path. A manifest inside the folder it vouches for proves nothing: anything that can write that folder, or set `CODEX_HOME` or `GEMINI_CLI_HOME`, can plant one. An install whose only manifest is inside the host root is reported, not rewritten, and the line names `delphi connect <host>`, which writes the record.
  - **The launch command does not change silently.** A file that embeds it (Antigravity's `mcp_config.json` and `hooks.json`, Gemini CLI's `gemini-extension.json`) is rewritten only when the new command equals the present one or is `~/.local/bin/delphi`. Otherwise it is reported as `modified`.
- **PLUG-98. Who may start it.** A `delphi update` that the operator started at a command line, or one that a session the operator is driving runs because the operator asked, with the change shown first (the second is decided, not built). It never runs through the app's or the daemon's update grant, the MCP server, a seat that Delphi runs or an unattended run. Any other run reports instead of writing. [074/12.3#9, review:g3-d05]
- **PLUG-99. What it never does.** It runs no host CLI, touches no instruction block in an operator's file (Codex's `AGENTS.md`: a stale block is reported, and changing it needs the operator's consent, see HOST-26), writes no file that the manifest does not list, creates no install that is not there, and follows no symlink. [074/12.3#11]

  Control: `--check` lists what it would rewrite and writes nothing. `--no-hosts` skips the step. `--rollback` touches no host files; it names `delphi connect <host>` for each host left newer than the restored program (`incompatible`). [074/12.3#12]
- **PLUG-100. Its limit, named.** A process of the same user can swap a path component for a symlink between the check and the rename. Same-user writers are outside this boundary. A build may close the gap with `openat` and `O_NOFOLLOW | O_DIRECTORY` at each level. [074/12.3#10]

### `delphi update` asks about the plugin hosts

- **PLUG-101.** At an interactive terminal only, after the report, `delphi update` shows the update plan for each stale marketplace host and asks once: `update the Delphi plugin in <host> now? [Y/n]`. It never asks when headless, when stdin is not a terminal, or under `--check`. The answer is read from `/dev/tty`. (decided, not built; today it asks `[y/N]`, and a yes leads to a second confirmation) [074/12.4#3, review:g3-d04]
- **PLUG-102.** A yes covers the whole act: it runs exactly `delphi connect <host> --update` for the plan just shown, with no second question. A recorded source other than the default still needs the typed phrase of PLUG-55. The update is called in the same process or through `current_exe()`, never by looking `delphi` up on `PATH`. A recorded source carries through, and nothing in the question can change it. The question adds no authority: the operator's yes to the shown plan is the gate. [074/12.4#3, review:g3-d04]

## Knowing which files Delphi delivered

Delphi can remove files safely only if it knows which files are its own. Which record says so depends on who writes the files: [review:g3-f29]

| Hosts | Record |
| :-- | :-- |
| hosts whose files Delphi writes (the file hosts) | `operator/<host>-installed.json` |
| plugin hosts, whose own commands write the files | `delivery-manifest.json`, still switched off |

The rest of this section describes the delivery manifest (approved). While it is switched off, updating and removing the plugin in Claude Code and Copilot CLI is left to the host, and Delphi does not look for or keep files that the operator changed inside the plugin folder (PLUG-111). [review:g3-d03, review:g3-f29]

- **PLUG-103. The delivery manifest.** For each host and root, Delphi writes `delivery-manifest.json` in its data directory. It holds: [074/14#18, 074/14#19, 074/14#20, 074/14#21, 074/14#22, 074/14#23]

| Entry | Content |
| :-- | :-- |
| host | the host |
| root | its real path and identity (device and inode) |
| source | path, ref and the source tree's sha256 |
| each payload file | relative path, sha256 and mode |
| state | `verified` |

- **PLUG-104. When it is published.** Only after Delphi has written every payload file itself, by temporary file and rename, and has read back each one by hash. The manifest is then published by temporary file and rename. It is never built from a scan of the tree. PLUG-107 is the one other way in. [074/14#24]
- **PLUG-105. Only a new verified manifest extends what may be removed.** The `pending_update` journal tracks progress and confers no authority to remove. Neither does a retry, a scan, or two matching observations, because a concurrent host updater can produce matching hashes. [074/14#25, 074/14#26]
- **PLUG-106. After an interruption that Delphi cannot attribute,** the old manifest is kept. Removal covers exactly the files whose present sha256 equals a digest in it. A file in neither manifest is kept, and listed with its path and the one command that removes it by hand. A rerun of the update publishes a new manifest and restores full removal. [074/14#27, 074/14#28]

| Interrupted | Removal covers |
| :-- | :-- |
| before the first write | all of the old payload |
| between files | the old payload that is unchanged |
| after the last write, before the manifest | the old payload that is unchanged |
| after the manifest, before the journal is cleared | the new payload |

  `connect --remove` never removes a file only because the journal names it. [074/14#37, 074/14#38, 074/14#39, 074/14#40, 074/14#41, 074/14#42]

### When the host writes the files

- **PLUG-107. Verified against the release.** When the host's own command produces the plugin files, Delphi does not treat the resulting tree as authoritative. It does this: [074/14#29, 074/14#30, 074/14#31, 074/14#32, 074/14#33, 074/14#34]
  1. Under the `connections` lock and before the host command, it snapshots the plugin tree: it walks from the recorded root without following links, regular files only, and records each path and digest. A file that the old manifest does not list, or whose digest differs, is an operator's edit. Delphi copies it to a durable conflicts directory in its data directory.
  2. It runs the host command.
  3. It reads the root again. A file whose path and digest equal the release's expected payload for that host goes into the new manifest. Any other file is kept and listed.
  4. It reports the edits **from the snapshot**, not from the final tree, with the path and the saved copy. An edit is reported even if the host replaced it with the exact release bytes.
  5. It publishes the new manifest once the copies are durable, and syncs the directory.
- **PLUG-108. Limits of the snapshot.** It covers the plugin tree only. A symlink or a change of device is skipped and listed. It holds at most 4,096 entries and 64 MiB. Above either limit, the update stops before the host command runs, with the named repair. [074/14#35, review:g3-f30]
- **PLUG-109. Host by host.** A host's row in the host table carries `delivery_input: release-payload` once this has been specified for that host. Until then it is `none`, and removal stays narrowed to the old manifest. [074/14#36]
- **PLUG-110. A saved edit is kept.** A copy saved under PLUG-107 stays until the operator moves or deletes it. `doctor` lists it with the `mv` or `rm` command. [074/14#3]

## Removing Delphi from a host

- **PLUG-111. The command.** `delphi connect <host> --remove` runs at the operator's terminal and uses the confirmation of PLUG-55. Until the single `[Y/n]` is built, its phrase is `REMOVE <host> <plan-hash>` for every source. For Claude Code it runs `claude plugin uninstall delphi@delphi` and `claude plugin marketplace remove delphi`; Copilot CLI's commands are in HOST-36. [074/3#14, review:g3-d04, review:g3-f32]

  For these two hosts the host's own uninstall does the work, and Delphi does not check for or save files that were changed inside the plugin folder. The reason is parity: the host's uninstall does the same thing on its own. The removal plan says in one line that edits inside the plugin folder are lost, and that the operator's own skills and settings are the place for changes that last (the line is decided, not built). [review:g3-d03]
- **PLUG-112. When it may run.** Only when a connection record exists, the plugin is there, and the host's `delphi` marketplace still matches the record: its name, its repository and its ref. A record without a ref matches a marketplace without one. The repository is judged by the record alone, which need not name the default one. If other plugins use the `delphi` marketplace, or the state differs, it refuses and prints the manual commands. For Copilot CLI a state that differs from the record is shown instead, and removal goes on after a yes (HOST-39; decided, not built). [074/3#14, 074/10.4#4, 074/11#7, review:g3-d06]
- **PLUG-113.** That match is about the host's registry. Which *files* go is the host's business for Claude Code and Copilot CLI. Where Delphi itself removes files, that is decided one by one against its own record, so an interrupted update does not become a refusal of the whole removal. [074/3#14, review:g3-d03]
- **PLUG-114. Where Delphi removes the files, nothing is lost.** Everything that Delphi delivered and that is unchanged is removed. A file that someone else changed is kept and named. This does not hold for Claude Code and Copilot CLI (PLUG-111). [074/14#75, review:g3-d03]

### The file procedure

These rules apply where Delphi itself removes files under a delivery manifest (approved). They are switched off with it, so they do not run for Claude Code or Copilot CLI. [review:g3-d03, review:g3-f29] "The manifest" here is the **plugin manifest**, the file that makes the host load the plugin.

- **PLUG-115. Confinement.** Removal is bound to the delivery manifest's recorded root, source and paths. The consent plan and the check for other plugins in the marketplace run first. Each path is opened from the root with `openat` and no-follow on every component. A symlink or a change of device is skipped and listed. The name rule of PLUG-97 is the first check. [074/14#45, 074/14#46, 074/12.3#6]
- **PLUG-116. Check each file.** Open it without following links, hash it from the descriptor and record its device and inode. If the hash differs from the delivery manifest, keep the file and list it. [074/14#47, 074/14#48, 074/14#49]
- **PLUG-117. Decide for the whole tree before unlinking anything.** A half-removed tree that is still registered breaks the host, which is worse than leaving files. [074/14#3, 074/14#50, 074/14#51, 074/14#52, 074/14#53, 074/14#54]

| The manifest | The host | Outcome |
| :-- | :-- | :-- |
| can be removed | any | `remove` |
| is kept | has a disable command that preserves files, and it ran and was verified by the host's own status check | `disable`: the other files go and the registration stays disabled |
| is kept | the disable failed or could not be verified | `stop` |
| is kept | has no such disable | `stop` |

- **PLUG-118. Move first, which can be undone.** Each move is written to `removal-journal.json` in Delphi's data directory. Then each removable file is renamed into `<root>/.delphi-removing/<run>/`, the manifest first. [074/14#56, 074/14#68]
- **PLUG-119. The commit point needs a fresh proof.** Immediately before it writes `decision` to the journal, in the same hold of the lock, Delphi checks again. For `remove`: the manifest is not at its path, and its quarantined copy is in place. For `disable`: the host's status check, run now, shows the registration disabled. If the proof fails, the decision is `stop`. An older plan is not trusted. [074/14#57, 074/14#58, 074/14#59, 074/14#60]
- **PLUG-120. Then unlink, which cannot be undone.** Re-hash every quarantined file, unlink the unchanged ones, and restore or keep the others and list them. Then remove the empty directories that Delphi created, deepest first. A directory that holds anything else stays. A quarantine folder that is not empty also stays, and `doctor` reports it. [074/14#61, 074/14#62, 074/14#68]
- **PLUG-121. The restore rule,** for `stop` and for recovery from a crash alike. Files go back with renames that never replace. If a name is taken, that is reported and the copy is kept. The manifest goes back **last**, and only after every other required path has been verified back. [074/14#55, 074/14#64]

  If any path is not verified, the manifest stays in quarantine, and Delphi runs the file-preserving disable and verifies it. The report lists the paths. If there is no disable, or it fails or cannot be verified, the report says exactly that: the manifest is in quarantine, the registration is not verified disabled, and here is the one manual command. It never says "verified disabled" without the host's status check. The plugin is then off until the next `connect --update`, which is the safe state. [074/14#3, 074/14#55, 074/14#64]
- **PLUG-122. Recovery after a crash** depends on the phase, read from `decision` in the journal. Without a `decision` the phase is "before": restore. With one it is "after": finish the removal, and if the decision was `disable` the registration stays disabled. After the commit point the manifest is never restored. [074/14#63, 074/14#64, 074/14#65, 074/14#66, 074/14#67]
- **PLUG-123. Taking the registration away.** Immediately before any host command that deregisters the plugin, in the same hold of the lock, Delphi rechecks that no file was kept, no move failed and no quarantined copy is unresolved, and that the proof still holds. A failed move or an unresolved copy counts as something kept. A destructive command never runs while files are kept. [074/14#71, 074/14#72, 074/14#73, 074/3#14, review:g3-c17]

| Files | The host's unregister command | What Delphi does |
| :-- | :-- | :-- |
| nothing kept | any | unregister |
| something kept | safe: it leaves files alone | unregister |
| something kept | destructive: it deletes files | run the file-preserving disable and verify it. If there is none, leave the registration and print the manual command, with the path and what was kept |

- **PLUG-124.** A deregister that fails after the commit point does not change the decision. The unlinks finish, and the registration is reported as still present, with its one command. Delphi does not claim that a failed deregister touched no files. [074/14#74]
- **PLUG-125. What this does not exclude.** The quarantine and the rechecks narrow the race with another writer; they do not close it. A writer that already holds a file open can write to it before the last check. The unlink therefore comes as late as possible, and a file that cannot be safely unlinked is kept and listed. On a platform without a no-replace rename, the path is skipped with a message and removal there is manual. [074/14#69, 074/14#70]

## When versions differ

- **PLUG-126. Three versions are compared:** the installed program, each connected host's Delphi plugin and, in a Delphi source checkout, the checkout's version and commit. `delphi doctor` reports them. [157/5#2, 157/5#3]
- **PLUG-127. The line in the session brief.** When any differ, the session-start brief adds one fixed line within its budget: `Delphi versions differ: program <v>, <host> plugin <v>[, this checkout <v> at <short>].<advice>`. [157/5#3]

| Case | `<advice>` |
| :-- | :-- |
| the program is older than a connected plugin | ` Run delphi update.` |
| a plugin is older than the program | ` Run delphi connect <host> --update.` |
| only a source checkout differs | empty, because a checkout ahead of the program is intended while developing |

- **PLUG-128. The start-up notice.** The MCP server's startup stderr uses this fixed text, with no version, path or host name, and never guesses a host: [074/14#102, 074/14#103, 074/14#104, review:g3-c16]

  `delphi: the plugin copy is older than this program. Run `delphi connect --status` to see which host and the update command.`

  `connect --status` names each host and its exact update command. The session brief does not use this text: it names the differing versions and the update command (PLUG-127).
- **PLUG-129. Showing a version.** `doctor` and `connect --status` may show versions only after strict parsing: ASCII `^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}$`. Anything else shows "unknown". [074/14#105]
- **PLUG-130.** The notice is based on versions, not on inodes: a changed inode proves a replacement, not an upgrade. [074/14#106]
- **PLUG-131.** `doctor` shows a plugin that is behind as `info`, with no change of exit code, and a plugin that is ahead as `warn`. [074/14#110]
- **PLUG-132. The check's place at start-up.** It runs before the server finds its project and reads no project state. It has its own stderr line and sentence, separate from any notice about project detection. If that work adds a start-up banner, the two share one writer. The check must not change how the project is found, and it is built only after the project-detection diagnostics have landed. (approved) [074/14#9, 074/14#117, 074/14#118, 074/14#119, 074/14#120, 074/14#121]
- **PLUG-133. Skew excuses nothing.** A gate failure blocks, whichever program produced it. Skew is shown beside the failure and never creates an override. Only the operator decides to proceed, by the gate's own rules. [157/5#4]
- **PLUG-134. Which version is in charge of what.** Runtime enforcement belongs to the installed program. Worker and hooks files are the installed plugin's. When a role, skill or rule is changed in a Delphi checkout, the branch's files are the text under change. A pack header's `delphi_version` is the serving program's real version, and the header says that a served pack is the installed release's. [157/5#3, 157/5#5]

## Adding another host

- **PLUG-135.** The host IDs are `claude-code`, `copilot`, `codex`, `gemini` and `agy`. Gemini CLI and Antigravity are distinct. [071/12#5]
- **PLUG-136.** An installer that edits host configuration files directly is a Red action. For Codex, Gemini CLI and Antigravity, the rules in "What differs by host" cover it. New work that those rules do not cover needs its own approved spec with a red-team review [review:g3-c44]. That spec carries at least: operator-only use enforced in code, with a terminal required and a refusal from the MCP surface, the daemon and any agent span; a ratified allowlist of paths; refusal of symlinks and of a path that changes after it was checked; a single-key merge, a backup and an atomic write; repeatable install and uninstall; edits that preserve JSONC; a check for a running host process; an audit line for each write; and Windows paths. [071/6#2]
- **PLUG-137.** Windows is out of scope for the plugin and its checks; paths are POSIX only. [071/13#9]
- **PLUG-139.** What this chapter calls unproven on a host is on the open list of live checks. When those checks are run, and how `delphi doctor` shows the last version checked, is in HOST-128. [review:g3-d13]

## Open questions

- How does `connect` take the operator's word from a session they are driving (PLUG-52), when no public option may skip the question?
- A host program installed through nvm or mise may need its own folder on `PATH` to start. How does it get that under the fixed safe `PATH` of PLUG-69?

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| Golden-file tests cover each generated file; a hand edit under `ecosystem/` or of the root manifest, or a version mismatch, fails `delphi docs ecosystem --check` [071/11#2, 071/14#3] | PLUG-16, PLUG-17, PLUG-20 |
| `tools/list` from `delphi mcp` is unchanged [071/11#3] | PLUG-6 |
| On a recorded Claude Code version, adding the marketplace and installing `delphi@delphi` makes Delphi's tools appear [071/14#2] | PLUG-13, PLUG-25 |
| Claude Code connects with `PATH` empty [071/14#7] | PLUG-27 |
| `launchable` over a fake home: absent, regular file, symlink to this program, a different program, a non-executable, a group-writable parent, unset `HOME` [071/14#7, 074/10.6#2] | PLUG-32 |
| The link is made only when absent and only to a stable target, is refused for a build tree, shows its origin and caution, and is audited whether made or failed; a later failure says it stays [074/10.6#2] | PLUG-28, PLUG-29, PLUG-30, PLUG-31 |
| `--absolute` refuses `target/` and Cellar paths; the printed host command matches the table [071/11#5] | PLUG-26, PLUG-36, PLUG-37 |
| Golden output of the `install.sh` and `init` hint [071/11#5] | PLUG-39 |
| Every check state over fixtures, including symlink, FIFO, oversized and malformed files, a secret-bearing field that must not be printed, and older and newer pairs; an absent settings file gives `unknown` [071/11#4, 071/14#4] | PLUG-40, PLUG-44 |
| The stale check over fixture homes for each host (stale, current, absent, unreadable), Codex with both installs, `CODEX_HOME`, and the exact cure strings [074/12.5#7] | PLUG-45, PLUG-46, PLUG-47, PLUG-48, PLUG-49, PLUG-94 |
| A fake host CLI records exact argv and environment: no shell, allowlisted environment, nothing run without consent, abort when the digest changes [074/5#2] | PLUG-55, PLUG-60, PLUG-67, PLUG-69 |
| `connect` is refused from the daemon and its seats, from the MCP server and in an unattended run; an attended session shows the plan before anything runs, and a source other than the default still needs the typed phrase [review:g3-d05]; the engine and MCP crates have no path to the run code; `ConsentProof` cannot be made elsewhere [074/3#6, 074/5#2] | PLUG-52, PLUG-53 |
| macOS: mode `0775` passes with a caution, whatever its group and with or without an ACL; `0777` is always refused [074/13.4#2, review:g3-d07] | PLUG-62, PLUG-63, PLUG-64 |
| Linux: a `0775` component passes with a caution, and `0777` is refused [review:g3-d07] | PLUG-63 |
| A program found only on `PATH` is used and its resolved path is in the plan; one owned by another user is refused [review:g3-d07] | PLUG-61, PLUG-62 |
| A group-writable component that carries an ACL passes with a caution that names the ACL, shown by an injected probe and by one real `chmod +a` fixture on macOS, skipped where the runner cannot set it [074/13.4#5, review:g3-d07] | PLUG-63 |
| `--status`, `mcp --check` and doctor show the caution, not "unsafe"; the refusal carries the cure line [074/13.4#6, 074/13.4#7] | PLUG-64, PLUG-65 |
| The source parser accepts `owner/repo` and `owner/repo#branch` and refuses URLs, paths, flags, whitespace and control characters; `--source` with no value, a flag as value, or for Codex is a usage error, and its value is never taken for a host name [074/11#13] | PLUG-71 |
| A named source is one argv element, warns, changes the phrase, is recorded and then serves `--update` and `--remove`; a host that records another repository gets no record; the default build's generated files are unchanged [074/11#13] | PLUG-72, PLUG-73, PLUG-78, PLUG-88 |
| The add argv names the ref, the record stores it, and removal is tested against a record with and without one; the `channel:` line [074/10.6#2] | PLUG-51, PLUG-54, PLUG-112 |
| Update: an absent plugin or foreign marketplace is refused before anything runs; the record is rewritten, and left alone for a copy reinstalled by hand; the plan names the update's own proof version; `delphi update` names a second install [074/10.6#2, 074/12.5#7] | PLUG-59, PLUG-83, PLUG-87, PLUG-94 |
| Codex: `upgrade delphi` leaves a second marketplace alone, proven in a throwaway home [074/12.2#5, 074/12.7#15] | PLUG-81 |
| File refresh: only manifest-listed stale files change; a foreign file, a symlink, an absent install and an instruction block are untouched; `--check` and `--no-hosts` write nothing; the audit event is written [074/12.5#7] | PLUG-96, PLUG-97, PLUG-99 |
| No question without a terminal, under `--check`, or with nothing stale; a yes runs the shown plan with no second question [074/12.5#7, review:g3-d04] | PLUG-101, PLUG-102 |
| Every host asks one `[Y/n]` after the plan; a source other than the default accepts only the exact phrase [review:g3-d04] | PLUG-55 |
| `connect` exits 2 for a refusal and 1 for a failure or partial result, and refuses after waiting 10 seconds for its lock [review:g3-f33, review:g3-f34] | PLUG-93, PLUG-138 |
| The removal plan for Claude Code and Copilot CLI says that edits inside the plugin folder are lost [review:g3-d03] | PLUG-111 |
| Interruption at each point of an update, by crash injection and with a fake host CLI whose second command fails: removal covers exactly what the table says, and a rerun publishes the manifest [074/14#37, 074/14#43, 074/14#113] | PLUG-91, PLUG-92, PLUG-105, PLUG-106 |
| A concurrent writer that matches the new payload mid-update makes nothing removable until a manifest is published [074/14#43, 074/14#113] | PLUG-105 |
| The host replaces an edited file with the exact release bytes: the edit is reported with its copy; a symlink is skipped; a tree above the cap stops before the host command [074/14#43] | PLUG-107, PLUG-108, PLUG-110 |
| Removal with a symlink at the root, a middle component and the file: skipped and listed [074/14#76, 074/14#77] | PLUG-115 |
| A file swapped between hash and rename, or changed after the rename, is restored, skipped or kept [074/14#78, 074/14#79, 074/14#83] | PLUG-116, PLUG-120 |
| A kept manifest: with no disable, a failed one or an unverified one, nothing is removed; with a verified one, the other files go and the registration stays disabled [074/14#85, 074/14#86, 074/14#90, 074/14#91, 074/14#92] | PLUG-117 |
| A manifest move that fails, or a disable no longer verified at the commit point, gives `stop` and the tree is restored [074/14#93, 074/14#94] | PLUG-119 |
| A crash after each move and before the commit point restores the whole tree, manifest last; a crash after it finishes the removal and never restores the manifest [074/14#81, 074/14#84, 074/14#88, 074/14#89, 074/14#97] | PLUG-121, PLUG-122 |
| A restore with one unreturnable path keeps the manifest in quarantine, and the report claims "disabled" only when the host's status check says so [074/14#98, 074/14#99] | PLUG-121 |
| A kept file means that no destructive deregister runs; a failed deregister after the commit finishes the removal and reports the registration with its command [074/14#80, 074/14#95, 074/14#96, 074/14#100] | PLUG-123, PLUG-124 |
| `doctor` reports a stranded quarantine [074/14#87] | PLUG-120 |
| The consent and shared-marketplace paths are unchanged [074/14#82] | PLUG-111, PLUG-112 |
| A malformed or hostile plugin version, a path or newline in metadata, an ambiguous host, a downgrade with a new inode, and a rebuilt file of the same version each give the fixed text or nothing; the notice names `connect --status` and no update command, and never mixes with project-detection text [074/14#107, 074/14#111, 074/14#114] | PLUG-128, PLUG-129, PLUG-130, PLUG-132 |
| The classes of skew in `doctor` and `mcp` [074/14#110, 074/14#115] | PLUG-131 |
