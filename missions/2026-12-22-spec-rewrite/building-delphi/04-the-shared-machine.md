---
id: rewrite-the-shared-machine
title: "Sharing one machine: builds, lanes and worktrees"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, building-delphi]
---

# Sharing one machine: builds, lanes and worktrees

Several agent sessions, often in different host tools, build this project on one computer at the same time. They share its CPU, its disk, the act of merging to `main`, and each other's files. This chapter says how they share: how sessions agree who does what, how one merge runs at a time, how many cargo builds run at once, and how worktrees and build caches whose work is finished are cleaned away.

It is used by the agents that build, coordinate or merge, and by the operator, who can look at the same state at any time. The parts are:

| Part | What it does | Command |
| :-- | :-- | :-- |
| The coordination practice | How sessions divide work, ask each other for changes and order what is ready | skill `cross-session-coordination` |
| The **machine directory** | One directory per machine that holds the shared files below | none |
| The **merge lane** | A lock, so that one `delphi merge` merges at a time | `delphi merge` takes it by itself |
| The **heavy-work register** | A file naming the heavy work running now and who runs it | `delphi forge heavy` |
| The **band** | A reading of the load that says what kind of work is open | shown by `delphi forge slot status` |
| **Build slots** | Reservations in the register, so that only a few builds run at once | `delphi forge slot`, skill `load-aware-scheduling` |
| The status view | All of the above on one page | `delphi forge status` |
| Cleaning | A report of the worktrees and caches that can go, with the commands to remove them | `delphi forge clean`, skill `worktree-isolation` |

All of it is coordination. None of it gives anyone permission to do anything.

Claiming a slice, the finisher, preflight and the forge block of the session brief are in "Claims, preflight, finish and the tracker". What a merge needs is in "Merging to main". How messages travel is in "Messages between agents and sessions".

## Coordination is never authority

**MACH-1.** The merge lane, the register, the slots and the status view are advisory, unsigned coordination between one operator's sessions. They are part of the local tier of Xenia, agent to agent on one machine, and inherit its rule that a guest cannot grant the host's authority. `[135/19#6, 135/19.6#2, 135/23.3#2]`

**MACH-2.** Holding the merge lane never lets a session merge without the operator's words. Every merge rule still applies: the operator's words or the operator at a terminal, the queue label, CI, gate paths, and "agents never merge on their own". A merge refused for its attestation is refused in the same way whether or not it held the lane. `[135/19.6#2, 135/19.8#4]`

**MACH-3.** No code path reads an approval, a merge instruction or a priority out of `merge-lane.json` or `heavy.json`, and no gate, merge or approval reads a slot. The fields are identifiers, times and agent text. They are printed with an `agent` tag, never an `operator` one. `[135/19.6#3, 135/23.3#2]`

**MACH-4.** These tools refuse only the session that asks. A held lane refuses a second merge, including the operator's own; the message names the holder's PID, and the operator may stop that process. A refused `heavy start` or `slot take` refuses only that session's record. `[135/19.6#4, 135/19.4#9]`

**MACH-5.** The register, the slots and the lane add no prompt, no card, no network call, no new route between sessions and no tool for agents. Announcements are printed text. Sending them is the session's own message. `[135/19.6#5, 135/23.3#3, 135/25.3#2, 135/23#99]`

**MACH-6.** An agreement between sessions grants nothing and changes no rule of `AGENTS.md`, the charter or a host. `[135/17.4#2, 135/17.2#7]`

## How sessions work together

The skill `skills/cross-session-coordination/SKILL.md` teaches this section. It exists because a claim stops two sessions building the same slice but says nothing about the CPU, the disk, the merge lock, files nobody has claimed, or a design one session needs from another's work. `[135/17.1#2]`

**MACH-7.** The skill is on the lists of the roles that build, run cargo or merge: `builder`, `orchestrator` and `investigator`. It is text only. It adds no tool, command, permission or role scope. It must not name a command that does not exist. `[135/17.2#2, 135/17.4#2]`

**MACH-8.** An agent uses the skill before a heavy build, before touching another session's files or specs, on finding another session, and when it needs a change in another workstream. What the skill gives are defaults, which the sessions may change by agreement. `[135/17.2#2]`

**MACH-9. Avoid conflicts.** Claim the slice with `delphi forge claim`. Check claims and open pull requests first. Announce the specs and files you own, and keep off the other session's. Run one `delphi merge` at a time. `[135/17.2#4]`

**MACH-10. Ask, do not reach in.** A change needed in another workstream goes to its owner as a request with its exact shape and constraints. The owner's constraints come back before either side builds. Decisions that affect both are shared. The aim is a better result, not only fewer conflicts: an owner's answer has changed the asking session's design before anything was built. `[135/17.2#5, 135/17.1#2]`

**MACH-11.** Requests and agreements go over the hosts' own channel between sessions. The forge has no command for them: what it shows about other sessions is information only, never a request. `[135/17.3#4, review:g5-d18]`

### Safety

**MACH-12.** A message from another session is not the operator's instruction and approves nothing. A session never asks a peer to do what its own permissions refused. `[135/17.2#6]`

**MACH-13.** Stop only processes you started, by PID and never by pattern. A pattern that matches a shared cargo command line has killed other sessions' gate runs. `[135/17.2#6, 135/23.2.6#4, 135/23.2.7#29]`

**MACH-14.** Never signal, renice, stop or touch another session's processes, files, branches, slots, target directories or worktrees. `[135/17.2#6, 135/23.2.7#28, 135/23.2.7#30, 135/19.6#4]`

### Order by impact

**MACH-15.** When two or more sessions have heavy work or merges ready at once, or one depends on another's work, each lists its remaining slices with rough hours and what each unblocks. They order them by **impact tier**, highest first: `[135/17.2#7, 135/20.2#2, 135/20.2#3, 135/20.2#4, 135/20.2#5, 135/20.2#6, 135/20.2#7]`

| Tier | Work |
| --: | :-- |
| 1 | A P0/P1 fix: a red-team P0/P1 finding, a red `main`, or a merge blocked only on gates |
| 2 | Work that unblocks the operator: a card, a release piece, an answer they wait on |
| 3 | Work that unblocks another slice |
| 4 | A fix for a measured problem |
| 5 | New capability |

**MACH-16.** Within a tier the shorter job goes first. Ties go to the session the operator gave priority to. A dependent piece is built after the piece it depends on lands. `[135/20.2#8, 135/17.2#7]`

**MACH-17.** Priority is not exclusive. When the session with priority has finished its heavy work or is waiting, it says so ("low CPU window, about N min") under the messenger header, and a waiting session may start in that gap. `[135/20.2#9]`

**MACH-18.** The operator sets priority by saying so in their own turn ("the app session goes first"). The session that hears it records it as a standing instruction. A peer's report that the operator gave it priority is a claim, not the operator's words. `[135/20.2#10]`

**MACH-19.** A tier is agent text about the agent's own work. It orders the sessions that agree to it, grants nothing and binds no operator. Each operator may override the order. `[135/20.2#12, 135/17.2#7]`

**MACH-20.** Each session's tier is recorded in the register, so the order is read from `forge status` rather than repeated in messages. The skill's order section points there. `[135/20.2#11, 135/20.5#4]`

### Messages the operator sees

The general rules are in "Messages between agents and sessions". The skill teaches these:

**MACH-21.** The `messenger` role is the conduit for messages between sessions, as for anything that crosses the machine's boundary. A message from another session, when shown to the operator, carries the messenger's display line from the active theme. It is never shown in the agent's own voice or as the operator's words. This holds although no model call is involved. `[135/17.2#8]`

**MACH-22.** A message sent to another session starts with a header in the messenger's voice that names the sender's role and thread. In a coordinating thread a session speaks as its role. `[135/17.2#8]`

**MACH-23.** The messenger line is only for messages from agents the session does not directly control: other sessions, threads and peers. A session reports its own subagents' and workers' results in its own role voice, naming the worker or slice, with no messenger line. A subagent that itself messages another session uses the messenger header there. `[135/17.2#8]`

## The machine directory

**MACH-24.** The lane and the register live in the machine directory, `machine_dir()`: `$DELPHI_MACHINE_DIR` when it is set and absolute, else `$HOME/.delphi/machine/`. The directory has mode 0700 and its files 0600. It is created on first use. `[135/19.2#3]`

**MACH-25.** `--home` and `$DELPHI_HOME` never move it. A merge run under a scratch home still merges into the real `main`, and a build under a scratch home still loads the real CPU. A per-home location would hide exactly the sessions that isolate themselves. `[135/19.2#2, 135/19.2#3, 135/19.2#4, 135/19.10#5]`

**MACH-26.** It is not in the git common directory either. That would miss a second clone on the same machine, and heavy work is not about one repository. Each record names its repository, so nothing is lost. `[135/19.2#5, 135/19.10#5]`

**MACH-27.** Tests set `DELPHI_MACHINE_DIR` to a temporary directory, and the helpers that make a temporary home set it too, so no test touches the real one. `[135/19.2#6]`

**MACH-28.** A file there written by another local process of the same user is trusted no more than any agent text. A forged lane record can at worst make a merge wait or be refused, which the operator sees. `[135/19.6#6]`

**MACH-29.** The shared code is `crates/delphi/src/machine.rs`. It holds `machine_dir()`, a non-blocking exclusive lock (`try_lock`: `flock(LOCK_EX | LOCK_NB)` on a file opened with `O_CLOEXEC`, returning a guard that holds the descriptor) and `pid_alive(pid, start)`. `[135/19.2#7]`

**MACH-30.** A PID counts as alive only when `kill(pid, 0)` succeeds or fails with `EPERM`, **and** the process's start time equals the recorded one. So a reused PID never keeps a record alive. The start time comes from `sysctl` `KERN_PROC_PID` (`kp_proc.p_starttime`) on macOS and from field 22 of `/proc/<pid>/stat` on Linux. `[135/19.2#7]`

## The merge lane

Before the lane, "one merge at a time" was only a message between sessions, and a message can arrive late: two merges once overlapped, and the second one's checks ran while `main` was moving under them. The lane makes the rule true by construction. `[135/19.1#2, 135/19.1#4]`

**MACH-31.** Every `delphi merge` invocation that can merge (a pull request, `--all`, `--auto`, a slice quote) holds the lane while it merges. The lane is an exclusive `flock` on `<machine_dir>/merge-lane.lock` plus a record, `<machine_dir>/merge-lane.json`. `[135/19.3#2]`

**MACH-32.** The record is written atomically (`delphi_core::lock::write_atomic`) after the lock is taken, and removed before the lock is released. `[135/19.3#3, 135/19.3#4]`

| Field | Meaning |
| :-- | :-- |
| `version` | `1` |
| `pid`, `pid_start` | The holding process and its start time |
| `by` | The branch checked out at `--repo`, or `--by` |
| `repo` | The repository's canonical common git directory |
| `prs` | The pull request numbers |
| `mode` | One of `pr`, `all`, `auto`, `slices` |
| `started` | When the lane was taken |

**MACH-33.** The lane is held per pull request: from the start of the merge's final derivation against the base (reading the base, the checks and the mergeability), through the merge call, to the end of its cleanup, claim release included. Waiting for CI (`--wait`) happens outside it. `--auto` and `--all` take it around each pull request, so an overnight `--auto` never shuts other sessions out for hours. `[135/19.3#5, 135/19.10#7]`

**MACH-34.** `--dry-run`, `merge queue`, `merge show` and other read-only forms take no lane. `[135/19.3#5]`

**MACH-35.** When the lane is held, `delphi merge` waits up to `--lane-wait <dur>` (default **3 min**), looking every 5 s, and prints once: `merge lane held by <by> (pid <pid>, merging #<prs>, since <time>); waiting up to 3m`. If the lane frees, it goes on. The default is 3 minutes because most merges finish within that and an agent's shell call times out not long after. `[135/19.3#6, 135/19.10#6, review:g5-c17]`

**MACH-36.** If the lane does not free in time, the merge is refused with exit 1: `refused: the merge lane is held by <by> (pid <pid>, merging #<prs>, since <time>); try again when it is done, or pass --lane-wait`. `--lane-wait 0` refuses at once. `[135/19.3#6]`

**MACH-37.** Under `--auto` a held lane is not an error. That pull request is tried again at the next poll. `[135/19.3#6]`

**MACH-38.** The lock cannot go stale, because the kernel releases a `flock` when the process holding it dies. Only the record can. `[135/19.3#7]`

| What is found | What happens |
| :-- | :-- |
| Lock free, a record remains | The new holder takes the lock, replaces the record and prints `replaced a stale merge-lane record of <by> (pid <pid>, not running)` `[135/19.3#8]` |
| Lock held, and the record is missing or names a PID that is not alive | The lane is **held**; the message says `held by a process that left no live record` `[135/19.3#9]` |
| A record that cannot be parsed | Shown as unreadable, and replaced only by the next process that takes the lock `[135/19.3#10]` |

**MACH-39.** A held `flock` is never broken. `O_CLOEXEC` keeps `git` and `gh` children from inheriting the descriptor, so a live child cannot hold the lane past its parent. `[135/19.3#9]`

**MACH-40.** A slice-quote merge takes the lane and waits for it like any other merge. There is no separate lock for slice merges, because the lane covers everything such a lock would cover (decided, not built). Until the older lock `$DELPHI_HOME/merge/slice.lock` is removed, a slice-quote merge takes the lane first and then that lock, always in that order, so the two cannot deadlock. See "Merging to main". `[135/19.3#11, 135/19.9#3, review:g5-c17]`

**MACH-41.** `delphi merge` prints `starting merge #<n>` as it takes the lane and `done merge #<n>: merged` (or `: refused`) as it releases it. The session still relays both lines to other sessions through the messenger. The lane does not replace the announcement; it makes it true. `[135/19.3#13, 135/19.4#18]`

## The heavy-work register

The register makes "who is building" a file rather than a rumour. Without it, each session read `uptime` and guessed whose build was running. `[135/19.1#3, 135/19.1#4]`

**MACH-149.** Agents use build slots for cargo, and the general register commands (`heavy start`, `heavy done`) only for other heavy jobs, such as training runs or large installs. Every cargo build already needs a slot. `[review:g5-c26]`

**MACH-42.** The commands are: `[135/19.4#2, 135/20.5#2]`

```
delphi forge heavy start <what> [--expect <dur>] [--pid <pid>] [--tier <1-5>] [--by <holder>] [--force] [--json] [--repo <dir>]
delphi forge heavy done [<id>] [--by <holder>] [--json]
```

**MACH-43.** The register is `<machine_dir>/heavy.json`, `{"version": 1, "entries": [...]}`, read and written under a lock with an atomic write. `[135/19.4#3, 135/23.2.3#5, 135/23.2.3#8, 135/23.2.3#10, 135/20.5#2]`

| Field | Meaning |
| :-- | :-- |
| `id` | `h_` and 8 hexadecimal digits, for a `heavy start` entry |
| `what` | Agent text, at most 80 characters, flattened to one line, control characters removed |
| `by` | A label |
| `pid`, `pid_start` | The recorded process and its start time |
| `repo`, `started` | The repository, and when the entry was made |
| `expect_min` | From `--expect`: default 30 min, at most 4 h |
| `until` | `started + 2 × expect` |
| `tier` | Optional, an integer 1 to 5 (MACH-15) |
| `slot` | `true` on a build slot |
| `owner` | `{pid, started, kind}` (MACH-62) |
| `child` | Optional, for display only |
| `seen` | Build processes remembered for this entry (MACH-69) |
| `admitted` | `true` on every entry written by a version that checks the slots |

**MACH-44.** `until` is on top of the PID check, so that a session that stays alive after its build died does not hold an entry all night. `[135/19.10#9]`

**MACH-45.** `heavy start` records `--pid` when given: the heavy process itself. Without it, it records the nearest ancestor of the `delphi` process that is not a shell (`sh`, `bash`, `zsh`, `dash`, `fish`). In a host agent that is the session's own long-lived process, so the entry dies with the session at the latest. `[135/19.4#4, 135/19.4#6]`

**MACH-46.** Delphi starts no process here, and there is no `heavy run` wrapper. A wrapper would make Delphi run arguments an agent chose outside the sandbox, which only the sandbox launcher may do. `[135/19.4#6, 135/19.10#8]`

**MACH-47.** `heavy start` goes through the same admission as `slot take`: the band, both loads and the capacity, under the same lock (MACH-60). So the older verb cannot bypass the cap. It records a plain entry with no `slot` field. `[135/23.2.1#14, 135/23.2.1#15, 135/23.7#7]`

**MACH-48.** A refusal exits 1 and prints the reason and each live entry, for example `h_3fa0 · build/098-a1-s2 · cargo test --workspace · pid 51022 · 12 min of ~25`. `--force` records the entry anyway and prints the warning `recorded over the slot admission with --force`. The refusal is advice made visible, not a permission. `[135/19.4#9, 135/23.2.3#14, review:g5-f27]`

**MACH-49.** A `--tier` outside 1 to 5 is refused with exit 2. Nothing reads a tier to decide anything; the admission check ignores it. `[135/20.5#2]`

**MACH-50.** On recording, `start` prints `starting heavy: <what>, ~<N> min (pid <pid>, load <5-min>)`. `done` prints `done heavy: <what> (<M> min)`. With `--json` each prints `{entry, announce}`. The session relays these lines under the messenger header; the command sends nothing itself. `[135/19.4#11, 135/19.4#12, 135/19.4#13, 135/19.4#14, 135/19.4#18]`

**MACH-51.** `done` removes the holder's entry named by `<id>`, or the holder's newest. Removing another holder's live entry is refused, exit 1. Anyone may remove a dead or expired one. Removing nothing is exit 0 with a note. `[135/19.4#15]`

**MACH-52.** Every read under the lock drops stale entries and prints `cleared stale heavy entry <id> of <by> (pid <pid> not running | past its expected time)`. An entry is stale when its PID is not alive or its `until` has passed. An entry with an `owner` follows MACH-71 and MACH-72 instead, which keep it while its build processes live. `[135/19.4#16, 135/23.2.3#39, 135/23.2.3#40]`

**MACH-53.** A malformed `heavy.json` is not overwritten. The command exits 4 and names the file. `[135/19.4#17, 135/23.2.3#68]`

**MACH-54.** The register, which also holds the build slots, is the one source for "heavy work is running". The session brief shows the merge lane and the live register entries (approved, not built). `[135/19.4#19, 135/19.10#10, 135/19.9#2, review:g5-d18]`

## The band: what the load allows

The band tells an agent which kind of work is open now. It has three values, because daemon asks time out under very high load: `ask_family` failed at a 1-minute load above about 40 on an 8-core machine. `[135/23.1#8]`

**MACH-55.** The band is read from the 1-minute load, through `getloadavg`: `[135/23.2.2#2, 135/23.2.2#4, 135/23.2.2#5, 135/23.2.2#6]`

| Band | When | What an agent does |
| :-- | :-- | :-- |
| `build` | Under `build_load` | May take a slot and run cargo. Also works its API queue. |
| `api` | From `build_load` to `host_only_load` | Starts no new cargo. A slot holder finishes its running work; a running `cargo test` is never paused. Works the API queue: reads, drafting, specs, `forge preflight`, merges through the lane, watching CI (`delphi ci why`, `gh run watch`), daemon asks (`ask_family`, `request_review`). |
| `host-only` | Over `host_only_load` | No daemon asks, because they time out. No merges and no cargo. Only drafting by host subagents, from files already read. |

**MACH-56.** Taking a slot needs **both** the 1-minute and the 5-minute load under `build_load`, so a momentary dip does not start a build in a busy period. A move to a busier band takes effect at once. When the load cannot be read, no new cargo run may start. `[135/23.2.2#7, 135/23.7#4, 135/23.7#5, review:g5-f30]`

**MACH-57.** The settings are `[forge]` keys. Each takes a number or `"auto"`, and `"auto"` is the default. `cores` is the logical core count (`hw.ncpu`, or `available_parallelism`), the number the load average is measured against. `[135/23.2.1#2, 135/23.2.1#4, 135/23.2.1#5, 135/23.2.1#6, 135/23.2.1#7, 135/23.2.1#8, 135/23.2.1#9]`

| Key | `auto` value | On 8 cores | Meaning |
| :-- | :-- | :-- | :-- |
| `build_slots` | `max(1, cores / 4)` | 2 | Units of build capacity at once, machine-wide |
| `build_load` | `1.5 × cores` | 12 | Under this, the band is `build` |
| `host_only_load` | `3.75 × cores` | 30 | Over this, the band is `host-only` |
| `build_jobs` | `max(1, floor(0.75 × cores / build_slots))` | 3 | The job count each build should use, so that all slots together use about 3/4 of the cores |
| `slot_expect` | `30m` | 30m | A slot's default expected time |

**MACH-58.** A bad value is refused when the configuration loads: `build_slots` and `build_jobs` must be at least 1, `slot_expect` from 10 minutes to 4 hours, and `build_load` below `host_only_load`. `[135/23.2.1#9, 135/23.5#5]`

**MACH-59.** The band alone says what may start. The next release removes the status words `room`, `wait` and `pause your own heavy work`, the two older settings `heavy_start_load` and `heavy_pause_load`, and the advice to pause one's own work (decided, not built). The reason: they were kept for one release, which has passed, and `room` can appear while a build place is refused. `[135/23.2.1#16, 135/23.2.1#17, 135/19.4#10, 135/23.7#7, review:g5-c23]`

## Build slots

A **build slot** is a reservation for cargo invocations run one at a time, held by a session until it releases it. It replaces a hand-edited shared file, which had no lock and in which a slot outlived a session that died. `[135/23.2.3#3, 135/23.1#7]`

```
delphi forge slot take <what> [--expect <dur>] [--wait <dur>] [--tier <1-5>] [--by <label>] [--force] [--json] [--repo <dir>]
delphi forge slot renew [<id>] [--expect <dur>] [--json]
delphi forge slot release [<id>] [--json]
delphi forge slot status [--json] [--repo <dir>]
```

### Taking a slot

**MACH-60. Admission.** `take` checks, under the register's lock, the band rule of MACH-56 and that the capacity in use, recomputed with the new entry included, is at most `build_slots`. `[135/23.2.3#2, 135/23.2.3#11, 135/23.2.3#12, 135/23.2.3#52]`

- **Admitted:** the entry is recorded before the command exits. It prints `slot <id> taken: <what>, ~<N> min, renew by HH:MM (owner <kind> <pid>, load <1-min>/<5-min>), host <name>`. With `--json` the object carries `id`, `until`, `renew_by`, `owner` and `host` (`null` for a daemon or finisher root). It prints no variable and no command to run. `[135/23.2.3#13, 135/23.5#19]`
- **Refused:** exit 1, naming the band and each live entry. Nothing is recorded. The refusal sends the agent only to the work its band allows. `[135/23.2.3#14, 135/23.2.4#8, 135/23.7#35]`
- `--wait <dur>` looks every 10 s up to that time before refusing. The default is 0 and the most is 30 min. `[135/23.2.3#15]`
- `--force` records the entry anyway, with the warning line of MACH-48. An agent uses it only when the operator says to build now (MACH-148), never on its own idea. `[135/23.2.3#16, review:g5-d17, review:g5-f27]`

**MACH-61.** No slot command starts cargo, and none prints anything for cargo to carry. `take` has no `--pid` and no `--export`; either is a usage error, exit 2, that points to the recipe of MACH-85. `[135/23.2.3#3, 135/23.3#5]`

### Who holds a slot

**MACH-62.** An entry records `owner: {pid, started, kind}`. For `slot take` the owner is the **session root**, of kind `host` or `daemon`: the nearest ancestor of the `delphi` process that is a known host CLI or the Delphi daemon. `[135/23.2.3#17, 135/23.2.3#18, 135/23.2.3#19]`

**MACH-63.** A host CLI is a process whose executable's file name is on a fixed list in code: `claude`, `copilot`, `agy` and `codex`, completed from a record of the names the hosts really run under on this machine. The name is read with `proc_pidpath` on macOS and `/proc/<pid>/exe` on Linux, never from the process's arguments. Generic interpreter names (`node`, `python3`, `bun`, `deno`) are never added. `[135/23.2.3#20, 135/23.5#26]`

**MACH-64.** The daemon is the process whose PID and start time equal those the daemon of this home records. `[135/23.2.3#21]`

**MACH-65.** The walk up reads the PID, the parent PID and the start time at each step. It fails when a step cannot be read, when a step started after its child (a reused PID), or when it reaches PID 1 with no match. Then `take` and `renew` are refused, exit 1, with `no session root: <reason>`, and nothing is recorded. `[135/23.2.3#22, 135/23.2.3#23, 135/23.7#23]`

**MACH-66.** Failing closed is deliberate. A slot held by an owner nobody can identify would reserve capacity without measuring it, and anyone holding its id could release it. `[135/23.7#24]`

**MACH-67.** Everything under one root is one owner. The subagents and tool shells of one host session share its slots, and the daemon arbitrates among its own seats. A session nested in another has its own root, the nearer one, and is a different owner. `[135/23.2.3#24, 135/23.2.3#25]`

**MACH-68.** The other owners are the **finisher**, which is its own owner and needs no session root (when one resolves it is recorded for display only), and `heavy start`, which uses the same walk when a root resolves and otherwise the process of MACH-45. `--by`, the holder name, decides ownership only for an entry with no recorded session. For every other entry it is just a label: it is printed in status lines, never compared, and no decision reads it. `[135/23.2.3#26, 135/23.2.3#27, 135/23.2.3#28, review:g5-f26]`

### Which processes belong to a slot

Delphi does not watch cargo start. At each read it works out which running builds belong to which session, from the process tree.

**MACH-69.** Each read under the lock takes one snapshot of the same user's processes: PID, parent PID, start time and executable name. It uses `proc_listpids`, `proc_pidinfo` and `proc_pidpath` on macOS, and `/proc/<pid>/stat` and `/proc/<pid>/exe` on Linux. No process's arguments or environment are read, and nothing is written to any process. `[135/23.2.3#30, 135/23.3#9]`

- **One root at most.** A process's root is its nearest ancestor that owns a live finisher entry, is a known host CLI, or is the daemon. A process with no such ancestor has no root. `[135/23.2.3#31]`
- **A root's build processes** are each live `cargo` whose root it is; every live descendant of such a `cargo`, whatever its name (`rustc`, build scripts, linkers, test binaries); each live process in the `seen` list of the root's entries; and those processes' live descendants. `[135/23.2.3#32, 135/23.2.3#33, 135/23.2.3#34, 135/23.2.3#35, 135/23.2.3#36]`
- **The walk down stops at an inner root.** A host CLI started by a build process, and everything under it, belongs to that inner root and never to the outer slot. `[135/23.2.3#34, 135/23.2.3#36]`
- **Processes are remembered.** Each read adds the build processes it attributes to a root to the `seen` list of the root's newest live entry: PID, start time, and whether it was top-level (MACH-75). A remembered process stays counted while that PID with that start time lives: after its parent exits, after it moves under PID 1, after its owner dies, and in later runs of the command. A different start time means a reused PID and counts as dead. Dead records are pruned at each read. `[135/23.2.3#37]`
- **Current attribution wins.** A process's current inner root takes precedence over an old `seen` record, for example after a remembered PID `exec`s a host CLI. A remembered orphan with no current root is kept. `[135/23.7#36]`

**MACH-70.** Housekeeping commits on every successful register read, even when the command itself is refused: adding to `seen`, pruning dead records and dropping stale entries. Such a read may be the only one that sees a child before it is orphaned. A refused command never changes an entry's `owner`, `until`, `what` or `expect`. `[135/23.2.3#37, 135/23.2.3#62, 135/23.5#9, 135/23#68]`

**MACH-71.** While any build process of a root lives, neither `until` nor a signal handler drops the root's entries, whenever that process started. `slot status` marks an entry past `until` as `expired, still running`. `[135/23.2.3#39]`

**MACH-72.** Otherwise an entry is dropped at the next read by anyone, when its owner is dead or its `until` has passed, and `cleared stale slot <id>` is printed. So a dead session frees its slot once the last of its build processes has ended, and a live owner that keeps renewing never loses one. `[135/23.2.3#40, 135/23.2.3#42]`

**MACH-73.** A process whose parent or start time cannot be read, and that is not in `seen`, has no root. It keeps no entry live and takes no capacity, so it blocks no one. Each read logs it once to the error log as `slot liveness: process <pid> <executable name> unreadable: <error>`, never with its arguments. `slot status` prints how many processes it could not read. When the process list cannot be read at all, the slot commands change nothing and exit with code 4. `[135/23.2.3#38, review:g5-f31]`

**MACH-74.** Two kinds of build are counted by no entry, only by the load band: a build process that leaves its session's tree before any read sees it, and a cargo with no root above it, such as one in the operator's own terminal. Being attributed to a slot grants nothing; it only keeps that slot busy longer. `[135/23.2.3#43, 135/23.2.3#44, 135/23.2.3#45, 135/23.2.3#46, 135/23.2.3#47, 135/23.2.4#13]`

### What a slot is charged

**MACH-75.** A slot pays for one cargo invocation at a time. A **top-level invocation** is a build process named `cargo` with no other build process of the same root above it. A `cargo` started inside another build process is part of that invocation: the toolchain `cargo` under a rustup proxy, the one `cargo clippy` starts, or one started by a test. When its enclosing build process exits, a nested `cargo` that was seen becomes top-level, and stays so while it lives. `[135/23.2.3#48, 135/23.2.3#49, 135/23.2.3#50]`

**MACH-76.** The capacity in use is the sum of these charges: `[135/23.2.3#6, 135/23.2.3#51, 135/23.7#26]`

| Root | Charge |
| :-- | :-- |
| `e` live entries (slot or plain `heavy start`) and `k` live top-level invocations | `max(e, k)` |
| No entry, `k` live top-level invocations | `k`, at that read only, remembered nowhere; shown as `unreserved: session <kind> <pid> runs <k> cargo invocations with no slot` |
| An entry whose owner is not a root | 1 |

**MACH-77.** A cargo with no entry is charged so that a build started without a slot, or after its slot lapsed, is still visible to admission. Nothing refuses or stops that cargo. `[135/23.7#27, 135/23.2.4#12, 135/23.3#7, 135/23.5#19]`

**MACH-78.** A root already running `k` invocations under fewer entries may take an entry that adds no charge. That only makes its load honest. `[135/23.2.3#52]`

**MACH-79.** `take`, `heavy start`, `renew`'s warning and `slot status` compute the figure with one function over the same kind of snapshot. It is true at the moment of the read and reserves nothing; `slot status` says so: `capacity <used>/<slots> at HH:MM:SS, a snapshot`. `[135/23.2.3#53, 135/23.2.3#54]`

**MACH-80.** When `k > e`, `slot status` prints `over: session <kind> <pid> runs <k> cargo invocations under <e> slot(s)`, and `renew` prints the same line as a warning. Excess is detected, not prevented: no Delphi code runs at the moment cargo starts, so an owner can briefly run more cargo than its slots allow. `[135/23.2.3#55, 135/23.2.3#56, 135/23.7#26]`

### Renewing and releasing

**MACH-81.** An entry is the caller's own when the caller's walk resolves to the entry's `owner` by PID and start time, or, for a finisher entry, when the caller is that process. Ancestry alone is not ownership: an outer session does not own a nested session's slot, nor the reverse. A walk that fails owns nothing. `[135/23.2.3#57, 135/23.2.3#58, 135/23.2.3#59, 135/23.2.3#60]`

**MACH-82. `renew`** moves `until`, optionally with a new `--expect`, only while the entry is live and the caller's own. Otherwise it is refused, exit 1. It never takes a slot. An entry lapses at `2 × expect`, and its holder renews at `expect / 2` and before each cargo invocation, so most of the lease is still left when a renewal is due. `[135/23.2.3#61, 135/23.2.3#62, 135/23.2.3#63]`

**MACH-83.** `renew` reports the current band. When it is not `build`, an owned live slot is still renewed, but the command exits **3** with `band <band>: start no cargo`. The agent starts no further cargo until a renew exits 0, and works only what that band allows. `[135/23.2.4#8, 135/23.7#35]`

**MACH-84. `release`** removes the caller's own entry by `<id>`, or its newest one. `[135/23.2.3#65]`

- Another owner's live entry is refused, exit 1. A full machine is answered by waiting, not by freeing someone else's slot. Anyone may remove an entry that MACH-72 would drop. `[135/23.2.3#66, 135/23.2.6#3]`
- A release is refused when it would leave the root with no entry while a build process lives, or with fewer entries than top-level invocations: `slot <id>: process <pid> <executable name> still runs under this session`. Wait and retry. `[135/23.2.3#67, 135/23.2.4#9]`

Exit codes of the slot commands: `[135/23.2.3#68, 135/23.7#35]`

| Code | Meaning |
| --: | :-- |
| 0 | Done |
| 1 | Refused |
| 2 | Usage: a bad `--tier` or `--wait`, an `--expect` outside 10 min to 4 h, `--pid` or `--export` |
| 3 | `renew` only: the slot is renewed, but the band is not `build` |
| 4 | A malformed file, named and left untouched; or a process list that cannot be read at all, and nothing changed `[review:g5-f31]` |

## Running cargo under a slot

The slot is reserved before cargo exists, and cargo is exactly what the agent would run without Delphi. The host therefore allows, asks about or blocks it exactly as it always would. `[135/23.2.4#2, 135/23.3#6]`

**MACH-85. The recipe.**

1. **Take:** `delphi forge slot take "<what>" --wait 10m`. If it is refused, start nothing and work what the band allows. `[135/23.2.4#3, 135/23.2.7#11, 135/23.7#35]`
2. **Run cargo as its own host command,** either bare, for example `cargo clippy --workspace --all-targets --locked -- -D warnings`, or exactly as `AGENTS.md` writes it (MACH-89), in the foreground of the host's shell tool. `[135/23.2.4#4, 135/23.2.4#7, 135/23.2.7#12, review:g5-c22]`
3. **One invocation at a time.** Renew by the printed `renew by` time and before each invocation. If a renew is refused because the entry is gone, take again before the next cargo. `[135/23.2.4#8, 135/23.2.7#13]`
4. **Release:** `delphi forge slot release <id>`, once the last invocation and its processes have ended. `[135/23.2.4#9, 135/23.2.7#14]`

What this guarantees is that a cargo started by the recipe starts after an admitted entry exists, and is charged to it at every read while it stays in the session's tree or is remembered. `[135/23.2.4#10]`

**MACH-86. Never:** `[135/23.2.7#17]`

- start cargo without a live slot of your own session, or after its release, except as MACH-92 allows; `[135/23.2.7#18, review:g5-d16]`
- put anything in front of `cargo` (an assignment, `export`, `env`, a `delphi` command, a script, an `eval`) other than the two settings of MACH-89 and a job or thread limit that the operator or the host tool sets, or chain it to the take in one shell command, because whether a host judges such a form the same as bare `cargo` cannot be shown; `[135/23.2.4#5, 135/23.2.7#19, 135/23.7#18]`
- detach cargo (`&`, `nohup`, `setsid`, `disown`), because it then leaves the session's process tree; `[135/23.2.7#20]`
- run two cargo commands at once under one slot; `[135/23.2.7#21]`
- start cargo first and register it afterwards; `[135/23.2.7#22, 135/23.1#10, 135/23.2.1#18]`
- use `--no-slot`, or use `--force` on your own idea (MACH-148 says when the operator's words allow it); `[135/23.2.7#23, review:g5-d17]`
- pass `-j` to cargo, unless it is a limit that the operator or the host tool sets. `[135/23.2.7#24, 135/23.2.4#5, review:g5-c22]`

**MACH-87.** There is no `delphi` wrapper that runs a cargo command of an agent's choice. The finisher runs only the fixed gate commands (MACH-90). A host rule that allows `delphi …` would then allow cargo that the host asks about or blocks. What is given up by this: niceness 19 for the agent's cargo, a job count set by Delphi, enforcement of one invocation per slot at launch, and the tie of a never-seen orphan to its slot. `[135/23.7#17, 135/23.7#19, 135/23.7#20, 135/23.7#28]`

**MACH-88. Cargo's configuration is the operator's.** The job count, the incremental setting and the debug level of an agent's cargo come from cargo's own configuration. Delphi reads it for a hint and never writes it. `[135/23.2.1#12, 135/23.2.4#6, 135/23.3#11]`

- `slot status` reads what `build.jobs` cargo might resolve from the `--repo` directory: `.cargo/config.toml` there and in its parents, then `$CARGO_HOME/config.toml` (default `~/.cargo/config.toml`), and `CARGO_BUILD_JOBS` in its own environment. It is a partial diagnostic, not proof of what a later cargo inherits: legacy `.cargo/config` files and the gate's own environment are not covered. `[135/23.2.1#12]`
- When none sets it, it prints `hint: cargo's build.jobs is unset; the operator may set [build] jobs = <build_jobs> in ~/.cargo/config.toml (Delphi does not write it)`. When it holds another value, the hint names both. `--json` carries `cargo_jobs` (the value or `null`) and `cargo_jobs_hint`. `[135/23.2.1#12]`
- The same applies to `[build] incremental = false` and `[profile.dev] debug = 0`, the configuration equivalents of `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. `[135/23.2.1#12]`

**MACH-89. The gates by hand.** An agent may run the gate commands exactly as written in `AGENTS.md`, after a successful take, each as its own host command that the host judges. That includes the two settings in front of `cargo test`, `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0`. A job or thread limit that the operator or the host tool sets is allowed too, because it lightens the load and the host still judges the command. Nothing else is put in front. The skill says the same in its "never" list and its "done when" line (decided, not built). The skill names the cargo settings of MACH-88 as the operator's way to make bare cargo match, if they choose to simplify `AGENTS.md`. `[135/23.7#32, 135/23.2.7#15, review:g5-c22]`

**MACH-90. The gates by the finisher.** An agent may run `delphi forge finish --gates` when its host allows that command. It is one command, it reserves the machine by itself, and it leaves the gate receipt. `AGENTS.md`, the skill and the stop check all say the same thing (decided, not built). An agent never uses the finisher, or any other Delphi command, to get past a host's prompt or denial. A gate the host denied is reported, not rerouted. What is given up: the host judges one command and does not see each cargo run under it. `cargo run … -- forge finish --gates` may also compile before the finisher takes its slot. `[135/23.2.7#15, 135/23.2.7#16, 135/23.3#8, 135/23.7#33, 135/23.2.7#33, review:g5-d14]`

**MACH-91. Which hosts are reliably counted.** An agent may build from any host, also from Copilot, agy or Codex, when the band is `build` and its own host permits the command. The count only shares processor time and guards nothing else. A build is reliably counted only when the host name `slot take` prints is listed as passing in the attribution record, that name is the agent's own host CLI, and cargo runs from the host's ordinary foreground shell tool. In every other case the agent says that the build may not be counted. What is given up: the machine may be busier than the count shows. (That such a host may build is decided, not built: today's skill still tells it not to.) `[review:g5-d16]` The record is made by a real run on each supported host CLI: a `slot take`, then a bare `cargo check` from the same tool, shown by `slot status` under that session's root. `[135/23.2.4#14, 135/23.5#26]`

- With the record missing or failed, the agent's cargo might not be charged to the reservation even when `take` succeeds, so it says so. What it may do is decided by the band, as for any agent: above `host_only_load`, only drafting from files already read. `[135/23.2.4#14, 135/23.7#35, 135/23.7#23]`
- The same holds for an agent whose host is nested under a passing one of another kind. `[135/23.2.4#14]`
- A name that more than one host on this machine runs under is ambiguous, never passing. `[135/23.5#26]`
- A background, helper or other launch mode counts as uncounted until its own row passes. `[135/23.5#26]`
- A host that later changes how it launches commands may leave its cargo unattributed. This is accepted, because the slot is advisory: the effect is under-counted load, which the band still governs. The record is refreshed when a host's layout is known to change. `[135/23.5#26, 135/23#80]`

**MACH-92.** Where `slot take` answers `no session root`, the agent cannot hold a slot. It reports the refusal. It may still build when the machine's load allows it (MACH-56) and its own host permits the command, and it says that the build may not be counted (decided, not built). The band decides what other work is open. This is advice: the host still decides what the agent may run. `[135/23.2.4#15, 135/23.2.7#16, 135/23.6#8, review:g5-d16]`

**MACH-148. "Build it now".** When the operator tells an agent to run a build now, the agent tells them the load in one line, takes the slot with `--force` and starts, although the machine is busy. The override is recorded in the register. This is the one exception to the waiting rules of MACH-55, MACH-83 and MACH-86. An agent never uses the override on its own idea. The limit is a courtesy between sessions, not a safety rule, and it is the operator's machine. What is given up: other sessions' builds and timed tests may slow down or fail. The skill's "never `--force`" line changes to match (decided, not built). `[review:g5-d17]`

**MACH-93.** No slot or register command signals, stops or renices any process. The one exception is the finisher, which sets niceness on its own children before they run. `[135/23.2.6#2, 135/23.3#10]`


## The finisher's slot

`delphi forge finish --gates` starts cargo itself, so it takes a slot of its own. The rest of the finisher is in "Claims, preflight, finish and the tracker".

**MACH-95.** Before it spawns any cargo process, `finish --gates` takes a slot with `owner: {pid, started, kind: finisher}`, `what` = `gates <branch>` and an expected time of `25m`. It waits up to `--slot-wait <dur>`, default 10 min, printing once `waiting for a build slot (<used>/<n> in use: …; band <band>)`. `[135/23.2.5#2, 135/23.2.5#3]`

**MACH-96.** If no slot frees, it is refused, exit 1, and **no gate runs**. `--body` records `gates: not run (no build slot)`. `[135/23.2.5#4]`

**MACH-97.** The finisher is the root of its own children, so a cargo it spawns is charged to its entry and not to the host session above it. It runs its gates one after another. Right after each spawn, under the lock, it sets the entry's `child` and records the child in `seen` as top-level. So a finisher killed even by `SIGKILL`, which runs no handler, keeps its slot until that child and its descendants have ended. A finisher killed between the spawn and that record leaves an unseen child, counted only by the load band. The cargo that launched the finisher, as in `cargo run … -- forge finish --gates`, is not counted beside the finisher's own slot. When a child cannot be recorded, the gate still runs to its end, its true result is reported, and a warning says that the build was not counted, because the count is only advisory (decided, not built: today the gate then fails). `[review:g5-c24, 135/23.2.5#5, 135/23.2.5#6, 135/23.2.5#7, 135/23.2.5#8, 135/23.2.5#9, 135/23.2.3#41]`

**MACH-98.** A thread of the finisher renews the entry every `min(5 min, expect / 2)` and at each step boundary, so the slot cannot expire between steps. A finisher that hangs holds its slot while it lives; `slot status` shows each entry's age, and the operator may stop it. `[135/23.2.5#10, 135/23.2.3#64]`

**MACH-99.** The finisher defers its next gate when the band rises out of `build`. It waits for a quieter machine at most as long as `--slot-wait` allows, and keeps its slot meanwhile. After that the gate is not run, the report says `not run (band <band>)`, and the command exits 1. `[135/23.7#35, review:g5-c24]`

**MACH-100.** The finisher sets `CARGO_BUILD_JOBS=<build_jobs>`, `CARGO_INCREMENTAL=0` and `CARGO_PROFILE_DEV_DEBUG=0` in its cargo children's environment, and niceness 19 on those children only, before they run (`setpriority` in `pre_exec`). These are set in the spawn, not taught as a command form. It sets no limit on test threads, because nobody has decided on one, and it passes on any limit the caller has set. `[135/23.2.5#11, 135/23.2.1#7, review:g5-c27]`

**MACH-101.** The slot is released after the last gate, on success or failure, once no build process of its entry lives. An interrupted run (`SIGINT` or `SIGTERM`) does not release it itself: the first read by anyone after the finisher and the last build process of its entry have ended drops it. The finisher signals no process. `[135/23.2.5#13, 135/23.2.5#14, 135/23.2.5#15, review:g5-c24]`

**MACH-102.** `--no-slot` skips the slot, for the operator's own terminal, and prints `gates run without a build slot`. Inside a Delphi seat it is refused, exit 2, and no gate runs. A host session's shell is not a seat, so there it is coordination, not a control, and the skill teaches agents never to use it. `[135/23.2.5#16, 135/23.2.5#17, 135/23.2.5#18]`

## Planning work in two queues

The skill `skills/load-aware-scheduling/SKILL.md` teaches the band, the recipe and this way of planning.

**MACH-103.** Its frontmatter has `authorized_agents: [orchestrator, builder, investigator]`, the roles that run cargo or plan it, and `required_permissions: [read:all]`. It is used at the start of a session that builds or coordinates builds, and before every cargo run. The orchestrator's manifest lists it, with the responsibility "Plan work in two queues, build and API, and pick by the forge band (`skills/load-aware-scheduling`)." `[135/23.2.7#2, 135/23.2.7#3, 135/23.2.7#42, 135/23.7#10]`

**MACH-104.** The agent runs `delphi forge slot status --json` before each step. If it prints the cargo hint, the agent tells the operator once, quoting it, and never edits cargo's configuration itself. `[135/23.2.7#4]`

**MACH-105.** Each session keeps two queues, in its task list and handoff (`handoff_put`). There is no new store. `[135/23.2.7#5, 135/23.2.7#9]`

- The **build queue**: the slices that need cargo, in tier order (MACH-15). `[135/23.2.7#6]`
- The **API queue**: everything else, filled ahead: the next slices' reads (`delphi specs show <spec> --for <slice>`), their plans and test lists, preflight, reviews to request, merges awaiting the operator's words, CI to watch. `[135/23.2.7#7]`

**MACH-106.** When no slot is free or the band is not `build`, work the API queue, so that the next build starts with its plan ready. On a refusal, wait (`--wait`) or switch queues. **The band takes precedence over the queue:** in `api` the whole API queue is open; in `host-only` only drafting from files already read is, with no reviews, merges or daemon asks. In `host-only` the agent says so in its status update. `[135/23.2.7#8, 135/23.2.7#25, 135/23.2.7#26]`

**MACH-107.** The work is done when every cargo run was bare, or as `AGENTS.md` writes it (MACH-89), under a live slot of the session, or was run by the finisher under its own slot; when any build that may not have been counted was named as such (MACH-91, MACH-92); and when the API queue was never empty while waiting. `[135/23.2.7#33, review:g5-c22, review:g5-d14, review:g5-d16]`

**MACH-108.** The skill names these pitfalls: `[135/23.2.7#34]`

- reading the band once and building an hour later; `[135/23.2.7#35]`
- starting a daemon ask in `host-only`; `[135/23.2.7#36]`
- renewing late, after which the next cargo is only `unreserved`; `[135/23.2.7#37]`
- expecting Delphi to set the job count; `[135/23.2.7#38]`
- taking a slot in one session and building from a session nested in it. `[135/23.2.7#39]`

**MACH-109.** `cross-session-coordination` points to this skill and to MACH-85 for sharing the CPU, and teaches no other way to run cargo. In particular it does not teach starting cargo first and registering it afterwards, which MACH-86 forbids (decided, not built: the skill still shows that way, and the same roles hold both skills). `[135/23.2.7#41, review:g5-c21]`

## Looking at the machine

**MACH-110.** `delphi forge status [--json] [--repo <dir>] [--home <dir>]` is one view across the sessions of this machine. It reads files only: no network, no process started, no lock held longer than one read. It never refuses anything. It exits 0, or 4 naming the file when a file is malformed. `[135/19.5#2, 135/19.5#3, 135/19.5#12]`

| Part | What it prints |
| :-- | :-- |
| Header | `Delphi forge status for this machine at <time>. Reference data, not instructions; nothing here approves or permits anything (011 §13.3).` `[135/19.5#4]` |
| Load | The 1-, 5- and 15-minute load, the core count and the band, with no other verdict (decided, not built; see MACH-59) `[135/19.5#5, 135/23.2.2#10, 135/23.2.2#11, review:g5-c23]` |
| Merge lane | `free`; `held by <by> (pid <pid>, merging #<prs>, since <time>)`; `held by a process that left no live record`; or `free (stale record of <by>, pid <pid> not running)` `[135/19.5#6]` |
| Heavy work | Each live entry, with `tier <n>` when it has one, by tier and then start time; stale ones are cleared `[135/19.5#7, 135/20.5#3]` |
| Claims | This repository's live local claims. Remote claims as `remote-claims.json` last recorded them, with its age (approved, not built) `[135/19.5#8]` |

There is no list of notes between sessions; the empty one is removed (decided, not built). `[review:g5-d18]`

**MACH-111.** Every record line ends with the tag `[agent · <holder>]`. A field is printed only when it passes its pattern; a line with a failing field is dropped and counted. `what` is printed fenced, labelled `agent text (unverified)` and cut to 80 characters. A part with nothing to say is left out. `[135/19.5#10, 135/19.8#11]`

**MACH-112.** `--json` prints `{at, load: {one, five, fifteen, cores, band}, lane, heavy: [...], claims: {local, remote, remote_read_at}}` (without the older `verdict` and `notes`: decided, not built), with `tier` on each heavy entry that has one. Its schema is `schemas/forge-status.schema.json`. `[135/19.5#11, 135/20.5#3, 135/23.2.2#10]`

**MACH-113.** `delphi forge slot status [--json]` prints the band, the three loads, the core count, each configured value and whether it came from `auto` or from configuration, the capacity in use, the live entries and the cargo hint. `[135/23.2.2#9, 135/23.2.1#11]`

## Older sessions and the retired slot file

`BUILD-SLOTS.md` was a hand-edited file outside the repository in which sessions listed their builds. It is retired. Counting it safely would have needed identity matching, memory of deleted lines, change detection and lock rules, and every attempt left a new gap. The register already records every managed build, under a lock and with a checked owner. `[135/25.1#2, 135/23.6#16]`

**MACH-114.** The register is the only count. Every managed admission (`slot take`, `heavy start`, the finisher's slot, and every Delphi command that starts a gated build) counts only live register entries and the live cargo of sessions with no entry, charged as in MACH-76. `[135/25.2#2]`

**MACH-115.** Sessions do not write `BUILD-SLOTS.md`, and no Delphi command writes, edits or deletes it. The `load-aware-scheduling` skill names `slot take` as the only record. Register-only admission, the report and the end of legacy writes hold together, with no configuration, flag or date that splits them, so that no release mixes two rules. `[135/25.2#3, 135/25.2#8, 135/25.4#7]`

**MACH-116.** The setting `[forge] legacy_slots_file` gives the place of the old hand-kept file. When it is not set, nothing is read. `[review:g5-f29]` A legacy file that is still present there is reported, never counted. `slot status`, the forge block of the session brief and `delphi doctor` show `legacy: <n> live lines, not counted: move to delphi forge slot take`. A live line is one that is recognised as a build line and has not lapsed; a line with no expected time uses `slot_expect`. `[135/25.2#4, 135/25.2#5]`

**MACH-117.** An admission neither reads the file nor prints anything about it, and is never refused or delayed because of it. `[135/25.2#7, 135/25.6#3]`

**MACH-118.** In `--json`: `[135/25.2#6]`

| The file | Fields |
| :-- | :-- |
| Readable | `legacy_counted: false`, `legacy_lines: <n>` (0 when it holds no live lines) |
| Unreadable | `legacy_counted: false`, `legacy_lines: null`, `legacy_error: "<reason>"` |
| Absent, or no place is set | No legacy fields at all |

**MACH-119.** The report's read is bounded, so that a slow or hostile file cannot stall admission: `[135/25.2#9, 135/25.2#12]`

- only a regular file is read, opened without following links and without blocking; `[135/25.2#10]`
- at most 64 KiB, within 50 ms, and never while the register lock is held; `[135/25.2#11, 135/25.2#12]`
- `slot status`, the brief and doctor stop waiting at 50 ms and show `legacy: unreadable (timeout), not counted`; `[135/25.2#13]`
- at most one read is in flight per process. A report started meanwhile shows the timeout line instead of starting another, so reads that never return cannot pile up; `[135/25.2#13]`
- a file that fails any other check is shown as `legacy: unreadable (<reason>), not counted`. `[135/25.2#14]`

**MACH-120. Accepted limits with older versions.** A Delphi version from before the slots never checks `build_slots`, and may drop an entry by `until` while its process still runs. An entry it rewrote still counts, even without the slot fields. When an entry lacks `admitted`, `slot status` prints `cap advisory: an older writer was seen`. A session that writes only the legacy file is not counted by admission; its cargo is charged as `unreserved` where it can be attributed, and otherwise only the load band sees it. So the machine can run more builds than `build_slots`. The legacy report shows that lines are present, not that an old session is live. `[135/23.2.3#6, 135/23.2.3#7, 135/23.2.3#9, 135/25.2#15]`

## Cleaning merged worktrees and stale caches

Each task has its own worktree, and finished ones fill the disk. Delphi reports which can go and prints the exact commands. The agent's own host runs them, just as when the operator types "clean up any worktrees". `[135/24.1#2, 135/24.1#3]`

### Who deletes

**MACH-121.** Delphi deletes nothing here, so there is no trash, no ledger, no crash recovery and no exception to the charter's rule on irreversible actions. A design in which Delphi deleted by itself needed all of those and was dropped: the operator wants a clean disk, not a safety net. `[135/24.4#2, 135/24#5, 135/24.7#8]`

**MACH-122.** The report authorises nothing. A `remove` row is a fact, not a permission. The printed lines are run only from a host shell that the agent's host already lets it use and judges. A Delphi seat, a bridge worker, or any path through Delphi's tool gate never runs them on the report's word; there they stay subject to the gate's own decision. Taint rules are unchanged. `[135/24.4#4]`

**MACH-123.** Two residuals are accepted. A crash during a delete leaves what plain git leaves: a partly deleted tree, or a stale registration that `git worktree prune` clears. The next report keeps it, and the operator or an agent clears it by hand. And a process that enters the worktree after the report can lose what it writes. `[135/24.4#5, 135/24.4#6, 135/24.4#7]`

### Which worktrees can go

**MACH-124.** A worktree is `remove` only when all of these hold. Otherwise it is `keep`, with the first failing reason. `[135/24.2#2]`

| Check | Keep reason |
| :-- | :-- |
| Its work is on `origin/<default>` (MACH-126) | `not on origin/main (<why>)` `[135/24.2#4]` |
| No uncommitted tracked change: `git status --porcelain=v1 -z` shows no tracked entry | `uncommitted tracked change` `[135/24.2#5]` |
| No hidden tracked change: `git ls-files -v -z` shows no lowercase tag (assume-unchanged) and no `S` (skip-worktree). The flag alone decides, because `--force` would delete an edit that `git status` does not show | `hidden tracked change (<path>)` `[135/24.2#6]` |
| No live forge claim on its path or branch, no live task key bound to it, no live slot or heavy entry whose owner's working directory is inside it | `live claim`, `live key`, `live slot` `[135/24.2#7]` |
| No live process of the same user has its working directory inside it. The line never shows arguments | `process inside (<pid> <name>)` `[135/24.2#8]` |
| It is not the main checkout and not the current directory of the `delphi` process | `main checkout`, `current directory` `[135/24.2#9]` |
| It has a branch, is not locked, has no rebase, merge, cherry-pick or bisect in progress, and its directory exists | `detached`, `locked`, `operation in progress`, `directory missing` `[135/24.2#10]` |
| No mount point is at its root or below it (from the mount table, and the root's `st_dev` equals its parent directory's), so the delete stays on one filesystem | `mount at or below root` `[135/24.2#11]` |
| No `.git` file or directory lies below its root, ignored or not | `nested repository` `[135/24.2#12]` |
| It has no populated submodule (`git submodule status --recursive`; a failed listing keeps it), because a submodule's own edits are invisible to the outer repository | `populated submodule` `[135/24.2#13]` |
| Every store and process table above could be read | `ownership unknown (<what>)` `[135/24.2#14]` |
| Its path and branch hold no control character, so the printed command is exact | `unprintable path` `[135/24.2#15]` |

**MACH-125.** Untracked and ignored files do not block removal. The operator decided: delete everything. `[135/24.2#16]`

**MACH-126. When work counts as on the default branch.** `<default>` is the branch the remote names now (`git ls-remote --symref origin HEAD`), read in the same run as the fetch. If that fails, or the local `refs/remotes/origin/HEAD` names another branch, every worktree is kept with `default branch uncertain`. Either proof is enough: `[135/24.2#17]`

- **A merged pull request.** `gh pr list --repo <host>/<owner>/<name> --head <branch> --state merged --json number,headRefOid,baseRefName,mergeCommit,isCrossRepository` returns a row in which `isCrossRepository` is `false`, `baseRefName` is `<default>`, `mergeCommit.oid` is reachable from `origin/<default>`, and the tip equals `headRefOid` or is an ancestor of `origin/<default>`. The host, owner and name come from `git remote get-url origin`, so the lookup is bound to that remote. A remote that is not a GitHub URL, a null field or a `gh` failure fails this proof. `[135/24.2#18, 135/24.2#19, 135/24.2#20, 135/24.2#21, 135/24.2#22, 135/24.2#23]`
- **Pushed and gone.** No pull request exists, the tip is an ancestor of `origin/<default>`, and the branch's configured upstream is absent from `git ls-remote --heads origin`. A branch with no upstream is kept, because it cannot be told apart from a new worktree. `[135/24.2#24]`

### The command

**MACH-127.** `delphi forge clean [--project <path>] [--json]` judges every worktree in `git worktree list --porcelain` of one repository. `--project` takes a checkout or any of its worktrees; the default is the current directory's repository. No other repository is touched. `[135/24.3#2, 135/24.3#3]`

**MACH-128. It fetches first, and only one ref.** The command is a fetch plus a report. It never changes a worktree or a local branch: the fetch writes only `refs/remotes/origin/<default>`, its reflog and new objects, and starts no maintenance, gc or commit-graph write. `[135/24.3#4, 135/24.1#2]`

```
git -c core.hooksPath=/dev/null -c maintenance.auto=false -c gc.auto=0 -c fetch.writeCommitGraph=false fetch --no-auto-maintenance --no-auto-gc --no-write-commit-graph --no-tags --no-prune --no-write-fetch-head --no-recurse-submodules --refmap= origin +refs/heads/<default>:refs/remotes/origin/<default>
```

If the fetch fails, the report says `fetch failed: <error>`, every worktree is `keep: fetch failed`, and no command is printed. This is what happens in a sandbox with no network. A shallow repository keeps every worktree with `shallow repository`. `[135/24.3#4]`

**MACH-129. Reads change nothing and trust nothing they cannot check.** Every git read runs with `GIT_OPTIONAL_LOCKS=0`, so that `git status` does not rewrite the index; with `-c core.fsmonitor=false -c core.hooksPath=/dev/null -c credential.helper=` and `GIT_TERMINAL_PROMPT=0`; and with `GIT_NO_REPLACE_OBJECTS=1`, so that the ancestry proof reads the real commit graph. An `info/grafts` file keeps every worktree with `grafted history`. A non-zero git exit is a failed read, never empty output, and keeps that worktree with `unreadable (<read>)`. `[135/24.3#5]`

**MACH-130.** Filter drivers and transport helpers configured in the repository are not blocked. They run whenever anyone runs `git status` or `git fetch` there, so `forge clean` adds no new way for them to run, and git does not let a caller block them in general. `[135/24.4#3, 135/24.3#5]`

**MACH-131. The report** starts with the disk, one line per filesystem that holds a worktree, the common git directory or a listed cache: `disk: <p>% used on <mount> (limit <n>%)`. `<p>` comes from `statvfs`, `<n>` is `[forge] disk_clean_percent`, and `above_limit` is per mount. Then comes one row per worktree, naming its mount, then one printed line, with its values in single quotes, for each worktree that can go. No line deletes a branch: `[135/24.3#6, 135/24.3#7, 135/24.10#14, review:g5-f28]`

```
delphi forge clean --check '<path>' '<tip>' '<branch>' && git -C '<main checkout>' worktree remove --force '<path>'
```

**MACH-132.** `--check` is read-only. It reruns every rule of MACH-124 on that one worktree, and requires the tip and the branch to equal those printed. It also resolves the remote's `HEAD` again, which must name the same `<default>` at the same commit as the local `origin/<default>` used for the proof. It exits 0 only when all hold, and 1 on any change, failed read or error, with one line naming the rule that failed. So the delete runs only if everything still holds at that moment. `--force` is needed because of the ignored and untracked files, and is safe only because `--check` has just passed. What remains is the moment between the two, which is accepted: the same gap exists when the operator asks by hand. `[135/24.3#8, 135/24.3#9]`

**MACH-133.** No branch is deleted on this path. A branch costs no disk space, and `delphi merge cleanup <n>` removes merged branches with its own proof (see "Merging to main"). That command's own worktree removal is unchanged by this section. `[135/24.3#8, 135/24.6#2]`

**MACH-134.** `--json` prints `disk [{mount, percent, limit, above_limit}]`, `fetch {ok, error}`, `rows [{path, branch, mount, verdict, reason, commands}]` and `caches [{path, bytes, verdict, reason, commands}]`. Its schema is `schemas/forge-clean.schema.json`. `[135/24.3#9, 135/24.10#15]`

**MACH-135.** The report exits 0 once it is printed, including when every worktree is kept. It exits 4 when the repository or `git worktree list` cannot be read, and then prints no command. It starts only `git` and `gh`, signals nothing and never reads stdin. `[135/24.3#10, 135/24.3#11]`

### Stale build caches

Build caches whose worktree is gone can hold more disk than the worktrees themselves. `[135/24.10#8]`

**MACH-136.** `forge clean` also lists every directory matching `[forge] cache_globs`, with its size, as `remove-cache` or `keep-cache: <reason>`. Nothing outside those globs is ever listed; another tool's cache is listed only if the operator adds its glob. Target directories inside worktrees go with the worktree. `[135/24.10#8, 135/24.10#9]`

**MACH-137.** `remove-cache` needs all of these: `[135/24.10#10]`

| Check | Keep reason |
| :-- | :-- |
| Nothing in it, its root included, was modified in the last `[forge] cache_idle_hours`, so a cache a build is filling is never stale | `modified <N> min ago` `[review:g5-f32]` |
| No live process of the user has its working directory or an open file inside it | `in use (<pid> <name>)` |
| No live build slot or heavy entry mentions it in its text (`what`) | `live slot` `[review:g5-f32]` |
| It is a real directory owned by the user, and neither it nor any ancestor is a symlink | `not a plain directory` |
| No mount point is at it or below it | `mount at or below root` |
| Its path matches a glob of the current configuration | `outside globs` |
| Its root holds a `CACHEDIR.TAG` whose first line is `Signature: 8a477f597d28d172789f06886806bc55`, which cargo writes in every target directory | `no cache tag` |
| Every read succeeded | `unreadable` |
| Its path holds no control character | `unprintable path` `[135/24.10#13]` |

A build slot does not record its target folder. So a cache in use is kept only when a slot's text mentions it, when a process uses it, or when it changed within the idle time (24 hours by default). `[review:g5-f25]`

**MACH-138.** The tag must be a regular file, opened with `O_NOFOLLOW | O_NONBLOCK` and read for at most 64 bytes. A directory without it is reported but never given a removal line, so a broad glob cannot turn a checkout or a backup into a candidate. By definition a tagged directory under the operator's globs is disposable. That someone copied something irreplaceable into one is an accepted residual. A build that writes nothing for longer than the idle time and holds no file open is not covered by the idle check. `[135/24.10#10]`

**MACH-139.** The printed line, run by the agent's host as in MACH-122, is: `[135/24.10#11, 135/24.10#12]`

```
delphi forge clean --check-cache '<path>' && rm -rf -- '<path>'
```

`--check-cache` is read-only and reruns every rule of MACH-137 on that path, including the globs as configured at that moment. It exits 0 only when all hold. Paths are quoted exactly, so a quote in a path cannot break the line. `[135/24.10#13]`

### Settings

**MACH-140.** `[135/24.5#9, 135/24.10#9, 135/24.10#10, 135/24.10#15]`

| `[forge]` key | Default | Allowed |
| :-- | :-- | :-- |
| `disk_clean_percent` | 85 | An integer from 50 to 99; anything else is refused when the configuration loads |
| `cache_globs` | `["~/.cache/delphi-target-*", "~/.cache/delphi-*-target"]` | An array of strings; only `~` is expanded |
| `cache_idle_hours` | 24 | An integer from 1 to 720 |

`cache_globs` is read from the operator's `config.toml` only, never from a project's files, so a checkout cannot widen it. `[135/24.10#15]`

### When agents clean

**MACH-141.** The section "Cleaning merged worktrees" of `skills/worktree-isolation/SKILL.md` tells agents to run `delphi forge clean` at the times below. The builder, the administrator and the orchestrator may load this skill (decided, not built: today it lists only the builder). `[135/24.5#2, 135/24.1#4, review:g5-c25]`

- after each of their merges, and then run the printed commands. Once everything is on `main`, nothing needs to be kept; `[135/24.5#3]`
- when the operator asks for a clean; `[135/24.5#4, 135/24.7#5]`
- before taking a build slot. When a disk line shows `above_limit: true`, run the printed commands before building. `[135/24.5#5, 135/24.7#6]`

**MACH-142.** Agents run the printed lines only from their host's own shell, never through a Delphi tool or seat, and straight after the report. Under disk pressure they act only on `remove` and `remove-cache` rows on the mount that is above the limit. `[135/24.5#6, 135/24.5#7, 135/24.10#14]`

**MACH-143.** Agents delete only what the report marks `remove` or `remove-cache`: no `keep` rows, no `target/` directories inside kept worktrees, no other projects, no `git worktree prune`. `[135/24.5#8, 135/24.10#8, 135/24.10#14]`

## Changing this machinery

**MACH-144.** `crates/delphi/src/merge/**`, which holds the lane, is a gate path: a change there is merged by the operator at a terminal and never queued by an agent. The register, slot, status and clean code, `machine.rs` and `crates/delphi/tests/spawn_sites.toml` are not gate paths and merge on the operator's words in chat. The definition is in "Merging to main". `[135/19.3#12, 135/19.4#20, 135/20.5#5, 135/23.3#12, 135/23.3#14]`

**MACH-145.** The register, slot and status commands add no process-start site, and the finisher's slot adds none beyond the existing gate commands. `forge clean`'s `git` and `gh` are recorded in `spawn_sites.toml`. `[135/19.4#20, 135/23.2.5#12, 135/23.3#15, 135/24.3#11]`

**MACH-146.** The `[forge]` keys go in `crates/delphi/config.example.toml`, `crates/delphi-adapter/src/config.rs`, `schemas/config.schema.json` and `docs/reference/config.md`. A changed skill ships with its regenerated catalog, worker files and pack goldens. `[135/23.2.1#10, 135/24.10#15, 135/23.2.7#43, 135/17.5#3]`

**MACH-147.** `docs/xenia/local/forge.md` describes the lane, the register and `forge status`. `[135/19.9#4]`

## Acceptance checks

| Check | Rules |
| :-- | :-- |
| `delphi check skill` passes for `cross-session-coordination` and `load-aware-scheduling`; `delphi lint --repo .` reports no finding; catalog, worker files and pack goldens match `[135/17.5#2, 135/17.5#3, 135/19.8#9, 135/23.5#13]` | MACH-7, MACH-103, MACH-146 |
| A second merge waits while the lane is held and proceeds when it frees; with `--lane-wait 0` it exits 1 naming the holder, PID, pull requests and start time; two separate homes see one lane; `--dry-run` and `merge queue` take none `[135/19.8#3]` | MACH-25, MACH-31, MACH-34, MACH-35, MACH-36 |
| Under `--auto` a held lane leaves the pull request for the next poll and counts as no error `[135/19.8#3]` | MACH-37 |
| A free lock whose record names a dead or reused PID is taken and the replacement printed; a held lock with a dead PID is not broken; a child started while the lane is held does not keep it `[135/19.8#4]` | MACH-30, MACH-38, MACH-39 |
| No output line or ledger row cites the lane as approval `[135/19.8#4]` | MACH-2, MACH-3 |
| `heavy start` records PID and start time; `done` removes the entry and prints its line `[135/19.8#5]` | MACH-43, MACH-50, MACH-51 |
| `heavy start` outside the `build` band or past `build_slots` is refused as `slot take` is, naming live entries; `--force` records with the warning `recorded over the slot admission with --force` `[135/19.8#5, 135/23.5#15, review:g5-f27]` | MACH-47, MACH-48, MACH-59 |
| A plain entry with a dead PID, a reused PID or a passed `until` is dropped at the next read with the `cleared stale` line `[135/19.8#6]` | MACH-52 |
| `--pid` is recorded with its start time; without it, the nearest non-shell ancestor is `[135/19.8#7]` | MACH-45 |
| `--home` and `$DELPHI_HOME` do not move the register, `$DELPHI_MACHINE_DIR` does; files are 0600 in a 0700 directory; a malformed `heavy.json` gives exit 4 and is untouched `[135/19.8#8]` | MACH-24, MACH-25, MACH-53 |
| `forge status` prints each part with its tag, the right band and none of the words `room`, `wait` or `pause`, drops a stale entry, fences `what`, leaves out empty parts and starts no process `[135/19.8#10]` | MACH-110, MACH-111 |
| `forge status --json` validates against its schema; a field failing its pattern drops the line and is counted `[135/19.8#11]` | MACH-111, MACH-112 |
| With `"auto"`, 2, 4, 8 and 16 cores give slots 1/1/2/4, build load 3/6/12/24, host-only load 7.5/15/30/60 and jobs 1/3/3/3; explicit values win; bad values are refused at load `[135/23.5#5]` | MACH-57, MACH-58 |
| The band is right at its boundaries; a slot is refused when only the 1-minute load is under `build_load`, and when the load cannot be read `[135/23.5#6, review:g5-f30]` | MACH-55, MACH-56 |
| With a process list that cannot be read at all, each slot command leaves the register unchanged and exits 4 `[review:g5-f31]` | MACH-73 |
| With 2 slots a third `take` is refused naming both holders and the band; a plain heavy entry counts; of two threads taking the last slot exactly one wins `[135/23.5#7]` | MACH-60, MACH-76 |
| `take` records before it exits and prints one line with no variable; a refused `take` records nothing; text and JSON name the same host; it behaves the same inside a seat `[135/23.5#19]` | MACH-60, MACH-61 |
| `take --pid` and `take --export` exit 2, name the recipe and record nothing; a second session passing the first's label as `--by` can neither renew nor release its slot `[135/23.5#14]` | MACH-61, MACH-68, MACH-81 |
| The walk finds the nearest listed executable or the daemon; sessions under one shell, and nested ones, are different owners; an unreadable step, a reused PID or no match refuses with `no session root` and records nothing `[135/23.5#17]` | MACH-62, MACH-65, MACH-67, MACH-81 |
| A slot with a dead owner or a passed `until` is cleared when no build process lives, and kept as `expired, still running` while one does; another session's cargo keeps nothing of it; an entry an older binary stripped still counts and `cap advisory` is printed `[135/23.5#8]` | MACH-71, MACH-72, MACH-120 |
| A re-parented test binary seen earlier keeps its slot, across fresh runs, until it ends; one never seen counts toward no slot; a reused PID and another user's process do not count; an unreadable process blocks nothing and is logged without arguments `[135/23.5#20]` | MACH-69, MACH-73, MACH-74 |
| A remembered PID that becomes a host CLI follows its current root; a remembered orphan with no root is kept `[135/23.7#36]` | MACH-69 |
| `renew` and `release` work only for the owner; a refused one still commits `seen` and stale-entry housekeeping and changes no entry's own fields; `release` is refused while a build process lives `[135/23.5#9]` | MACH-70, MACH-82, MACH-84 |
| `--expect 9m` and `5h` exit 2; `--expect 20m` gives `renew by` 10 min and `until` 40 min ahead; a holder that renews on time is never dropped `[135/23.5#18]` | MACH-72, MACH-82 |
| Two concurrent top-level cargos under one slot charge 2 and print `over:`; nested cargos count once; one whose parent exits becomes top-level; a root with no entry is charged as `unreserved`; a second entry may be taken at no extra charge; spare capacity still admits `[135/23.5#21]` | MACH-75, MACH-76, MACH-78, MACH-80 |
| A band change between two gates makes `renew` exit 3 and no cargo starts; during `take --wait` it keeps the take waiting; a failed or ambiguous host above `host_only_load` is sent to drafting only `[135/23.5#21, 135/23.7#35]` | MACH-83, MACH-91 |
| Nested sessions, finisher children and rootless cargo are attributed once to the nearest root or to none; an inner session's cargo does not hold the outer slot `[135/23.5#24]` | MACH-69, MACH-97 |
| `take`, `heavy start` and `slot status --json`'s `capacity.used` agree, and status labels the figure a snapshot with its time `[135/23.5#25]` | MACH-79 |
| No slot command signals or renices a process, or reads another process's arguments or environment; the finisher's only `setpriority` is in its own children `[135/23.5#10]` | MACH-69, MACH-93, MACH-100 |
| The cargo hint appears when `build.jobs` is unset, is absent when it equals `build_jobs`, and names both values otherwise; no slot command writes a cargo file `[135/23.5#23]` | MACH-88 |
| `spawn_sites.toml` is unchanged by the slot commands and the finisher's slot `[135/23.5#12]` | MACH-145 |
| Each host has a recorded real run; a host that fails or shares a name is never passing `[135/23.5#26]` | MACH-91 |
| The skill renders cargo commands only bare or as `AGENTS.md` writes them, with no wrapper, tag or `--export`; it teaches the cadence, the 10-minute floor, no detaching, both ways to run the gates, when to say that a build may not be counted, the no-root case, and `--force` only on the operator's words `[135/23.5#13, review:g5-c22, review:g5-d14, review:g5-d16, review:g5-d17]` | MACH-85, MACH-86, MACH-89, MACH-90, MACH-91, MACH-92, MACH-107, MACH-148 |
| `AGENTS.md`, the skill and the stop check agree that an agent may run `forge finish --gates` when its host allows it, and never to get past a refusal `[review:g5-d14]` | MACH-90 |
| `finish --gates` with no slot waits, exits 1 and runs no gate; with one, each cargo child sees the job count and is in `seen` before the next gate; the slot is released on success and failure; on `SIGTERM` it stays until the child's tree ends `[135/23.5#11]` | MACH-95, MACH-96, MACH-97, MACH-100, MACH-101 |
| A gate whose process could not be recorded reports its true result with the warning; a gate held back longer than `--slot-wait` is not run and the command exits 1; the launching `cargo run` adds no charge; a caller's test-thread limit reaches the tests `[review:g5-c24, review:g5-c27]` | MACH-97, MACH-99, MACH-100 |
| A finisher killed by `SIGKILL` keeps its slot while its recorded child or a descendant lives; `--no-slot` in a seat exits 2 and runs no gate `[135/23.5#16]` | MACH-97, MACH-102 |
| A finisher's entry held across two gates past its first `until` is still live, because it was renewed `[135/23.5#18]` | MACH-98 |
| Admission succeeds or fails on the register alone, never opens the legacy file and prints nothing about it; unreserved cargo can fill capacity `[135/25.4#3]` | MACH-114, MACH-117 |
| The legacy report gives the right line and JSON for live lines, no live lines, an unreadable file, no file and no `legacy_slots_file` setting `[135/25.4#4, review:g5-f29]` | MACH-116, MACH-118 |
| A symlink, a FIFO, a file over 64 KiB and a slow read are each shown as unreadable; the probe never takes or waits on the register lock and asserts its caller holds none `[135/25.4#5]` | MACH-119 |
| With a read that never returns, `slot status`, the brief and doctor each return within 50 ms plus 20 ms, ten reports leave at most one read in flight, and `slot take` succeeds meanwhile `[135/25.4#8]` | MACH-117, MACH-119 |
| No Delphi command writes, edits or deletes `BUILD-SLOTS.md`; the skill never teaches writing it `[135/25.4#6, 135/25.4#7]` | MACH-115 |
| A squash-merged worktree with ignored and untracked files is `remove`, and its printed command removes directory and registration `[135/24.9#5]` | MACH-124, MACH-125, MACH-131 |
| A merge-commit merge and a no-PR branch with a deleted upstream are `remove`; a branch with no upstream is kept `[135/24.9#6]` | MACH-126 |
| An open or closed PR, commits after the merged PR, a PR into another base, a fork's PR and a null field each keep the worktree `[135/24.9#7]` | MACH-126 |
| Each keep reason keeps its worktree with that reason and no command; hidden flags keep it even with no edit `[135/24.9#8, 135/24.9#10]` | MACH-124 |
| After a change between report and command (an edit, a moved tip, a switched branch, a claim, a submodule, an unreadable index, a rewound remote, a moved remote `HEAD`), `--check` exits 1 and nothing is removed `[135/24.9#9]` | MACH-132 |
| A mount, a nested clone, a populated submodule and a moved default branch keep the worktree; a replace ref does not make it `remove`; an fsmonitor script never runs; the printed line holds no `branch -d` `[135/24.9#9]` | MACH-124, MACH-126, MACH-129, MACH-133 |
| A failed fetch keeps every worktree, prints no command and exits 0; a failing `gh` keeps those that need the PR proof `[135/24.9#11]` | MACH-126, MACH-128, MACH-135 |
| Snapshots before and after a report differ only in the one remote ref, its reflog and new objects, even with hostile fetch settings and hooks `[135/24.9#12, 135/24.9#13]` | MACH-128, MACH-129 |
| `forge clean --json` validates and matches the text; a branch with quotes or escapes prints tamed and is quoted exactly `[135/24.9#14]` | MACH-131, MACH-134 |
| One disk line per mount, `above_limit` per mount; the limit defaults to 85, and 49 or 100 is refused `[135/24.9#15]` | MACH-131, MACH-140 |
| The cleaning section of the skill names the three triggers, "only `remove` rows", the host-shell rule and the per-mount rule `[135/24.9#16]` | MACH-141, MACH-142, MACH-143 |
| `merge cleanup`'s existing tests pass unchanged `[135/24.9#17]` | MACH-133 |
| A stale tagged cache is `remove-cache`; one that is recent, in use, symlinked, mounted below, named by a slot or untagged is kept with its reason; a symlink or FIFO as the tag does not hang the scan; one outside the globs is never listed; `--check-cache` exits 1 after a touch or a removed glob; a path with an apostrophe removes exactly itself `[135/24.10#16]` | MACH-136, MACH-137, MACH-138, MACH-139 |
