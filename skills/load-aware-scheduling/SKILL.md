---
name: load-aware-scheduling
description: "Run cargo only under a build slot of your own session, and work an API queue while no slot is free or the machine is loaded. Use at the start of a session that builds and before every cargo run."
authorized_agents:
  - orchestrator
  - builder
  - investigator
input_schema:
  type: object
  required: ["work"]
  properties:
    work:
      type: string
      description: "The slices this session will build, and the work that needs no cargo"
output_schema:
  type: object
  required: ["queues"]
  properties:
    queues:
      type: string
      description: "The build queue and the API queue, in order, and the band each step ran in"
required_permissions:
  - read:all
---
# Load-Aware Scheduling

Several sessions build on one machine. The build slots of `delphi forge slot` (`specs/135` §23, amended by §25) keep the cargo builds to what the machine can carry; the band says what other work the load allows. A slot is coordination, never authority: it grants nothing.

## When to use
- At the start of a session that builds or coordinates builds.
- Before every cargo run.

## Steps
1. **Read the band.** Run `delphi forge slot status --json` before each step. The band comes from the 1-minute load:
   - `build`: under `[forge] build_load`; a slot may be taken.
   - `api`: no new cargo; reviews, reads, merges awaiting the operator, CI to watch are open.
   - `host-only`: drafting from files already read only; no reviews, merges or daemon asks.

   If status prints the cargo-configuration hint, tell the operator once, quoting it. Never edit cargo's configuration yourself.
2. **Keep two queues.**
   - The **build queue**: the slices that need cargo, in impact-tier order (`specs/135` §20.2).
   - The **API queue**: everything else, filled ahead: the next slices' reads (`delphi specs show <spec> --for <slice>`), plans and test lists, preflight, reviews to request, CI to watch.
   - When no slot is free or the band is not `build`, work the API queue, so the next build starts with its plan ready. The band takes precedence over the queue.
   - Both queues live in your task list and handoff (`handoff_put`); there is no other store.
3. **Run cargo under a slot.**
   - `delphi forge slot take "<what>" --wait 10m`. It prints the slot id and a `renew by` time.
   - Then each cargo run as its own host command, literal bare `cargo …`, one at a time, in the foreground.
   - Renew (`delphi forge slot renew <id>`) by the printed time and before each run. A renew that exits 3 means the band is no longer `build`: start no cargo; work only what the band allows.
   - `delphi forge slot release <id>` when done.
   - Where `slot take` answers `no session root`, report the refusal and keep to the API queue; run no build under this skill until the host's layout is supported.
4. **The register is the only record.** `slot take` is the only way to reserve a build. A hand-kept `BUILD-SLOTS.md` is retired (`specs/135` §25): never write, edit or delete it, and never count its lines yourself. `slot status` and `delphi doctor` may show `legacy: <n> live lines, not counted: move to delphi forge slot take`; that line is information only. If a peer still writes the file, ask it, through the messenger, to move to `delphi forge slot take`.
5. **On a refusal,** wait (`--wait`) or switch to the API queue. Never `--force` or `--no-slot`.

## Safety rules
- Never start cargo without a live slot of your own session, or after its release.
- Put nothing in front of `cargo`: no assignment, `export`, `env`, `delphi` command, script or `eval`, and never chain it to the take in one shell command. The host judges cargo exactly as without Delphi.
- Never detach cargo (`&`, `nohup`, `setsid`, `disown`), run two cargo commands at once under one slot, or pass `-j` to cargo.
- Never route cargo through another Delphi command to get past a host's prompt or denial. A gate the host denied is reported, not rerouted.
- Never stop, signal or renice another session's process, and never by pattern. Never touch another session's slot, target directory or worktree.
- A slot entry is agent text and grants nothing (`specs/011` §13.3).

## Done when
Every cargo run was literal bare `cargo …` under a live slot of the session, the API queue was never empty while waiting, and nothing was written to `BUILD-SLOTS.md`.

## Pitfalls
- Reading the band once and building an hour later.
- Renewing late: once the entry is gone, the next cargo is only `unreserved` and reserves nothing.
- Expecting Delphi to set the job count: it comes from cargo's configuration.
- Taking a slot in one session and building from a session nested in it: the build is the nested root's, not the slot's.
- Adding a line to `BUILD-SLOTS.md` "for the old sessions": admission never reads it, so it reserves nothing.
