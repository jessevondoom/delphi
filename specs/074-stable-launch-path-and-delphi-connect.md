---
id: spec-074-stable-launch-path-and-delphi-connect
title: "074: A stable launch path for host plugins, and `delphi connect`"
author: architect
timestamp: 2026-11-04T02:10:00Z
status: approved   # by the operator, 2026-11-04 ("approve 074"), after a Council (3 seats, 2 rounds, all APPROVE-WITH-AMENDMENTS, amendments folded in): approves L0, L1 and C1. C2 was gated on the recorded GitHub-source proof (requirement 7), recorded in §8 on 2026-11-04, and is built; C3 stays gated on its own proof and a Council re-review. Amended 2026-11-14 (§10, "do all 4. make any needed spec adjustments."): approves S1, U1, U2 and R1, on a summary and without a Council. Amended 2026-11-15 (§11, "plesse do make it configurable. on the install side too not the repo side. we want to support forks."): approves F1, unreviewed. Amended 2026-12-12 (§12, PR #1141, "1141 is approved, run a red team to ensure no p0s, and merge 1141 after red team is satisfied"): approves U3a, U3b, U3c and U3d, subject to a cross-family red-team read with no P0 open.
approved_by: "operator (2026-11-04; §10 on 2026-11-14; §12 on 2026-12-12; §13 on 2026-12-13, PR #1176, at 5f4a7742f231, \"approve 1176 at 5f4a7742f231\")"
source_type: internal_generated
confidence: low
source_mission: 2026-10-23-foundational-design
tags: [spec, mcp, host-agents, plugins, installer, security]
---

# Spec 074: A stable launch path for host plugins, and `delphi connect`

> **Status: approved by the operator 2026-11-04 after the Council (rounds 1 and 2 in §6) for L0, L1 and C1; C2 and C3 are gated (§4).** Successor to [`specs/071`](071-host-plugin-marketplace-and-durable-mcp-enablement.md) slices E1s and E3, which 071 deferred. E1s needs an amendment to [`specs/006`](006-installer-and-updater.md) (where the binary is placed). E3 is a Red-tier host-config write and needs its own Council and operator approval before any code. 

## 1. Problem & Intent

Spec 071 shipped a Claude Code plugin (also installable in Copilot CLI and Codex) whose MCP entry runs a bare `delphi`, and a read-only `delphi mcp --check <host>`. Two gaps remain:

1. **Launch.** A host started without the operator's shell `PATH` (a GUI launch, a service) cannot find `delphi`, and `--check` can only say `launchable: unknown`.
2. **Connect once.** The operator still copies two commands per host. The goal was "connect Delphi to a host once".

Intent: close both gaps with the least new authority, shipping something small that the Council approves.

## 1.1 Non-Goals

- No launcher shim, wrapper executable or downloader in the plugin (071 E5, rejected).
- No Gemini CLI or Antigravity (071 E4b, E4d).
- No change to the update channel (071 D-5(B)).
- `delphi connect` never runs from the MCP server, the daemon, an agent span or a non-TTY.

## 2. Part A: stable launch path (071 E1s, amends spec 006)

Council round 1 (3 of 3 seats) cut the install receipt: it adds recovery and trust state for no durable-launch gain. Part A is now only this:

1. **Spec 006 amendment (one paragraph).** The path the installer writes is a stable contract: `install.sh` installs to `$DELPHI_INSTALL_DIR/delphi` (default `~/.local/bin/delphi`) and `delphi update` replaces that same file in place; Homebrew's `bin/delphi` symlink is stable across upgrades. Nothing else about placement changes.
2. `delphi mcp --print-config <host> --absolute` is unchanged (it already writes the running binary's absolute path and refuses a build tree or a versioned Cellar path).
3. `delphi mcp --check <host>` and `delphi doctor` add a **launch-path** line from filesystem facts only, no execution: whether `delphi` is found in the standard stable locations (`$DELPHI_INSTALL_DIR`, `~/.local/bin`, `/opt/homebrew/bin`, `/usr/local/bin`), whether each hit is this binary (same device and inode, or the same canonical path), and the cure when the plugin's bare `delphi` would not be found by a host without the shell `PATH`: `delphi mcp --print-config <host> --absolute`. It never claims what a host's own `PATH` contains and `launchable` stays `unknown`.
   *Note, 2026-11-14: amended by §10.1: `launchable` is now read from `~/.local/bin/delphi`, and item 4's bare `delphi` is replaced by that path.*
4. The plugin keeps the bare `delphi` (071 D-4 A). **Claim limit:** neither `--check` nor `connect` (Part B) makes a GUI- or service-launched host find `delphi`; they report and cure it. Plugin installation and launchability are separate states and are shown separately.

## 3. Part B: `delphi connect <host>` (071 E3)

`delphi connect claude-code` (C2) automates the two commands the operator would otherwise paste. Copilot and Codex follow only as a separate slice (C3) after the same proof and approval; their commands are recorded in 071 Q-1 but are not authorized here.

| Host | Fixed argv (no shell) | Expected writes |
| :-- | :-- | :-- |
| claude-code | `claude plugin marketplace add jessevondoom/delphi`, then `claude plugin install delphi@delphi` | `~/.claude/plugins/*`, `~/.claude/settings.json` |

Requirements (071 §12 plus Council round 1):

1. **Where it may run.** Refuses without a TTY on stdin and stdout, and refuses from the MCP server, the daemon and any agent span; the refusal rests on structure, not a flag: the exec module lives in the `delphi` binary crate (`connect_cmd`), which the engine, MCP server and daemon crates do not depend on, and its exec function takes a `ConsentProof` value with a private constructor, issued only by the `/dev/tty` confirmation of requirement 2. `connect` also refuses when the process was entered as `mcp` or `__core`. Tests: a dependency-direction test (the engine and MCP crates have no path to `connect_cmd`), a compile-fail or visibility test for `ConsentProof`, and a refusal test without a controlling TTY. No environment variable can enable it.
2. **Consent.** The prompt is read from and written to `/dev/tty`. Every dynamic field is rendered with control characters escaped. The operator must enter the exact plan-bound confirmation `CONNECT <host> <plan-hash>`, where the hash covers the whole plan; a bare `yes` or the confirmation of another plan does not pass. Pasting is allowed: terminal input cannot tell typing from paste, and the confirmation's purpose is to prevent an accidental or stale-plan confirmation, not to prove keystrokes. `--dry-run` prints the plan and runs nothing.
3. **Plan contents.** Host CLI absolute path, owner, permissions and SHA-256; each argv element escaped; working directory (a fixed private directory); the environment policy; the marketplace source string and what it resolves to (below); expected writes (paths) and network destinations as far as the host documents them; the pre-state found; removal effects; and the failure and no-rollback behaviour.
4. **No shell; fixed argv; no pre-consent execution.** One argv template per host family, constants only: nothing from the operator, an agent, the environment or a repository file. Delphi does not run `host --version` before consent (it would run an unconsented program), and an unrecorded host version is therefore never a reason to refuse. The template records the host version it was proven on (Claude Code 2.1.314); the plan states that the version was not probed, and the post-run check (11) decides success.
5. **Executable identity.** The host CLI is found only in this fixed list of absolute directories, in order: `~/.local/bin`, `~/.claude/local`, `/opt/homebrew/bin`, `/usr/local/bin`, `/usr/bin` (the operator's `PATH` is never a candidate source; a host found nowhere in the list refuses with the manual commands). A symlink the host's own installer made (Claude Code's `~/.local/bin/claude` points into `~/.local/share/claude/versions/`) is resolved, and the plan shows both the listed and the resolved path; every component of the resolved path must be a non-symlink, owned by the user or root and not group- or world-writable (as built in C1, 2026-11-04); the file must be regular and executable. The SHA-256 shown in the plan is recomputed from the opened file immediately before exec and exec aborts on a mismatch. macOS has no `fexecve`, so a residual race between the digest check and `exec` by pathname remains and is named in the plan docs; the safe-parent rule bounds a different-user or path-component attacker. It does not defend against a process running as the same user that replaces a user-writable binary (for example one in `~/.local/bin`); the plan and the guide say so, and the interactive same-user model is the stated boundary. The Council accepted this residual for C2 (Q-6).
6. **Environment.** An allowlist, not a scrub: a fixed safe `PATH`, `HOME`, `LANG` and `LC_*`, `TERM`, and a private temporary directory. Everything else, including proxy, token, loader (`DYLD_*`, `LD_*`), Git, npm, Python, Ruby and `XDG_*` variables, is dropped. A host that needs more refuses with the manual commands and a message, never an implicit pass-through.
   *Note, 2026-11-15: amended by §11. The source is this build's default repository unless the operator names another with `--source`; it is still never agent-supplied.*
7. **Source and release (operator decision 071 D-5(B), no pinning; live proof required before C2).** C2 may not merge until a recorded proof against the real Claude Code shows that `claude plugin marketplace add jessevondoom/delphi` (a GitHub source, not a local directory) resolves as this requirement says, and what `claude plugin update` does afterwards; where the real behaviour differs, the plan text describes the actual behaviour. The source is the constant `jessevondoom/delphi`, never operator- or agent-supplied. The plan states plainly what is fetched and when: the host resolves that repository's marketplace at connect time and tracks its releases afterwards. The plan does not claim a commit it cannot know. After the run, the E2 check reads the installed plugin release and `connect` reports it next to this binary's release. The red-team's objection to mutable release tags (071 §4, §12) stands as recorded dissent.
8. **Preflight and ownership.** Before the plan, run the E2 read-only check. If the plugin or a `delphi` marketplace is already present (installed, disabled, stale), `connect` refuses to add it and prints `status` and the cure (`claude plugin update`/`enable`); it only adds what is absent. A record is written only after a verified success, to `$DELPHI_HOME/operator/connections.json`: host, host version as read from the host's own plugin files, plugin release, time, argv template id. A failed or partial attempt is audited (host, template id, exit status) and is never a connection record and never authorizes removal.
9. **Removal.** `delphi connect --remove claude-code` has the same consent rules and runs `claude plugin uninstall delphi@delphi` and `claude plugin marketplace remove delphi`, and only when a connection record exists and both the plugin state (E2) and the marketplace identity (its name and source as read from the host's own state files) still match the record, which stores both. If other plugins use the `delphi` marketplace or the state differs, it refuses and prints the manual commands. After a partial add (marketplace added, install failed) `connect` reports `partial` and the exact manual cure; it does not roll back by itself.
   *Amendment, 074-A1 (b) and (c):* the host's uninstall and marketplace-remove commands run only under the deregistration rule of (c): when the host table records them as file-preserving, or when no file was retained. The state check "still match the record" applies to the host's registry state. Which files may be removed is decided per file against the delivery manifest of (b), so an interrupted update does not turn a whole-state mismatch into a refusal. Files of the old payload still go, and the rest are listed.
10. **File integrity.** `connections.json` is created and reopened with no symlink in any component, in a directory the user owns at 0700, file 0600, regular file, at most 64 KiB, locked, replaced atomically in the same directory, and fails closed on malformed or unsafe data.
11. **Verify after.** The result of the E2 check is printed. `configured` is success. Any other state is reported as the check's own state (a host version the checker cannot read is `unknown`, not "failed") with the manual cure.
12. **Offline.** With no network the host CLI fails; `connect` reports it, writes nothing of its own beyond the audit event, and does not retry.
13. **Audit.** One audit event per attempt (host, template id, executable digest, result); no host output beyond the exit status.
14. **Status.** `delphi connect --status <host>` is read-only and prints the E2 check, the launch-path line and the next action; it needs no TTY.

Tier: Red. The action writes another program's configuration and fetches skill text that steers the host model from the network. The consent gate plus requirements 1 to 9 are the controls; the Council decides whether they suffice.

*Note (`specs/137` §2, slice W):* requirement 1's structural refusal is a **broker boundary**: no Delphi tool, MCP call or daemon path can run `connect`, and that stays enforced. The TTY confirmation of requirement 2 is a **confirmation** against a process with the operator's own reach (a host agent can open `/dev/tty` and type the plan-bound phrase as the operator does): it prevents an accidental or stale-plan run and records intent, and is not a defence against such a process (GOVERNANCE §5.13).

## 4. Slices (one per pull request; none starts before approval)

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| L0 | this spec approved; spec 006 amendment paragraph | Council, operator |
| L1 | launch-path line in `--check` and `doctor` (Part A); no receipt | L0 |
| C1 | `delphi connect claude-code --dry-run` and `--status`: static plan (executable lookup and path safety, digest, rendered plan, preflight); executes nothing, writes nothing | L0 |
| C2 | exec path for Claude Code only: consent confirmation, allowlist environment, digest recheck, record, verify, `--remove`, audit | C1, the recorded GitHub-source proof of requirement 7 |
| C3 | Copilot (built, §9), then Codex (C3b) templates; the next slice after C2, prioritized for the operator's daily Copilot use. C2 is not described as completing connect once | C2, a recorded proof per host, a short Council re-review of the template table |

## 5. Testing

Fixtures per host version with a fake host CLI (a script in a tempdir) that records its argv and environment: assert exact argv, no shell, scrubbed environment, refusal without a TTY, refusal from an agent span, identity recheck failure aborts, consent absent runs nothing, record and `--remove` symmetry. Receipt tests: update rewrites path atomically; stale receipt (binary moved) is ignored by `--absolute`. A recorded proof against each real host before C2 merges (as 071 Q-1).

## 6. Council record and questions

Round 1 (2026-11-04, three Copilot seats: architect, red-team, strategist) returned APPROVE-WITH-AMENDMENTS from all three. Adopted above: receipt cut; Claude-only C2; executable path safety, digest recheck and no pre-consent probe; allowlist environment; `/dev/tty` challenge consent; preflight, ownership and partial-failure rules; integrity of `connections.json`; honest claim limit (connect does not fix PATH); `--status`. Not adopted: the red-team's and architect's demand for an immutable commit for the fetched source, which the operator already decided against (071 D-5(B)); the plan states what is fetched instead. Round 2 (same day, deliberation on every round-1 amendment and suggestion, with verdicts): all three seats **APPROVE-WITH-AMENDMENTS**, no seat blocking. Answers: Q-6 the residual digest-to-exec race is acceptable for C2 with the allowlist and safe-parent rule, stated honestly as not covering a same-user writer; Q-7 consent plus requirements 1 to 9 is sufficient given the operator's no-pin decision (the mutable-tag risk is the operator's recorded acceptance, not removed by consent); Q-8 the order L1, C1, C2 (Claude only) is right and C2 is not deferred; Q-9 `connect` earns its place as guarded install automation with `--status` and the launch-path line, provided no text implies it cures host PATH. Amendments adopted in this version: the unforgeable provenance mechanism (requirement 1); the directory allowlist (5); no version-based refusal (4); the live GitHub-source proof before C2 (7); removal compares the marketplace identity as well as plugin state (9); the same-user race stated plainly (5); the confirmation allows paste and says what it is for (2); Copilot is the next slice after C2 (C3). The red-team dissent against mutable release tags stands (071 §4, §12).

## 7. Acceptance criteria

Approved by the operator after the Council; the slices above each meet their tests; no new code path acts without a TTY consent; `delphi lint`, clippy and tests pass.

## 8. Recorded proof and build notes (C2, 2026-11-04)

**Proof (requirement 7).** Claude Code 2.1.314, after PR #467 merged to `main`, with `~/.claude` backed up and restored afterwards:

- `claude plugin marketplace add jessevondoom/delphi` cloned the GitHub repository, validated it and reported `Successfully added marketplace: delphi (declared in user settings)`. `known_marketplaces.json` records `{"source": {"source": "github", "repo": "jessevondoom/delphi"}}`.
- `claude plugin install delphi@delphi` installed plugin 0.5.3, user scope, enabled.
- `claude plugin update delphi@delphi` answered `already at the latest version (0.5.3)`: the host tracks the marketplace's release, as the plan says.
- `uninstall` and `marketplace remove delphi` left `settings.json` with empty `enabledPlugins` and `extraKnownMarketplaces` keys (restored from backup in the proof).

The plan text matches this behaviour. A live `delphi connect claude-code` and `--remove` under a pseudo-terminal then ran the same two steps each way against the real host, wrote a 0600 `connections.json` and an audit line, and cleared the record on removal.

**Build notes.** The exec path is `crates/delphi/src/connect_run.rs`; `ConsentProof` is constructible only inside its `consent` module. Refusals: agent seat (`DELPHI_BRIDGE_*`), not entered as `delphi connect`, no TTY on stdin and stdout, no `/dev/tty`. The environment is an allowlist; the digest is rechecked before each exec; the `operator` directory is set to 0700. The host version is not recorded (it is never probed). The dependency-direction test of requirement 1 holds by construction (the engine, MCP and daemon crates do not depend on the `delphi` binary crate) and is not a separate test. Tests use a fake host CLI that records argv and environment.

## 9. C3 template table, proof and Council re-review (Copilot, 2026-11-04)

Codex follows as C3b (Council amendment: one host per slice).

| Host | Fixed argv (no shell) | Identity and state read from | Provenance bound into the record |
| :-- | :-- | :-- | :-- |
| copilot (proven on Copilot CLI 1.0.105) | `copilot plugin marketplace add jessevondoom/delphi`, `copilot plugin install delphi@delphi`; removal `copilot plugin uninstall delphi@delphi`, `copilot plugin marketplace remove delphi` | `~/.copilot/settings.json` `extraKnownMarketplaces.delphi.source` (`github`, `jessevondoom/delphi`) and `enabledPlugins`; `~/.copilot/installed-plugins/delphi/delphi/` | the `plugin.json` release and a SHA-256 of `plugin.json` plus `.mcp.json`; removal needs the same digest |

Proof (live, against the GitHub source): `marketplace add` and `install` succeeded (Copilot: `delphi@delphi (v0.5.3)`, settings gain `extraKnownMarketplaces` and `enabledPlugins`); `plugin update` answered `already at latest`; `uninstall` and `marketplace remove` succeeded and left empty `extraKnownMarketplaces` and `enabledPlugins` keys. Codex 0.166.0 (for C3b) recorded `[marketplaces.delphi]` as `source_type = "git"`, `source = "https://github.com/jessevondoom/delphi.git"`, a cache directory `~/.codex/plugins/cache/delphi/delphi/0.5.3`, `plugin remove` and `marketplace remove` clean.

Council (three Copilot seats, one round, 2026-11-04). Strategist: APPROVE-WITH-AMENDMENTS (ship Copilot first and Codex separately; one explicit host only, no bare `connect` or `connect all`; share only the guarded exec mechanics, with per-host state adapters; leave `agy` out; every plan and doc keeps the claim limit that installing does not fix PATH). Architect and red-team: BLOCK on one point: `enabledPlugins` proves only an enabled identifier, so a later reinstall could be mistaken for what connect added, and a disabled or leftover install is not "absent". Adopted: the Copilot record binds the installed copy's release and content digest and `--remove` refuses on any difference (an updated plugin is left for the operator, with the manual cure); the preflight refuses on a leftover `installed-plugins/delphi` directory, a disabled entry or any `delphi` marketplace; the Codex slice must resolve zero-or-many cache releases by refusing, and bind the exact release. The host's other settings are rewritten by the host itself; the plan names the files written and the tests assert another key survives the fake host's rewrite; connect never repairs a config. A seat's concern that `connect` could then be widened by a generic table is met by the per-host adapters in `connect_run.rs`.

Finding: on this machine Homebrew's `/usr/local/Caskroom` is group-writable (group `admin`), so the C1 safe-path rule refuses `/usr/local/bin/copilot -> /usr/local/Caskroom/...` with the manual commands. The rule was not loosened: that needs its own Council decision (for example trusting a group-writable directory owned by root with group `admin`).

## 10. Amendment (2026-11-14): a durable install

**Approval.** The operator approved these four items on 2026-11-14 from a four-line summary ("do all 4. make any needed spec adjustments."), not from this text. No Council was convened. Two things the earlier text asked for were therefore not done and are the operator's to waive or order: the short Council re-review that §4 asks of a new argv row (§10.2 adds two), and a recorded proof that Codex expands `${HOME}` in a plugin's command (§10.5).

**Why.** On the operator's machine the plugin installed on 2026-11-04 was still at 0.5.4 ten days later, with the binary at 0.6.1 and release 0.6.2 published: Claude Code turns marketplace auto-update off for a third-party marketplace, and nothing in Delphi said so at the moment the binary was updated. The installed copy therefore had no session hooks, no worker subagents and no `delphi-council` skill. Separately, the plugin's bare `delphi` fails in a host that does not have the operator's shell `PATH` (reproduced, §10.5).

Slices, one commit each, in this order:

| Slice | Content | Closes |
| :-- | :-- | :-- |
| S1 | the plugin launches `~/.local/bin/delphi`; `launchable` is read from the filesystem; the stable link | 071 E1s, 071 AC-6 |
| U1 | `delphi update` ends by naming a stale host plugin; `delphi connect <host> --update` | |
| U2 | the stale hint is recorded as proven and names `--update`; the auto-update tip | |
| R1 | the `stable` release channel | refines 071 D-5(B) |

> **Proposed amendment, not approved:** [`specs/062`](062-delphi-as-host-agent-mcp-server.md) §3.3.1 (062-A2) changes how the plugin's `delphi mcp` finds its project (roots, a pointer the operator sets). It does not change the launch path of §10.1.

### 10.1 S1: the plugin launches a stable path

1. **Declaration.** The plugin's `.mcp.json` command is `${HOME}/.local/bin/delphi` (the host expands it; no shell). Each hook command is `"$HOME/.local/bin/delphi" mcp --hook <event> --host claude-code` (a hook runs through the host's shell, which expands it). Both come from the one generator, so they cannot disagree. `--print-config` is unchanged: a pasted snippet still runs a bare `delphi`, and `--absolute` still writes this binary's own path.
2. **The launch path (amends spec 006 §2.2 item 4).** `~/.local/bin/delphi` is the one path a plugin launches. For a default `install.sh` install it is the binary itself. For a custom `--dir` or a Homebrew install it is a symlink to that install's stable path (`$DELPHI_INSTALL_DIR/delphi`, `/opt/homebrew/bin/delphi` or `/usr/local/bin/delphi`; never a versioned Cellar path or a build tree). That link is made only by `delphi connect <host>` and `delphi connect <host> --update`, as a line of the plan the operator consents to, or by the operator with the command `--check` prints. Nothing makes it at start-up, in `delphi update`, in the MCP server or in the daemon, and an existing file or link there is never replaced. The plan's line for a link it would make says where the target came from (a standard install location, or the directory `DELPHI_INSTALL_DIR` names in that shell, since an environment variable can choose it) and prints any caution about the resolved path (a component owned by another user or writable by group or others) before the operator confirms; a caution is shown, not a refusal, because the alternative is the same `ln -s` by hand with no plan and no audit. Making the link, or failing to, is an audit event. The link is not part of the connection record and `--remove` leaves it, because every host's plugin runs it; the plans say so, and a step that fails after the link was made says the link stays (§10.7).
3. **`launchable`.** `delphi mcp --check`, `delphi connect --status` and `delphi doctor` read it from filesystem facts and never execute the binary or consult a `PATH`: `yes` when `~/.local/bin/delphi` resolves to a regular executable file (it says whether that file is this binary or a different `delphi`, and adds a caution when a component of the resolved path is writable by group or others, or owned by another user); otherwise `no`, with the reason and the cure. This replaces the fixed `unknown` of 071 §7 and of §2 item 3 above, and softens 071 §7's "non-symlink" to "a symlink is resolved and the resolved file is what is judged", which the Homebrew link needs. The exit code of `--check` is unchanged (it follows the plugin state only).
4. **Not a launcher.** No executable, script or wrapper is generated or shipped (071 E5 stands). The link is a symlink in the operator's own install directory.
5. **Claim limits, named.** (a) A Homebrew or custom-directory install whose plugin was installed with the host's own commands, not `delphi connect`, reads `launchable: no` until the link exists. (b) Such an install that already has the plugin and receives this release of it by a host update stops launching Delphi until the link exists; `delphi update`, `doctor` and `--check` say so and print the cure, but the host itself fails quietly. The operator accepted this in exchange for a plugin that does not depend on `PATH`; the README records that no person has run the Homebrew install. (c) Codex: `${HOME}` expansion in a plugin's command is unproven there (§10.5), so the Codex marketplace-plugin hint says so and points at `delphi connect codex`, which writes an absolute path (spec 110).

### 10.2 U1: one update moment

> **Proposed, not approved:** amendment 074-A1 (§14) amends this section.

1. **`delphi update` names a stale plugin.** After the workspace step, the program that is now installed runs the read-only E2 check for Claude Code, Copilot CLI and Codex and prints one line for each host whose Delphi plugin is `stale`, with the command that cures it, and one line when a plugin is installed and `launchable` is `no`, or is `yes` for a different `delphi` than the one just updated. It runs no host CLI, writes nothing and never changes the exit code. It prints nothing for a host with no plugin, and nothing on `--rollback`. **Limit:** Copilot CLI records no plugin release, so its plugin is never `stale` and this line never appears for Copilot; `delphi connect copilot --update` still works, but nothing tells the operator when to run it (§10.7).
2. **`delphi connect <host> --update`.** Runs the host's own update for a plugin that is already installed, under every rule of §3 that governs an add: requirement 1 (where it may run), 2 (consent; the phrase is `UPDATE <host> <plan-hash>`), 3 to 6 (plan contents, fixed argv, executable identity, environment), 12 (offline) and 13 (audit). The argv rows:

   | Host | Fixed argv (no shell) | Why these |
   | :-- | :-- | :-- |
   | claude-code | `claude plugin update delphi@delphi` | proven to refresh a stale marketplace clone by itself (§10.5) |
   | copilot | `copilot plugin marketplace update delphi`, then `copilot plugin update delphi@delphi` | both proven to run; whether the second refreshes the catalog alone was not established, so both are run |

3. **When it may run.** Only when the host's own state shows the plugin installed and its `delphi` marketplace is the GitHub repository `jessevondoom/delphi` (any channel). No connection record is needed: an update removes nothing, and a plugin the operator installed by hand is the common case. It refuses when the plugin is absent (the cure is a plain `connect`) or the marketplace is someone else's.
4. **After.** The E2 check is printed. `configured` is success. `stale` after a clean run is reported as what it is: the marketplace has not published this binary's release (a development build, or a release whose channel has not moved). A connection record is rewritten to the updated copy (its plugin release and, for Copilot, its content digest) only when it described the copy that was installed before the update and the host ended `configured` or `stale`. A record that did not describe the installed copy (a plugin reinstalled by hand) is left as it was and the result says so, so an update can never make removable what `--remove` refused before it (§9, §10.7). The record is read before anything runs; an unreadable one stops the update there.
5. **The stable link (§10.1 item 2)** is a line of the update plan as it is of the add plan, because the updated plugin is the one that needs it.
6. `--update` with Codex or Gemini CLI is refused with a pointer to their own `connect` (spec 110); they have no marketplace plugin that connect manages.

### 10.3 U2: the hint, and the host's own auto-update

1. The `stale` hint for Claude Code stays `claude plugin update delphi@delphi`: the proof (§10.5) shows that command refreshes the marketplace clone before comparing, so a second command would add nothing. `--status` and `--check` name `delphi connect <host> --update` beside it for the two hosts that have a row.
2. A successful `connect` or `--update` for Claude Code ends by printing how to turn on the host's own auto-update for the `delphi` marketplace (`/plugin`, Marketplaces, `delphi`, Enable auto-update). Claude Code documents only that interactive route, so Delphi neither sets nor reads it.

### 10.4 R1: the `stable` release channel

1. **What it is.** A branch named `stable` in `jessevondoom/delphi` that points at the commit of the latest release tag. Only the release workflow moves it, by a fast-forward push after the release is published. `main` moves between releases and is no longer what a host follows.
2. **Why (refines 071 D-5(B)).** D-5(B) chose "updates that follow release tags". A host cannot follow "the latest tag": a marketplace added as `jessevondoom/delphi` follows the default branch, and only the `version` field held hosts back between releases. A branch that moves once per release is what makes the decision true. It is still a mutable ref, so the red-team dissent of 071 §4 and §12 stands, and the same mitigations apply to it: the operator protects `stable` against force-pushes and deletion.
3. **Connect and the hints.** The add argv becomes `plugin marketplace add jessevondoom/delphi#stable` for Claude Code and Copilot CLI (both record `source.ref`, §10.5), and every printed install command names `#stable`. The connection record stores the ref. `--remove` requires the repository and the ref to match the record (a record from before this amendment has no ref and matches a marketplace with none). `--status` prints a `channel:` line: `stable`, or that the marketplace follows the default branch and how to switch (remove and connect again; the host has no command that changes a marketplace's ref in place).
4. **Order of work.** The release workflow is a gate file, so its change is its own pull request, merged by the operator at a terminal. The branch must exist before this slice merges, because the README and `connect` name it from then on: the operator creates it at the latest release tag's commit, or the first release after the workflow change does. If the workflow change never merges, `stable` stops moving and hosts stop updating, which is worse than today; the tracker row for R1 stays open until a release has moved the branch.

### 10.5 Recorded proofs (2026-11-14)

The plugin commands ran against throwaway configuration (`CLAUDE_CONFIG_DIR`, a scratch `HOME` for Copilot, a scratch `CODEX_HOME`), so the operator's installed plugins and marketplaces were not touched. The two checks that needed a signed-in session (Copilot's `--plugin-dir` run and Claude Code's hook run) each sent one short prompt on the operator's account and loaded the plugin for that session only. Claude Code 2.1.325, Copilot CLI 1.0.111, Codex 0.169.0.

- **The PATH gap is real.** With `PATH=/usr/bin:/bin`, `claude mcp list` reported the plugin's server as `Failed to connect — ENOENT: Executable not found in $PATH`.
- **Claude Code expands `${HOME}` in a plugin's command.** The same listing, with the command changed to `${HOME}/.local/bin/delphi`, reported the expanded path and `✔ Connected`.
- **Copilot CLI does too.** A plugin loaded for one session with `--plugin-dir`, its one server declared as `${HOME}/.local/bin/delphi`, started (the debug log has the server's own first stderr line) and its tools were listed to the model. `copilot mcp get` prints the command unexpanded, which proves nothing either way.
- **Codex: `${HOME}` in a command is not proven.** The account's usage limit ends on 2026-11-27 and a session is needed to start a server. Its branch form is proven: `codex plugin marketplace add 'jessevondoom/delphi@main'` recorded `ref = "main"` under `[marketplaces.delphi]` and `codex plugin add delphi@delphi` installed 0.6.2, in a throwaway `CODEX_HOME`.
- **Hooks run from the stable path.** One `claude -p` session with the generated plugin loaded by `--plugin-dir` and `PATH=/usr/bin:/bin`: the debug log shows `SessionStart`, `UserPromptSubmit` and `SessionEnd` each running `"$HOME/.local/bin/delphi" mcp --hook …` and finishing with status 0. The binary at that path was 0.6.1, which has no `--hook`, so what it printed was the server's own JSON-RPC error: a plugin newer than the binary (`incompatible`, 071 §7), not a launch failure.
- **`claude plugin update delphi@delphi` refreshes the marketplace.** With the marketplace clone rewound to `v0.6.1` and the install marked 0.6.1, that one command answered `updated from 0.6.1 to 0.6.2` and left the clone at 0.6.2. (`claude plugin install` refreshes it as well.)
- **Copilot:** `copilot plugin marketplace update delphi` and `copilot plugin update delphi@delphi` both succeeded (`already at latest`).
- **A branch ref.** `claude plugin marketplace add 'jessevondoom/delphi#main'` recorded `{"source": "github", "repo": "jessevondoom/delphi", "ref": "main"}` in `known_marketplaces.json` and in `extraKnownMarketplaces`; Copilot recorded the same shape in `~/.copilot/settings.json`. Install and update then worked on both. A ref that does not exist is refused by the host at `add`.
- **The channel itself (2026-11-15, after the operator created and protected `stable` at the v0.6.2 commit).** In throwaway configuration, Claude Code 2.1.325 and Copilot CLI 1.0.111 each ran `plugin marketplace add 'jessevondoom/delphi#stable'`, recorded `"ref": "stable"`, installed plugin 0.6.2 and ran their update (`already at latest`). The branch's protection reads: force-pushes off, deletion off, no review or push restrictions, so the release workflow's plain push can still move it. Not run: the workflow moving the branch, which happens only at a release.

### 10.6 Tests

Review fixes (§10.7): an update leaves the record alone for a hand-reinstalled copy; the link line shows its origin and a caution; a made and a failed link are audited; a failure after a link says the link stays; the update plan names the update rows' own proof version; `delphi update` names a second install. S1: the generated `.mcp.json` and hooks name the stable path and the drift test holds; `launchable` over a fake home (absent, a regular file, a symlink to this binary, a different binary, a non-executable, a group-writable parent); the link is made only when absent and only to a stable target, and is refused for a build tree. U1: the fake host CLI records the update argv and environment; a plugin that is absent or a foreign marketplace is refused before anything runs; the record is rewritten; `delphi update`'s lines over fixture homes. U2: the hint strings. R1: the add argv, the ref in the record, removal against a record with and without a ref, the `channel:` line.

### 10.7 Panel review and what changed (2026-11-14)

The operator asked for a Council review of the connect changes. A formal Council could not be seated (twice: `architect` is not an enabled role in the workspace), so on the operator's word a Panel ran instead: `t_0001`, three host seats (architect, red-team on a second model, strategist), blind Round 1, Delphi holding the barrier. One model family sat, so the author's family reviewed its own work; the ruling card says so. All three seats recommended PROCEED-WITH-CHANGES and none concurred with the work as it stood. The operator answered "proceed with the chages". Record: `missions/host-03c7b187759b005b/councils/001-get-a-council-review-of-the-changes-to-c.md` in the operator's workspace.

This Panel is the review §4 asks of a new argv row, for the two update rows of §10.2. It does not replace a Council of more than one family, which the operator may still order.

| Finding (severity as the seats gave it) | Disposition |
| :-- | :-- |
| P0, all seats: R1 names `#stable` before the branch exists or any workflow moves it | R1 was held on its own branch until both were true. On 2026-11-15 the operator created and protected `stable` at the v0.6.2 commit and merged the workflow change (#715); R1 merged after that. The seats also asked for one release to have moved the branch first: that has not happened, so the workflow job's first run is at the next release |
| P0 red-team, P1 architect and strategist: `update()` rewrote the record without checking the copy installed before, and before the post-state check | fixed (§10.2 item 4): rewritten only when the record was true before the update and the host settled |
| P1, all seats: the link was not audited, and a failed step said nothing was added | fixed (§10.1 item 2): audited, the plans say it stays, the failure text is correct. Not recorded and not removed, as the strategist argued: the link serves every host |
| P1, all seats: the plans printed proof versions that were not made for the new rows | fixed: each template carries the version its update rows were run on, and the ids are `claude-v2` and `copilot-v2`. With R1 the add row changes again: the ids are `claude-v3` and `copilot-v3`, and the add row names the versions `#stable` itself was run on once the branch existed (§10.5) |
| P1, all seats: the path caution was not shown before consent | fixed by disclosure (§10.1 item 2). The red-team asked for a refusal; the operator proceeded on the host's stated choice to disclose |
| P1 red-team: `DELPHI_INSTALL_DIR` chooses the link's directory | kept, and disclosed: the plan says when the variable named the directory |
| P1 architect, P2 others: U1 never fires for Copilot | the claim is corrected (§10.2 item 1); a real comparison needs a release Copilot does not record, a separate slice |
| P2: `delphi update` was silent about a second install | fixed (§10.2 item 1) |
| P2: `--update` on a marketplace that is not on `stable` | fixed in R1, where the ref is read: the update plan carries a warning line with how to switch. The red-team asked for a refusal or a warning; a refusal would block an install from before the channel |
| P2: the auto-update tip printed more than "once" | the text is corrected (§10.3 item 2): it prints at the end of each successful run |
| Not done: a mode enum, a shared plan header, one path walker | deferred as refactors with no change in behaviour (strategist) |
| Open: Homebrew and custom-directory installs that never run `delphi connect` or `delphi update` | unchanged; §10.1 item 5 names it |

## 11. Amendment (2026-11-15): the source is the installer's to name

**Approval.** The operator, 2026-11-15: "plesse do make it configurable. on the install side too not the repo side. we want to support forks." No Council or Panel has reviewed this section. It changes two requirements a Council approved, so it says exactly how (item 1), and a review is the operator's to order.

**Why.** The operator's organization allows plugin marketplaces only from its own GitHub organization and two vendor repositories. Delphi's marketplace, `jessevondoom/delphi`, is not on that list, so the plugin does not load there at all, and connect could name no other source: §3 requirement 7 made the source a constant. A fork, or an organization's reviewed copy, had to edit the program to be installable.

Slice **F1**, one commit.

1. **What changes in §3.** Requirement 4 said every argv element is a constant, with nothing from the operator. Requirement 7 said the source is the constant `jessevondoom/delphi`, "never operator- or agent-supplied". Both now read: the source is this build's default repository unless the operator names another, by the one route in item 2. It is still never agent-supplied, and every other argv element is still a constant. The red-team's objection to a mutable source (071 §4, §12) applies with more force to a source the operator chose, which is why item 4 exists.
2. **The one route.** `delphi connect <host> --source owner/repo[#branch]`, typed as an argument of that command. It is never read from an environment variable, a configuration file, a project file or the MCP surface: those are places an agent or a cloned repository can write, and the consent of requirement 2 would then cover a source the operator did not choose. The value must parse as a GitHub `owner/repo` with an optional `#branch` (letters, digits, `.`, `_`, `-`, and `/` in a branch; no leading `.` or `-`; no `..`; at most 100 characters each). A URL, a path, a flag-like value or anything with whitespace or a control character is refused before a host CLI is looked for. It becomes exactly one argv element.
3. **The record stands for it afterwards.** A successful connect records the repository the host itself recorded, and refuses to write a record when that differs from the one in the plan. `--update`, `--remove` and `--status` then take the recorded source without the flag. `--remove` goes by the record alone (it no longer also requires the default repository). `--update` of a plugin the operator installed by hand from another repository needs `--source` again, and its refusal names the repository the host has and the command that accepts it.
4. **The plan says so.** When the source is not this build's default, the add plan and the update plan carry a `WARNING` line naming both repositories and saying that the skill text, hooks and server declaration that steer the host will come from the named one. The line is part of the hashed plan, so the confirmation phrase differs from the default plan's.
5. **A fork's own build.** `DELPHI_MARKETPLACE_REPO=owner/repo`, set when the program is compiled, changes the default: the constant, every printed install command, the generated `ecosystem/README.md` and the owner in `.claude-plugin/marketplace.json`. This is a build input, read by the compiler, not by the running program.
6. **The read-only checks.** `delphi mcp --check <host>` and `connect --status` print the install command for the source a record names, and `--status` adds a `source:` line: the repository the host's `delphi` marketplace names against the one expected.
7. **The installer (amends spec 006).** `install.sh` takes `DELPHI_REPO=owner/repo` to install a fork's releases. It is validated as `owner/repo`, announced on stderr, and the checksum and build attestation that are verified are then that repository's. `delphi update` already takes `DELPHI_RELEASES_URL` for one run; it has no persistent setting, so a binary installed from a fork still looks for updates in the project's repository unless that variable is set or the fork changed the constant. That gap is named, not closed.
   *With R1 (§10.4):* the default source is this build's repository at its branch `stable`. A source the operator names carries the branch they wrote, or none, in which case the host follows that repository's default branch; the plan says which, and calls a branch the release channel only when it is `stable`. The off-channel warning of §10.7 applies to this build's own repository only.
8. **Not in this slice.** Codex and Gemini CLI (their connect writes Delphi's own files, with no marketplace). A setting that makes a source the default without a rebuild: rejected for item 2's reason. The marketplace's name stays `delphi`, so one host holds one Delphi marketplace at a time.

**Tests.** The parser accepts `owner/repo` and `owner/repo#branch` and refuses URLs, paths, flags, whitespace and control characters, and never echoes a control character. A named source is the one argv element, carries the warning and changes the confirmation. A connect from it records it; the record then serves `--update` and `--remove`; a host that records another repository than the plan named gets no record. `--source` without a value, with a flag as its value, or for Codex is a usage error, and its value is never taken for a host name. The generated files are unchanged for the default repository (the drift test).

**Not run.** No host was run with a non-default source in this slice: the argv differs from the proven add row only in the repository name. The organization's allowlist was read from its synced settings; a marketplace under the allowed organization was not created or installed.


## 12. Amendment (2026-12-12): every connected host in the update moment

**Approval.** The operator, 2026-12-12, on PR #1141: "1141 is approved, run a red team to ensure no p0s, and merge 1141 after red team is satisfied". The red-team read and its disposition are recorded in §12.7.

**Why.** §10.2 made `delphi update` the one moment a stale host plugin is named, but that moment covers less than it should. Read against the code and the host CLIs on 2026-12-12: (a) the cure printed for a stale Codex plugin, `codex plugin add delphi@delphi`, does not update it (§12.6); (b) Gemini CLI is never named, though `host_install::check` already compares its extension's release; (c) a Codex install made by `delphi connect codex` (spec 110: `codex mcp add` and a block in `AGENTS.md`) reads as "not installed", so its versioned block falls behind without a word; (d) Copilot CLI is never named (§10.2's stated limit), though the installed copy carries its release (§12.4); (e) for the three hosts whose Delphi files come from the binary itself (Codex by connect, Gemini CLI, Antigravity), the operator is told to run a command that only rewrites files Delphi owns, which `delphi update` could do itself. Antigravity is already named (`check_agy`), and stays as it is apart from U3c.

The MCP server needs nothing here: every host's declaration launches `~/.local/bin/delphi` (§10.1) or connect's absolute path, so the server is the program `delphi update` just installed once the host restarts it.

### 12.1 U3a: the stale check covers every connected host (read-only)

Still read-only, as §10.2 item 1: no host CLI runs, nothing is written, the exit code is unchanged.

1. **Codex, marketplace plugin.** The cure becomes `codex plugin marketplace upgrade delphi` (proof §12.6). `check_codex` reads `$CODEX_HOME` when it is set to an absolute path, else `~/.codex`, as `host_install::host_root` already does.
2. **Codex, by connect.** When there is no `[plugins."delphi@delphi"]` but `host_install::check("codex", …)` finds Delphi's server entry or block, the host is judged by that check: a block for another release is `stale`, cured by `delphi connect codex`. When both installs are present, both are reported, each with its own cure.
3. **Gemini CLI.** `host_plugin_notes` adds `gemini`, judged by `host_install::check("gemini", …)`'s release comparison of `gemini-extension.json`. Its line says the extension is unverified on a live host (spec 110 §8) and names `delphi connect gemini`. Gemini CLI's own `gemini extensions update` does not apply: the extension was not installed from a git source.
4. **Copilot CLI.** The release is read from the installed copy, `~/.copilot/installed-plugins/delphi/delphi/.claude-plugin/plugin.json` (`version`), with the same `safe_read` rules as the other hosts, and compared as for Claude Code. An absent or unreadable file keeps today's `configured`, with today's note. This replaces the limit stated in §10.2 item 1 only once the live step of §12.6 has shown `copilot plugin update delphi@delphi` rewriting that file across two releases; until that proof is recorded, Copilot stays as §10.2 left it and U3d never asks about it.
5. **Antigravity.** Unchanged, except that an `adapter.json` whose hash differs from this binary's (`check_agy_adapter`) is also `stale`, cured by `delphi connect agy`. Antigravity 1.5.30 has no plugin update command (`install`, `import`, `link` only), and its remote marketplace install is unproven (spec 147 §7, item 1), so connect's local write stays the only update path.

### 12.2 U3b: `delphi connect codex --update`

A third update row under every rule of §10.2 items 2 to 5 (consent phrase `UPDATE codex <plan-hash>`, fixed argv, executable identity, environment, offline, audit):

| Host | Fixed argv (no shell) | Why |
| :-- | :-- | :-- |
| codex | `codex plugin marketplace upgrade delphi` | refreshes the snapshot and the installed plugin together; a following `plugin add` changed nothing (§12.6) |

It may run only when Codex's config shows the plugin installed and `[marketplaces.delphi]` names this build's repository (or the recorded source, §11 item 3). The check and the command must look at the same folder: when `CODEX_HOME` is set, it is passed to the command explicitly, shown as a line of the hashed plan, and the precondition is read from that folder; otherwise both use `~/.codex`. Before U3b merges, the throwaway-home proof is repeated with a second marketplace present, to show `upgrade delphi` touches only Delphi's, and the Codex template records `proven_update: "Codex CLI 0.166.0"` under a new template id. §10.2 item 6 changes accordingly: `--update` is refused for Gemini CLI and Antigravity only, and for a Codex install made by connect alone (its cure is a plain `delphi connect codex`).

### 12.3 U3c: `delphi update` refreshes the files Delphi owns in file hosts

This reverses part of §10.1 item 2 and §10.2 item 1 ("writes nothing"), for these files only.

1. **What.** After U3a, for Codex (connect install), Gemini CLI and Antigravity, `delphi update` rewrites the files in that host's Delphi install manifest whose state is `stale`, with the text this release's `connect` would write. These are exactly the files `connect` already writes "with no question asked".
   - **Only what Delphi wrote, unchanged since.** A file is rewritten only when its bytes on disk hash to the hash the manifest recorded when Delphi last wrote it (the rule `write_owned_manifest` already applies). A file that differs from its recorded hash was edited by someone else: it is reported as `modified`, left as it is, and its line names `delphi connect <host>`, whose plan shows the replacement before anything is written.
   - **No symlink anywhere on the path.** Every component from the host's root to the file is checked with `symlink_metadata`, and the root itself must be a real directory the operator owns; a symlink or a foreign owner anywhere stops the step for that host. The new text is written to a temporary file in the same verified directory and renamed over the old one.
   - **What is written comes from the plan, not the manifest.** The files rewritten are the files of this release's `connect` plan for that host that also appear in the manifest. A manifest key only supplies a recorded hash; it is never a write target. A key with a `..`, `.` or any component that is not a normal name is refused, and the same rule applies to `--remove` (`remove_owned_manifest`), which today checks paths with `starts_with` alone. *Amendment, 074-A1 (c):* removal also opens each path without following links from the recorded root and removes through the quarantine rename. The path rule above stays as the first check.
   - **The record that vouches is in Delphi's home.** A manifest inside the folder it vouches for proves nothing: anything that can write that folder, or set `CODEX_HOME` or `GEMINI_CLI_HOME` (a `direnv` file in a cloned repository), can plant one. So U3c rewrites a host's files only when Delphi's home holds the record of that install (`operator/<host>-installed.json`, naming the host root and the hash of each path), as Antigravity's already is. `connect` for Codex and Gemini CLI writes that record from U3c on. An install whose only manifest is inside the host root (made before U3c) is reported, not rewritten, and its line names `delphi connect <host>`, which writes the record.
   - **The launch path does not change silently.** A file that embeds the launch command (Antigravity's `mcp_config.json` and `hooks.json`, Gemini CLI's `gemini-extension.json`, Codex's server entry) is rewritten only when the new command equals the one already in it, or is the stable `~/.local/bin/delphi`. Otherwise it is reported as `modified` with `delphi connect <host>`, whose plan shows the new command.
   - **Who runs it.** U3c runs only in a `delphi update` the operator started at a command line. It never runs through the app's or the daemon's update grant, the MCP server or an agent's span, by the same rule as §3 requirement 1; a run that is not at the operator's command line reports instead of writing.
   - **Named limit.** A process of the same user can swap a path component for a symlink between the check and the rename. Same-user writers are outside this boundary, as §3 requirement 5 states for its own race; a build may close it with `openat` and `O_NOFOLLOW | O_DIRECTORY` per level.
2. **What not.** It never runs a host CLI (`codex mcp add`, `agy mcp remove`), never touches an instruction block in an operator's file (Codex's `AGENTS.md`: that stays at a terminal with consent, so a stale block is reported, not rewritten), never writes a file the manifest does not list, never creates an install that is not there, and never follows a symlink.
3. **Control.** `--check` lists what it would rewrite and writes nothing. `--no-hosts` skips this step. `--rollback` does not touch host files; the lines name `delphi connect <host>` for each host left newer than the restored program (`incompatible`).
4. **Record.** Each rewrite is an audit event, and the lines say which host was refreshed and that the host must restart its session to load it.

### 12.4 U3d: one question at a terminal for the marketplace hosts

> **Proposed, not approved:** amendment 074-A1 (§14) amends this section.

At an interactive terminal only (never headless, never when stdin is not a TTY, never under `--check`), after the lines of U3a, `delphi update` asks once per stale marketplace host (Claude Code, Copilot CLI, Codex): `update the Delphi plugin in <host> now? [y/N]`. A yes runs exactly `delphi connect <host> --update`, with its own plan and typed consent phrase: called in this process (or by executing `current_exe()`), never by looking `delphi` up on `PATH`; the answer is read from `/dev/tty` as §3 requirement 2 does; a recorded `--source` carries through and nothing in the question can change it. The question adds no authority: the default is no, and the consent of §10.2 item 2 is still the gate.

### 12.5 Slices and tests

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| U3a | §12.1: the read-only stale check covers every connected host | none |
| U3b | §12.2: `delphi connect codex --update` | U3a |
| U3c | §12.3: `delphi update` refreshes the files Delphi owns in file hosts; needs a cross-family red-team read before it is ready | U3a |
| U3d | §12.4: one question at a terminal for the marketplace hosts | U3a, U3b |

U3a, U3b, U3c and U3d, in that order, each one commit with its own tracker row. U3a: fixture homes for each host (stale, current, absent, unreadable; Codex with both installs; `CODEX_HOME`), and the exact cure strings. U3b: the fake host CLI records the argv; a foreign marketplace and an absent plugin are refused before anything runs. U3c: only manifest-listed stale files change; a foreign file, a symlink, an absent install and an instruction block are untouched; `--check` and `--no-hosts` write nothing; the audit event. U3d: no question without a TTY, under `--check`, or with nothing stale; a yes hands off to the consented plan.

### 12.6 Recorded proof (2026-12-12)

Codex CLI 0.166.0, in a throwaway `CODEX_HOME` (the operator's `~/.codex` untouched; no session started).

- `codex plugin marketplace add jessevondoom/delphi --ref v0.7.0`, then `codex plugin add delphi@delphi`: plugin 0.7.0 in `plugins/cache/delphi/delphi/0.7.0`.
- The recorded `ref` was edited to `v0.7.1` (Codex has no command that changes a ref in place; a tag never moves, so this stands in for `stable` moving).
- `codex plugin add delphi@delphi` alone: printed "Added plugin `delphi`" and **stayed at 0.7.0**. Today's cure does nothing.
- `codex plugin marketplace upgrade`: the snapshot moved to 0.7.1 **and the installed plugin with it** (the cache held only `0.7.1`). A following `plugin add` changed nothing.
- Again from 0.7.1 to `v0.7.2` with `codex plugin marketplace upgrade delphi` alone: installed and enabled at 0.7.2.
- Codex has no `file://` or local bare-repository git source (`invalid marketplace source format`), so the first run used GitHub with the ref edited by hand.
- **A branch moving under an unchanged ref (after the red-team read, same day).** A bare clone served over plain HTTP on `127.0.0.1` (`git update-server-info`), added as `--ref stable` with `stable` at `v0.7.0`, installed 0.7.0. With `ref = "stable"` left as it was, the branch was moved on the server to `v0.7.1`, then `v0.7.2`; each `codex plugin marketplace upgrade delphi` installed the new release (0.7.1, then 0.7.2, installed and enabled). Codex does not pin the commit a ref resolved to.
- Not run: the release workflow moving the real `stable`.

Also read on 2026-12-12, not run: Antigravity 1.5.30 `agy plugin --help` (no update command); Gemini CLI 0.63.0 `gemini extensions --help` (`update` exists for git-installed extensions; `install --auto-update` exists); one real Copilot install's `.claude-plugin/plugin.json` carries `"version"`. Whether `copilot plugin update delphi@delphi` rewrites that file between two releases is unproven and is checked in U3a's live step before it merges.

### 12.7 Red-team read and what changed (2026-12-12)

One seat of another family read §12 as a red-team question: Gemini (`gemini-4-argon`, served through Copilot CLI, Delphi task `t_0001`), read-only, with the diff and no tools. It answered under the strategist role, not red-team. **Verdict: NO-P0.**

| Finding | Disposition |
| :-- | :-- |
| P1: U3c could overwrite an operator's edit to a manifest-listed file, or write through a symlinked parent | fixed (§12.3 item 1): rewritten only when the bytes match the hash Delphi recorded; every path component checked; temporary file and rename in the verified directory |
| P1: the Codex proof edited the ref string; a branch moving under an unchanged ref was not shown | proven (§12.6): a locally served branch moved twice under `ref = "stable"` and `marketplace upgrade` followed it each time |
| P1: Copilot's in-place `plugin.json` update is unproven, so U3a could report it stale forever and U3d could ask every time | fixed (§12.1 item 4): the Copilot comparison and its question wait for the live proof |
| P2: `CODEX_HOME` decides where U3c writes | fixed (§12.3 item 1): only a Delphi manifest where `connect` wrote it, with every path inside its host root |

A second read, by Delphi's red-team role (a host seat of the author's family, Claude), of the text above after those fixes. **Verdict: NO-P0.** Its findings, all folded in:

| Finding | Disposition |
| :-- | :-- |
| P1: a manifest key with `..` passes `starts_with`, so a forged manifest could aim a rewrite (or today's `--remove`) outside the host root | fixed (§12.3 item 1): write targets come from the plan; non-normal components refused; `remove_owned_manifest` gets the same rule |
| P1: a manifest inside the host root does not prove an earlier consented connect (the earlier P2 fix rested on that claim) | fixed: the vouching record lives in Delphi's home, as Antigravity's; an install without one is reported, not rewritten |
| P1: U3b's precondition reads `CODEX_HOME`, but §3 requirement 6's allowlist drops it, so check and command could see different folders | fixed (§12.2): `CODEX_HOME` passed explicitly, shown in the hashed plan, same folder checked |
| P1: U3c could change which program a host's hooks and server run, and could be reached through the app's update grant | fixed: a launch command changes only to itself or the stable path; U3c runs only from the operator's command line |
| P2: U3d's handoff could resolve `delphi` on `PATH` | fixed (§12.4): in process or `current_exe()`, answer from `/dev/tty`, source unchanged |
| P2: no proof that `upgrade delphi` leaves other marketplaces alone | a gate on U3b (§12.2) |
| P2: a race between the symlink check and the rename | named as a limit (§12.3 item 1), with the `openat` route |


## 13. Amendment (2026-12-13): Homebrew's `admin`-group folders on macOS

**Status: approved** (operator, 2026-12-13, at 5f4a7742f231). The operator's words, 2026-12-13: "make the fix as part of 074", about `delphi connect copilot --update` refusing because "/usr/local/Caskroom is writable by group or others". This answers the decision §10 left open (the C1 finding above: "The rule was not loosened: that needs its own Council decision").

### 13.1 Found

- Homebrew on macOS makes its folders group-writable by `admin`. On the operator's machine, `/usr/local/Caskroom` is `drwxrwxr-x <operator>:admin`. A Homebrew-installed Copilot CLI resolves through it (`/usr/local/bin/copilot -> /usr/local/Caskroom/copilot-cli/<v>/copilot`).
- `path_is_safe` (`crates/delphi/src/connect_cmd.rs` ~172-193) refuses any path component with `mode & 0o022 != 0`. So `connect copilot`, `--update` and `--remove` refuse every Homebrew Copilot, print the manual commands, and exit 1. `delphi update`'s question (§12.4) leads to the same refusal.
- On macOS, membership of `admin` is what grants `sudo`. A user who can write an `admin`-group folder can already become root, and root may write any component this check accepts (root-owned folders pass). So for this threat model, write access held only by `admin` adds no attacker that the rule doesn't already accept.

### 13.2 The rule (amends C1's safe-path rule and §10's link caution)

On macOS only, a path component passes the write check when **all** of these hold:
1. it is owned by the user or by root (unchanged);
2. it is not writable by others (`mode & 0o002 == 0`, unchanged);
3. if it is writable by its group (`mode & 0o020 != 0`), that group's id is **80 and** its name, from the local group database (`getgrgid`), is `admin`. Both must hold: a group named `admin` with another id, or id 80 under another name, is refused. A failed lookup is refused;
4. it carries **no extended ACL** (`acl_get_link_np(path, ACL_TYPE_EXTENDED)` returns none). Mode bits do not show who an ACL lets write, so any ACL on a component that relies on item 3 is refused (fail closed). A component that passes without item 3 (not group-writable) is judged as today.

Any other group-writable component is still refused, as is any world-writable one. On Linux and every other system, nothing changes.

A component passed under item 3 is named in the plan before consent, as one caution line: `caution: <path> is writable by the admin group (Homebrew's default): any administrator account on this Mac can change the program Delphi runs here, without a password.` `--status`, `mcp --check` and doctor's `launchable` show the same caution (§10 item 3) instead of an unsafe verdict.

The refusal for any other case keeps its first line and adds a plain cure: `… is writable by group or others, so Delphi will not run the program under it. Fix the folder's permissions, or run the commands below yourself.`

**What this trusts, said plainly.** It trusts every administrator account on the Mac with the host CLI under that folder. That is not the same as "they can already act as root": group write needs no password, while `sudo` usually does. The trust is accepted because on a one-person Mac the operator is the only administrator, and on a shared Mac any other administrator can already take root with their own password. The caution says what is trusted rather than arguing it is free.

### 13.3 What it does not change

- Ownership is still required: a component owned by another user is refused.
- The digest is still checked before each exec (requirement 5), and the typed confirmation phrase is unchanged.
- The same-user race stays a named limit (requirement 5). **It widens under item 3:** between the digest check and the exec, another administrator account (not only the same user) could swap the program under an accepted folder. This is accepted and named, for the reason in §13.2's last paragraph; the digest recheck before each exec still catches a swap made before it.
- File hosts (§12.3) and the launch path's own checks follow the same function, so they gain the same macOS `admin` allowance and caution. No other path check is loosened.

### 13.4 Acceptance criteria

- **AC-U3e-1.** On macOS, a component of mode `0775` whose group is id 80 named `admin`, with no ACL, passes, and the plan carries the caution line. Group not `admin`: refused. Mode `0777`: refused whatever the group.
- **AC-U3e-2.** On Linux (cfg-gated test), a `0775` component with any group is refused, as today.
- **AC-U3e-3.** Group identity is checked by id and name together, through an injected lookup in unit tests: (80, `admin`) passes; (81, `admin`), (80, `wheel`) and a failed lookup are refused.
- **AC-U3e-4.** A component that relies on item 3 and carries an extended ACL is refused (injected ACL probe in unit tests; one real `chmod +a` fixture in the macOS-only test, skipped where the runner cannot set it).
- **AC-U3e-5.** `--status`, `mcp --check` and doctor show the caution, not "unsafe", for the passed case, each tested.
- **AC-U3e-6.** The refusal text gains the plain cure line; existing tests that match the first line still pass.

### 13.5 Options considered

| Option | Test | Verdict |
| :-- | :-- | :-- |
| A. Allow `admin` group-write on macOS only (id 80 and name, no ACL), with a caution naming what is trusted (above) | AC-U3e-1 to -6 | **Recommended**: removes the refusal for every Homebrew Copilot; trusts the Mac's administrator accounts, said in the caution |
| B. Keep refusing; document the manual commands | none | Rejected: every Homebrew Copilot user hits a dead end at update time |
| C. Allow group-write when the component's owner is the user (any group) | a fixture with group `staff` | Rejected: on macOS `staff` holds every local user, including non-admins |
| D. Ask the operator per path, at a terminal, to accept | a TTY fixture | Rejected for now: adds a question each update for a case that has one right answer |
| E. Copy the verified program to a private folder and run the copy | a launch fixture | Rejected: closes the cross-account race, but a host CLI may find its own files beside it, and it changes how every host is launched |

### 13.6 Slice

| Slice | Content | Depends on |
| :-- | :-- | :-- |
| U3e | §13.2: the macOS `admin` allowance (id 80 and name, no ACL) in `path_is_safe`, the caution line in plans and `--status`, the refusal's cure line; AC-U3e-1 to -6 | none |

About 2-3 h. One commit with its own tracker file `tracker/074/U3e.md`.

### 13.7 Red-team read and what changed (2026-12-13)

A cross-family read (ask t_0026, served by openai gpt-6.2-sol through Copilot, strategist seat, run by the 146 session from extracted pointers at fa3b034f697e) found no P0 and four P1/P2:

| Finding | Disposition |
| :-- | :-- |
| P1: group write is not sudo (no password needed); the name alone does not prove the local admin group; directory-service groups | fixed: id 80 **and** name `admin`, failed lookup refused; the caution now says what is trusted, and §13.2 states that it is not "already root" |
| P1: mode bits miss ACLs, so "only admin can write" is unproven | fixed: any extended ACL on a component relying on the allowance is refused (item 4, AC-U3e-4) |
| P1: the race can cross accounts, not only the same user | accepted and named (§13.3), with the reason; option E (run a private copy) considered and rejected |
| P2: CI cannot create real groups | fixed: injected group and ACL lookups for unit tests; one real macOS fixture, skipped where unavailable |

### 13.8 Not verified

- That every Homebrew prefix (`/opt/homebrew` on Apple silicon, `/usr/local` on Intel) uses group `admin`. The `/usr/local/Caskroom` case was seen on the operator's machine; `/opt/homebrew` is usually user-owned and not group-writable, and passes today.
- Whether a hosted macOS CI runner lets a test set an ACL (AC-U3e-4 skips the real fixture where it cannot; the injected probe still runs).

## 14. Amendment 074-A1 (APPROVED): host plugins and MCP servers (amends 074 §10.2 U1, §12.4)

**Status: approved** by the operator on 2026-12-16 (PR #1268, at `d28798c9`), in their words: "approve specs … 074-A1 (#1268), …" (one line that approved eleven amendments at once; the rest of it names the others). Recorded by the orchestrator in the host session that holds the operator's turn (`specs/135` §20.3), after the cross-family `red-team` read (gpt-6.2-sol) of this head cleared it. Companion to spec 006's amendment A7 (#1265); the A7.n numbers below are its sections.

> **Operator decision, 2026-12-16 (verbatim):** "choose the lower friction / higher capability options for any outstanding choices".
>
> Applied here:
> - the legacy `--only-newer` call exits 0 once the program is installed;
> - the spec 120 text is its own amendment, spec 120's amendment A1;
> - spec 006's amendment A7 and 074-A1 are two PRs;
> - the default path gets no new operator step (consent in A7.7, locks in A7.9);
> - removal capability is kept (074-A1 (c), below).
>
> Applied in v4 (2026-12-16, under the same words):
> 1. After a commit with a follow-up incomplete, the exit is 0 without `--status-exit` and 4 with it. Decided.
> 2. An interrupted `connect --update`: confirmed. Removal is narrowed to the old payload in the unattributable-interruption window, and one `connect --update` restores it.
> 3. A half-removed plugin tree: an open condition, to be verified at build. If a host does not skip a plugin directory without its manifest, the choice returns to the operator.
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

**Prerequisites.** Every unmerged reference names its PR and slice and has an interim rule.

| Reference | PR and slice | Until it merges |
| :-- | :-- | :-- |
| Exit matrix, status lines | #1265, S1 | `connect --update` returns its current code; no status lines. |
| Lock table (the `connections` lock) | #1265, S3 | The existing `connections.lock` is used, without a timeout change. |
| Caller contract | #1267, spec 120's amendment A1 | Not needed here. |
| Spec 062's amendment A2 diagnostics | PR #1264 (spec 062 §3.3.1, draft), slice S13a (project detection and startup resolution) | The notice (d) is not emitted. S8 starts only after S13a has landed or is rebased on. |

**a. Resumable, idempotent `connect <host> --update`.**
- The existing consent plan and phrase (`UPDATE <host> <plan-hash>`) are unchanged. Re-running the same command is the resume. No new command, flag or prompt.
- Every host step is already idempotent. The change is what happens on failure:
  - the run keeps going to the post-check where that is safe (it is read-only)
  - it writes a `pending_update` marker into the record, under the lock
  - it prints the A7.4 contract: `step 2 of 2 (copilot plugin update) failed: …`, `state: marketplace refreshed; plugin still 0.4.1`, `repair: delphi connect copilot --update (safe to repeat)`
- "Nothing is rolled back." is replaced by that contract.

**(b) Delivery manifest and progress.**

- **Delivery manifest.** Per host and root, Delphi writes `delivery-manifest.json` in its data directory. It holds:
  - the host;
  - the root's realpath and identity (device and inode);
  - the source (path, ref and the source tree's sha256);
  - for each payload file, the relative path, sha256 and mode;
  - the state `verified`.

  It is published by temporary file and rename, and only after Delphi has written every payload file itself (by temporary file and rename) and has read back each destination file by hash. Delphi never builds it from a scan of the tree.
- **Journal.** `pending_update` tracks progress only: which step has been done. It confers no removal authority, and a scan or two matching observations do not either. A concurrent host updater can produce matching hashes.
- **Removal authority advances only** when a new verified manifest is published. It never moves because of the journal, a retry or an observation.
- **After an interruption Delphi cannot attribute**, the old manifest is kept. Removal covers exactly the old-payload subset: files whose current sha256 equals a payload digest in the old manifest. A file that is in neither manifest is kept and listed with its path and the one command to remove it by hand. Plan and consent are unchanged: the existing consent plan applies.
- **Resume.** `connect --update` is idempotent. A rerun completes the update, publishes a new verified manifest, and restores full removal. This needs no new step.

**A host-produced payload becomes a delivery input only by verification against the release.** When a host's own command produces the plugin files, Delphi does not treat the tree as authoritative.
1. Under the `connections` lock and before running the host command, Delphi snapshots the verified plugin tree. It opens the recorded root and walks it with no-follow on every component, regular files only. Each file's path and digest are recorded. A file whose digest is not the old manifest's, or that the old manifest does not list, is an operator edit. Delphi copies it to a durable conflicts directory in its data directory (temporary file, fsync, rename).
2. It runs the host command.
3. It reads the root again. A file whose path and digest equal the release's expected payload for that host (the plugin files this release ships) goes into the new manifest with that digest. The same bytes as Delphi's own payload carry no attribution question.
4. **Conflicts are reported from the snapshot, not from the final tree.** A snapshot edit is reported whether the host kept it, replaced it with other content, or replaced it with the exact release bytes. The report names the path and the saved copy. A file that differs and is not in the manifest is kept and listed as before.
5. The new manifest is published by temporary file and rename, with the directory fsynced, after the conflicts copies are durable.

The snapshot is limited to the plugin tree. A symlink or a device change anywhere is skipped and listed. A cap on the file count and the total size is a constant set at build. Above it the update stops before running the host command, with the named repair.

A host's row in the host table carries `delivery_input: release-payload` once this is specified for it. Until a host's row says so, `delivery_input` is `none`: removal stays narrowed to the old manifest for that host.

**AC-11 (rewritten).** For an interruption at each point (before the first write, between files, after the last write and before the manifest, after the manifest and before the journal is cleared), `connect --remove` removes exactly the files that match the manifest that is current at that point, keeps and lists the rest, and never removes a file only because the journal names it.

| Interrupted | Removal covers |
| :-- | :-- |
| Before the first write | all of the old payload |
| Between files | the old payload that is unchanged |
| After the last write, before the manifest | the old payload that is unchanged |
| After the manifest, before the journal clear | the new payload |

**Tests.** The table above, driven by crash injection. A host writer that changes a file to match the new payload mid-update: the file is not removable until the new manifest is published. A rerun after each interruption publishes the manifest. The host replaces an edited file with the exact release bytes: the edit is reported with its copy. A symlink in the tree is skipped. A tree above the cap stops before the host command.

**(c) Removal.**

- **Binding.** Removal is bound to the manifest's recorded root (realpath and identity), source and payload paths. The consent plan and the shared-marketplace check run first, unchanged.
- **Confinement.** Each path is opened by walking from the root with `openat` and no-follow on every component. A symlink or a device change anywhere is skipped and listed.
- **Check-and-remove.** For each payload path:
  1. Open the file without following links and hash it from the descriptor. Record its device and inode.
  2. If the hash differs from the manifest, keep it and list it.

  **Removal is decided for the whole tree before anything is unlinked.**

  1. **Plan.** Verify every payload path (confinement, hash). Decide the outcome:
     - the manifest file is removable: `remove`;
     - the manifest file is kept and the host table has a file-preserving disable: run it and verify it with the host's own status check. If the disable fails or cannot be verified, the outcome is `stop`.
     - the manifest file is kept and there is no disable: `stop`.
  2. **Stop uses the verified restore.** Nothing was unlinked. Every moved file goes back under the verified-restore rule ("Before the commit point", below), the same rule that pre-commit crash recovery uses: other files first with no-replace renames, and the manifest last, only after every other required path is verified back. The kept files are listed with the one manual command.
  3. **Move (reversible).** Journal each move, then rename each removable file into `<root>/.delphi-removing/<run>/`, manifest first.
  4. **Commit point, with a fresh proof.** Immediately before publishing `decision`, Delphi checks again, in the same hold of the lock:
     - `remove`: the manifest has left the live tree. It is not at its path, and its quarantine copy is in place; or
     - `disable`: the host's status check, run now, shows the registration disabled.

     If the proof fails, the decision is `stop` and the tree is restored under the verified-restore rule (step 2). A plan older than this check is not trusted.
  5. **Unlink (irreversible).** Re-hash and recheck every quarantined file as before. Unlink those that are unchanged. Restore or keep the others and list them.
  6. After the other files, remove the empty directories Delphi created, deepest first. A directory that holds anything else stays.

  **Recovery is one rule by phase.**
  - **Before the commit point:** restore under the verified-restore rule: other files first, with no-replace renames. A no-replace rename that finds the name taken reports it and keeps the copy. **The manifest is restored last, and only after every other required path has been verified back.** If any path is not verified, the manifest stays in quarantine, and Delphi runs the file-preserving disable and verifies it. The report lists the paths. If no disable exists, or the disable fails or cannot be verified, the report says exactly that: the manifest is in quarantine, the registration state is not verified disabled, and it prints the one manual command. It never reports "verified disabled" without the host's status check. This applies to a normal `stop` (step 2) and to recovery alike.
  - **After the commit point:** finish the removal. If the decision was `disable`, the registration stays disabled.

  **Exception for the manifest.** The "restore or keep" rule for quarantined files does not apply to the manifest. After the commit, the manifest is never restored. Before it, it is restored only under the verification above.

  The phase is read from `decision` in the removal journal, and a journal without `decision` is "before".

  The removal journal is `removal-journal.json` in Delphi's data directory. `.delphi-removing/<run>/` is a directory Delphi created, so it is removed when empty at the end. If it is not empty it stays, and `doctor` reports it.

  The quarantine rename and the rechecks narrow the race. They do not close it (see below). A platform without a no-replace rename skips the path with a message, and removal on that platform is manual.

  **What this does not exclude.** A writer that already holds the file open can still write to it before the last check. This cannot be excluded from outside the host. The final unlink comes as late as possible and only after a recheck, so the remaining window is small and only affects a host that writes a plugin file while the operator removes it. A file that cannot be safely unlinked is kept and listed.

- **Deregistration.** Immediately before running any host deregister command, in the same lock hold, Delphi rechecks that no file was kept, no move failed and no quarantine copy is unresolved (and, for the manifest, the proof of step 4 still holds).
  - If the recheck passes, it runs the host's deregister.
  - If it fails, or if the host has only a destructive deregister, it runs the file-preserving disable and verifies it. If there is none, it leaves the registration and prints the manual command, with the path and what was kept.

  A deregistration failure after the commit keeps the decision, finishes the unlinks and reports the registration as present, with its one command. Delphi does not claim that a failed deregistration touched no files, because the host command may have changed the host's own state.
- **No capability loss.** `connect --remove` still removes everything Delphi delivered that is unchanged. A file someone else changed is kept and named.

**Tests.**
- A symlink at the root, at a middle component and at the file.
- A file swapped for another during the check (by a hook between hash and rename): restored or skipped.
- A competing writer that changes content after the rename.
- A retained file with a deregister command that is not file-preserving: the registration stays and no file is lost.
- The manifest file removed first, and a crash after it.
- The consent and shared-marketplace paths unchanged.
- A writer that changes a file after the quarantine rename: the file is restored or kept.
- A crash after the rename: recovery restores or reports it.
- A kept manifest with no disable command: no dependent file is removed.
- A kept manifest with a disable command: the rest is removed.
- `doctor` reports a stranded quarantine.
- A crash after each move and before the commit point: the tree is restored whole, with the manifest last.
- A crash after the commit point: the removal is finished.
- A disable command that fails: `stop`, nothing removed.
- A disable that succeeds but is not verified: `stop`.
- A kept manifest with a successful, verified disable: the other files are removed and the registration stays disabled.
- The manifest move fails, so the proof fails, the decision is `stop` and the tree is restored.
- A disable that was verified in the plan but is not verified now gives `stop`.
- A deregistration fails after the commit, so the removal finishes and the registration is reported with the command.
- A kept file means the destructive deregister does not run.
- A crash after the commit never restores the manifest.
- A `stop` (step 2) with one path that cannot be restored: the manifest stays in quarantine. With a verified disable the report says disabled. With no disable, or an unverified one, the report states the registration is not verified disabled and prints the manual command.
- A restore where one required path cannot be returned: the manifest stays quarantined and the registration is disabled, confirmed by the host's status check (otherwise the report says it is not verified disabled). A restore with every path verified: the manifest comes back last.
- A kept file at the recheck means no destructive deregister. A host with only a destructive deregister and a kept file leaves the registration with the command. A failed deregister after the commit finishes the removal.

**(d) Skew notices.**

The startup stderr and the `session_brief` notice use this fixed text, with no version, path or host name:

"delphi: the plugin copy is older than this program. Run `delphi connect --status` to see which host and the update command."

`connect --status` names each host and the exact update command for it. The notice never guesses a host.

- `doctor` and `connect --status` may show versions, only after strict parsing: ASCII `^[0-9]{1,4}\.[0-9]{1,4}\.[0-9]{1,4}$`. Anything else shows "unknown".
- A changed inode proves replacement, not upgrade. The notice is based on versions, not on inodes.

**Tests.** The negatives of v3 (a long manifest, control characters, no path, no host). The notice names `connect --status` and no update command. Spec 062's amendment A2 diagnostics stay separate.

**e. Never run `connect --update` automatically.** The terminal question of §12.4 and the consent plan stay the only way. A non-terminal run prints the command and does not run it. This keeps the authority rule and adds no step.

**Acceptance criteria** (moved from spec 006's amendment A7, A7.11):

- **AC-12.** `doctor` shows *plugin behind* as `info` with no exit change. It shows *plugin ahead* as `warn`.
- **AC-13 (replaced).** The skew texts are the fixed ones above. Negative tests: a malformed or hostile plugin version, a path or newline in metadata, an ambiguous host, an inode change with an older file (a downgrade or `--rollback`), and a rebuilt file with the same version each produce only the fixed text or nothing, never a path or raw metadata. spec 062's amendment A2 diagnostics and skew text never mix.

**Tests** (moved from A7.12; the `doctor` line restored from v1):

- **Connect.** A fake host CLI with a failing second command, a concurrent writer that changes the copy between a command and its observation, and an interruption between each write.
- **Skew.** The negatives of AC-13; a test that the notices are the fixed constants.
- **`doctor` / `mcp`:** the skew classes (AC-12).

**Coordination with spec 062's amendment A2** (moved from A7.14):

Spec 062's amendment A2 changes how `Server::new` finds its project in `mcp_host.rs`. S8 touches the same startup path and must not change project resolution.
- The skew check runs **before** project resolution and reads no project state.
- It uses its own stderr line and its own sentence, separate from any A2 notice.
- S8 starts only after A2 is approved and its slice has landed or been rebased on.
- If A2 adds a startup banner, the two share one writer, not two.

**Slices** (from the v3 table, with the v4 changes; S9, the shared crash-injection harness, stays in spec 006's amendment A7):

| Slice | Content | Hours |
| :-- | :-- | --: |
| S7 | `connect --update` (resumable, pending record, per-file payload store); v4 delivery manifest and interruption rules (+4), check-and-remove, confinement and deregistration (+4); v4.2 host-produced payload and the conflicts copy (+4), quarantine journal, recheck and recovery (+3), the manifest stop rule (+1); v4.3 the snapshot (+1), the tree-level decision and recovery (+2); v4.4 the phase rule (+0.5), the fresh proof and the deregistration rule (+1.5); v4.5 the manifest restore rule and the single deregistration rule | 34 |
| S8 | Skew notices, `doctor` | 4 |
| **Total** | | **38** |
