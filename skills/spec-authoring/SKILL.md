---
name: spec-authoring
description: "Write a modular spec with scope, acceptance criteria, Simpler Alternative Considered, Options considered and a verification plan. Use before any non-trivial build."
authorized_agents:
  - architect
input_schema:
  type: object
  required: ["problem"]
  properties:
    problem:
      type: string
      description: "What needs specifying and why"
    number:
      type: string
      description: "Spec number and short name"
output_schema:
  type: object
  required: ["spec"]
  properties:
    spec:
      type: string
      description: "Path of the draft spec under specs/"
required_permissions:
  - read:all
  - write:worktree
  - write:missions
---
# Spec Authoring

A spec is the contract Builder implements and Red-Team attacks. It should be short enough to be read whole.

## When to use
- New features, architecture changes, or anything a Builder could get wrong by guessing.
- Not for a typo or a one-line fix.

## Steps
1. State the problem and the non-goals first. If you cannot say what is out of scope, the scope is not understood.
2. Read the existing specs that touch the area and link them; do not restate them.
3. Write the design at the level a Builder needs: interfaces, data shapes, invariants, failure behaviour.
4. Write acceptance criteria as observable, testable statements, numbered so tests and PRs can cite them.
5. Write **Simpler Alternative Considered**: the cheapest thing that might work, and the concrete reason it does not. If you cannot find a reason, build the simpler thing.
5a. **Premise check first.** **Defending a premise nobody tested** (an architect answers review findings by adding guards to the design it already has). **Counterweight (premise check):** before drafting a spec or a major design, before a revision that changes its design, and again when three review rounds in a row each find new P0 or P1 issues in the same design area (then hold revisions of that area until the check is recorded; 124 §20.1 items 4 and 5), name the design's core assumptions and test each: does it buy real capability or real protection, or is it theater, given what the host or environment already lets the same actor do? Then write at least one genuinely different path, with its cost and what it drops, and say why the chosen path wins, or switch to it. Record both under "Premise check" in "Options considered", even when the direction does not change (`spec-authoring`).
   - **When.** Run it before drafting a spec, a revision that changes the design, or a major design; and again when three review rounds in a row each find new P0 or P1 issues in the same design area (see "When review rounds keep finding new issues" for what a round, a new finding and a design area are).
   - Name the design's core assumptions, and test each one: does it buy real capability or real protection, or is it theater, given what the host or environment already lets the same actor do (`specs/137` §2)? For each assumption, give a reason or evidence for its verdict (an observation, a cited spec or a test), never a bare label.
   - Write at least one genuinely different path, with its cost and what it drops. The alternate path says what it changes and what it drops.
   - Say why the chosen path wins, or switch to the other.
   - Record it as a **Premise check** subsection under "Options considered", even when the direction does not change. It is in addition to the three options of step 6 and the simpler-alternative rule of step 5, never in place of either.
   - **The hold is bounded.** (Item 1 is the first item of "When review rounds keep finding new issues", below.) On the trigger of item 1, the architect writes no further revision that changes the affected design area until the premise check is done and recorded. Editorial fixes, and fixes outside that area, proceed. If the check changes direction, the design question goes to the operator first (item 3 below). The P0 stop below is unchanged, and so are the Council's round and seat caps. This rule adds a hold and removes none.
6. Write **Options considered**, beside it and not in its place: load `divergent-options` and record at least three options (one conventional, one that removes a named constraint, one by a named method), each with one sentence on how it would be tested, and which one was chosen. The simpler-alternative rule of step 5 is unchanged: this section does not satisfy it, and it still has to survive review by Builder, Strategist and Red-Team.
7. Write the **Verification Plan**: the tests and checks that will prove each criterion, by number.
   - **Slices** (`specs/133` §2.3): each closes named criteria, is observable by a test, and is about 300 changed lines or fewer. Past about 8 slices, or at a second amendment, split into a new spec. These are guidance: say why when you exceed them. A tiny change (about 100 lines or fewer, 3 criteria or fewer) may leave out the Slices table, and the Decisions table only when no open item touches authority, an interface or something irreversible; it says so.
   - **Unknowns first:** a premise nobody has observed gets slice S0, a spike whose kill criterion is written into the spec before it runs. No other slice starts until its result is in the spec.
   - **Decisions:** propose whether each is reversible; the operator decides. Only one marked reversible may take its recommendation by default (record the default in the tracker). One that changes a criterion, an interface, a data shape or authority blocks the slices it names until answered.
   - **What is not verified:** list each claim nobody has observed.
   - **Review before approval** (`GOVERNANCE.md` §1.3): ask for a Council or a witnessed Panel with Strategist and Red-Team seats, cite it as `reviewed_by: [council:<id>]` or `[panel:<id>]`, and commit its record under `missions/<mission>/councils/` with the spec; `delphi lint` resolves each id. Ids restart every session (`t_0001`): if a committed record already has the same `council_id`, stop and ask instead of citing. A spec with an Authority section also gets `spec-premortem`. Never cite a review that did not happen.
8. Start from `templates/spec-skeleton.md`, with provenance frontmatter and `status: draft`. An agent never marks a spec `approved`.
9. Run `delphi check spec <file>`, then `delphi lint`: a spec numbered 125 or above with no "Options considered" heading gets a warning now and will fail later (spec 124 section 7). A spec numbered 158 or above whose "Options considered" has no "Premise check" subsection gets a warning, and only a warning (spec 124 section 20.2).

No shell? Call the `check` tool with `kind: spec` and the draft's path; it returns the same verdict.

## When review rounds keep finding new issues
1. **Count the rounds on one draft.** A **round** is one complete review of one revision by one reviewer of record: a cross-family read, a Council or a Panel. A **new finding** is a P0 or P1 not raised in substance by an earlier round on the same design. Restating an open finding is not new. The **same design area** is the same mechanism, known by what it does, not by its section number or name. Renaming, renumbering, moving or splitting the text does not reset the count. Where the reviewer and the architect disagree on whether two findings share an area, they share it. If three rounds in a row each find new P0 or P1 issues in the same design area, hold revisions of that area (editorial fixes and other areas proceed) and run the premise check again. If a third round finds new P0s in places earlier rounds did not touch, stop adding guards, as before.
2. **Apply the parity rule first** (`specs/137` §2; `GOVERNANCE.md` §5.13). For each guard you were about to add, ask whether a process with the operator's own reach (the host agent beside Delphi) could simply do the guarded thing directly. If it could, the guard is friction, not security: drop it, or state it as a confirmation of intent. The operator, 2026-12-18, verbatim (`specs/070`): "in general, if delphi security is more rigid than the CLI tooling we're running in it risks losing the operator entirely and defeating the point of the system since the tools they work in can simply work around us. there's no point in lowering our capabilities if the security is theater only".
3. **Take a design question to the operator, not a fourth revision.** In at most ten lines: what the draft tries to do; the findings of the last two rounds, one line each; two or three simpler designs (one that drops a capability, one that moves the boundary to where Delphi's own broker already holds); your recommendation. Wait for the answer before writing revision four.
4. **Record it.** The findings that led to the redesign go under "Options considered", with the round each came from.

## Done when
The check passes, every criterion is testable, the simpler alternative is a real alternative, and "Options considered" holds three options that differ in mechanism, each with a test, and a "Premise check" that gives, for each core assumption, its verdict with a reason or evidence (never a bare label), and a genuinely different path with what it changes and what it drops.

## Pitfalls
- Designing the abstraction before the second use case exists.
- Acceptance criteria that restate the design.
- Silent scope growth: put new ideas in a follow-up list.
- Folding the simpler alternative into "Options considered". They are two sections with two rules.
