---
id: spec-158
title: "158: Agent baseline hygiene: routing matches manifests, one manifest narrowed, retired roles detected"
author: architect
timestamp: "2026-12-21T03:18:00Z"
status: approved
approved_by: operator (2026-12-21)  # at 2bd754690 (plus a one-word table-header lint fix in the approval commit), PR #1396, with the Council waiver, "i approve erratum 126-A3-E2 at 70190aba2 and spec 158 at 2bd754690, both with the Council waiver, merge 1404 and 1396 when ready"; erratum 158-E2 (§9): operator 2026-12-23, "approve and merge 1428 too" (PR #1428), said before the red-team read; its small corrections were made after; erratum 158-E3 (§10): operator 2026-12-24, at 1b47ccbce, PR #1455, with the Council waiver, "i approve erratum 158-E3 at 1b47ccbce with the Council waiver, merge 1455 when ready"
release: "0.7.6"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [agents, model-routing, manifests, baseline, 0.7.6]
---

# Spec 158: Agent baseline hygiene

> **Release:** `0.7.6`. **Author:** `architect`. **Revision 2** answers red-team read t_0094 (no P0, five P1, two P2). Revision 1 is draft PR #1396 at 96b1d07ea.

## 1. Scope

This spec fixes drift between files that should agree. It adds no capability, grants no new path or skill, and changes no validator or check output. It has three slices:

- **W1-S1:** routing data in `crates/delphi-engine/src/model_classes.toml` agrees with each role's manifest `default_tier`, and tests check what the selector actually picks.
- **W1-S2:** one manifest is narrowed (`administrator`), one false catalog claim is removed, and the stale context docs are cleaned up.
- **W1-S3:** `delphi doctor` detects retired role manifests in a home. It is read-only.

### Non-goals
- No new skill grant, write path, execute name or turn budget on any role.
- No change to `fact_check.rs`, `corroboration.rs` or `checks.rs` (§7).
- No new routing field: no `prefer_wide` (§5).
- No archive, removal or `--fix` for role manifests.
- The items in `missions/2026-10-23-foundational-design/wave2-agent-capability-council-brief.md`.

## 2. Premises

Checked by reading the files at revision `98ec277ca`, unless marked otherwise.

1. `model_classes.toml` has no `[roles.administrator]`, `[roles.advocate]` or `[roles.assistant]`. Those roles fall back to `[roles.default]` (`floor = "steady"`, `preferred = "steady"`).
2. `agents/investigator/AGENT.md` has `default_tier: workhorse`, and its frontmatter comment says the tier is the builder's (`specs/116` §8.3). `model_classes.toml` has investigator at `preferred = "quick"`. That is drift.
3. `agents/scout/AGENT.md` has `default_tier: fast`, and `preferred = "quick"` matches it. It is not drift, so revision 1's scout change is dropped.
4. `agents/assistant/AGENT.md` has `default_tier: fast` but routes to the default `steady`. That is drift.
5. `agents/advocate/AGENT.md` and `agents/administrator/AGENT.md` have `default_tier: workhorse`. Their explicit entries change no selection.
6. `agents/writer/AGENT.md` has `default_tier: workhorse` and `preferred = "steady"`. It is not drift, so revision 1's writer floor change is dropped.
7. `agents/administrator/AGENT.md` grants `write: ["missions/**/roadmap.md", "missions/**/councils/**"]`. Its own §2 item 4 gives roadmaps to the strategist and Councils to the orchestrator. Its persona and §2 item 2 say it changes nothing itself.
8. **Unverified:** `skills/CATALOG.md` §3 says `load-aware-scheduling` is authorized on orchestrator, builder and investigator, and none of the three manifests lists it.
9. **Unverified:** `context/model-capabilities.md` and `context/model-selection-evidence.md` name scripts that do not exist and show a superseded downscale arrow, and the evidence file is past its `2026-12-01` review date.
10. **Unverified:** some homes list `integrator` in `delphi_roster`, and there is no `agents/integrator/AGENT.md`.

Each slice starts by confirming its premises at its own base. A premise that fails drops its item, and the pull request body says so.

## 3. Requirements

### 3.1 W1-S1: routing matches manifests

1. **Rule.** For each role in the registry, built from `agents/*/AGENT.md` and never from a fixed count, map `default_tier` to a class: `fast` to `quick`, `workhorse` to `steady`, `frontier` to `deep`.
   - The role's resolved `preferred` must not be below the mapped class.
   - It may be above the mapped class only when the role has `plan_making = true`, as architect, strategist and red-team do today.
   - Anything else is drift.
2. **Changes.**

   | Role | Before (effective) | After |
   | :-- | :-- | :-- |
   | `administrator` | default: steady/steady | explicit `floor = "steady"`, `preferred = "steady"` (no change in selection) |
   | `advocate` | default: steady/steady | explicit `floor = "steady"`, `preferred = "steady"` (no change in selection) |
   | `assistant` | default: steady/steady | `floor = "quick"`, `preferred = "quick"`, `plan_following = true` |
   | `investigator` | `floor = "quick"`, `preferred = "quick"`, `plan_following = true` | `preferred = "steady"`; the rest unchanged |

   Any other role the rule flags at the slice's base gets only its `preferred` raised to the mapped class; its floor and plan flags are kept as they are, and it is listed in the pull request body. A fix that needs a floor or flag change, or drift above the mapped class on a role without `plan_making`, comes back as an amendment to this spec; it is never lowered here. The four rows named in item 2, including the `assistant` floor, are the only floor or flag changes this spec makes.
3. **Precedence.** Highest first. The slice writes this order into the file's header comment and adds no new step to it.
   1. **Host-first (`specs/098`).** A role adopted in a host session runs on the host's model, and this file selects nothing there. It governs only work that Delphi dispatches itself (seats and daemon workers).
   2. **Operator overrides.** A workspace `<workspace>/model-classes.toml` replaces this file as a whole. A per-role model pin in `config.toml` wins over class rules, where `specs/056` defines one. A workspace that replaced the file sees none of these changes.
   3. **Floor.** It is never crossed. The emergency class is not dispatch (`specs/056` §3.5).
   4. **Plan flags.** A `plan_following` role may ratchet below `preferred`, down to its floor (`[ratchet]`). A `plan_making` role does not ratchet.
   5. **Ranking** within the chosen class: the existing order, with cost as an input only (`specs/056` §10.3). There is no wide preference (§5).

### 3.2 W1-S2: manifest and catalog drift

1. **`agents/administrator/AGENT.md`, the only manifest diff in this spec:**
   ```diff
   -  write: ["missions/**/roadmap.md", "missions/**/councils/**"]
   +  write: []
   ```
   - It only narrows and adds no path. A later need for a write path comes back as an amendment.
   - Revision 1's `missions/**/admin/**` is dropped: it was a new grant, and the role writes nothing itself.
2. **Ratification and activation (`specs/001` §2.3; `specs/126` §17 and §18).**
   - In the core repository, merging the slice through `delphi merge` on the operator's words is the ratification (`specs/126` §18 item 1). Nothing else is asked.
   - In an installed home, the release that ships the narrowed manifest ratifies it when the operator runs `delphi update` (`specs/126` §18 item 2: `ratified_by: release`, bound to the shipped bytes). No separate card or approval is added.
   - A seat's unmerged edit to the manifest stays a draft, and the approved copy is used (`specs/126` §17).
   - A home whose `administrator` manifest is locally customized keeps its customization: the update writes no record for it (`specs/126` §18 item 2). With `delphi update --review`, or any pending update gate, the previous approved copy is served until the gate is answered; only an approval activates the new manifest, and a denial or an expiry leaves the approved manifest and its lock record unchanged.
   - The pull request body states the diff, the old and new hashes, and the pack cost (`specs/156`).
3. **`skills/CATALOG.md`.** Remove the claim that `load-aware-scheduling` is authorized on orchestrator, builder and investigator. The skill stays on demand. No manifest changes, and no skill grant is intended.
4. **Context docs.** Remove the references to missing scripts and the superseded downscale arrow from `context/model-capabilities.md` and `context/model-selection-evidence.md`. Set the evidence file's next review date and record what was re-checked.
5. **Resolved packs (`specs/106`).**
   - The compact and full packs served for `administrator` are built from the ratified file and show `write: []`, and their `pack_hash` changes.
   - The generated worker files and the catalog are regenerated, and the docs drift tests pass.

### 3.3 W1-S3: retired role detection

1. **Explicit retirement data.** The built-in registry (`specs/041`) gains a list of retired role IDs. Each entry has the replacement and the release that retired it. A retired ID is reserved: a custom, team or bundle role may not take it, and `doctor` reports such a collision as a reserved-ID conflict, not as a retirement. The check applies only to a manifest whose provenance is a past release (its `local/ratified.lock` entry says `ratified_by: release` and its hash matches the manifest's current bytes; a stale release entry beside a different current file is reported as a stale lock entry, and the current file is classified on its own provenance; a lock entry with no manifest file is reported as a missing manifest, never as a retirement); a custom, team or bundle manifest with a retired ID is the reserved-ID conflict, never a retirement. The first entry is `integrator`, replaced by `messenger`.
   - A role that is only "not bundled" is never treated as retired. Custom, team, core and bundle-supplied roles are not bundled either.
2. **`delphi doctor` reports, read-only.** For each role manifest the home holds or has ratified whose ID is on the retired list, it reports the ID, the replacement, and where the file or lock entry is. It writes, moves and deletes nothing.
   - A home role that is neither bundled nor retired gets no warning.
3. **No repair in 0.7.6.** There is no `--fix`, and `delphi update` removes no retired manifest. (It still installs and ratifies the release's own manifests as usual, which W1-S2 relies on.)
   - The operator removes a retired manifest by hand. The administrator may propose it on an operator-approved card (`propose_admin_action`).
   - `delphi_roster` keeps showing what the home holds until then.

## 4. Slices

The slices are independent. Each branches from `origin/main` after this spec merges. They may go as one same-spec bundle of 3 (`CONTRIBUTING.md`).

| Slice | Delivers | Depends on | Est. lines |
| :-- | :-- | :-- | :-- |
| `W1-S1` | the routing rule, the §3.1 changes, the precedence comment, selection tests | this spec | 80-140 |
| `W1-S2` | the administrator diff, the catalog fix, the context docs, regenerated worker files, effective-scope and pack tests | this spec, and `specs/126` §18 approved on `main`; its update test relies on §18's updater behaviour (AC-A3-E2-1) | 60-120 |
| `W1-S3` | the retired list, the read-only doctor check, tests | this spec | 90-150 |

## 5. Simpler alternatives considered

1. **Fix only the four routing rows and skip the tests.** Rejected. The drift came from the absence of a check, so without the rule test it returns.
2. **Add `prefer_wide` for the scout (revision 1).** Deferred.
   - The scout's class is not drift (premise 3).
   - "Wide" needs measured retrieval records (`[wide]`), which few candidates have.
   - It adds a ranking step that needs its own selection evidence.
3. **Add `load-aware-scheduling` to three manifests.** Rejected. It is a skill grant on three roles, each needing ratification, to fix a false sentence in a catalog.
4. **Give `administrator` a `missions/**/admin/**` path.** Rejected. The role changes nothing itself, so the honest scope is empty.
5. **Orphan detection as "not bundled", with `--fix`.** Rejected.
   - It would flag legitimate custom and bundle roles.
   - A removal path is an authority change this spec does not need.
6. **Keep the corroboration unification and `fix_hint` here.** Rejected (§7). They are not hygiene, and each needs a contract that deserves its own review.

## 6. Verification plan

Every slice runs the three repository gates (`AGENTS.md`). In addition:

| For slice | Criterion | Test |
| :-- | :-- | :-- |
| S1 | Every registry role, read from `agents/*/AGENT.md`, satisfies the §3.1 rule | `cargo test -p delphi-engine model_classes` (fails naming the role) |
| S1 | Actual selection: with a fixture candidate set holding one model per class, the selector picks each role's `preferred` class | same, calling the real selection function |
| S1 | Fallback: with the preferred class removed, selection follows `specs/056` and never crosses the floor; with a workspace `model-classes.toml`, the built-in changes have no effect; a plan-following role ratchets only to its floor | same |
| S2 | Effective permissions: with the resolved ratified `administrator` manifest, writes to `missions/x/roadmap.md`, `missions/x/councils/a.md` and `missions/x/admin/a.md` are refused | `cargo test -p delphi-engine` scope test |
| S2 | Customized home and review: an update leaves a customized `administrator` manifest as it was, with no new record; with `--review` pending, and after a denial or expiry, the previous approved copy and its lock record are unchanged; after an approval through `--review`, the narrowed manifest is served with a matching `ratified_by: release` entry | same, temp `--home` |
| S3 | Provenance: a release-ratified `integrator` is reported as retired; a custom `integrator` is reported as a reserved-ID conflict; a stale release lock entry beside a custom file is reported as stale, and the custom file as a conflict; a lock entry with no file is reported as a missing manifest | `cargo test -p delphi doctor` |
| S2 | Update activates without an extra step: in a temp home installed from the previous release, an update that ships the narrowed manifest serves it as approved with no card; a seat's unmerged edit to it is still a draft | same, temp `--home` |
| S2 | The packs (`specs/106`) show `write: []` with a new `pack_hash`; worker files and docs show no drift | `cargo test -p delphi --test docs`, pack test |
| S2 | `delphi lint` passes, and no skill-reference error | `cargo run -q --locked -p delphi -- lint --repo .` |
| S3 | A temp home holding `integrator` gets one report naming `messenger` | `cargo test -p delphi doctor` |
| S3 | A temp home holding a custom role and a bundle role that are not bundled gets no retirement report, and both files are unchanged | same |
| S3 | `doctor` writes nothing: home file hashes are equal before and after | same |

## 7. Deferred to a later spec

These carry open findings from t_0094 and are recorded in the wave 2 brief. A later spec that takes one up must meet the contract stated here.

1. **`fact_check::cluster_origins` on `corroboration::support`.**
   - It must state which verdict changes are allowed, before and after. The expected direction is only corroborated-to-weaker, as mirrors collapse into one origin, with a fixture table.
   - It must state what may cross the validator's blind boundary (`specs/040` §7.2), and test that no source text or `verify_source` path reaches the validator.
   - It needs its own red-team read.
2. **`fix_hint` on check refusals.**
   - Text owned by the check and bounded in length, with no excerpt of the checked input.
   - Pass/fail is unchanged.
   - An optional field, so old readers keep working.
   - Tested on every text kind.
3. **Other deferred items.** The `writer` `spec-driven-build` grant, the `red-team` and `strategist` turn budgets, `architect` skill trimming, the `tui-design` and `accessibility-audit` coverage of `app/`, orchestrator `plan_making`, the writer floor, and `prefer_wide`. Each is a capability or policy change, not drift.

## 8. Options considered (erratum 158-E1, approved 2026-12-21; `specs/124` §7)

**Status: approved at `9fea16b84`.** `approved_by: operator (2026-12-21)  # PR #1406, with the Council waiver, "i approve erratum 158-E1 (#1406, 9fea16b84) with the Council waiver. merge 1406 and 1402, 1403 and 1405 when ready"`. Red-team read t_0113 accepted. This section adds the record `specs/124` §7 requires of a spec numbered above 124. Spec 158 merged without it, and the repository lint test (`lint::tests::the_options_rule_starts_as_a_warning_and_the_repo_has_no_finding`) fails on `main` because of that. It changes no requirement, slice or test of §3 to §7.

The question is how routing data is kept in line with each role's manifest (§3.1). §3.2 and §3.3 are not design choices of this kind; their alternatives are in §5 (items 3 to 5).

1. **Conventional: fix the drifted rows by hand, and pin them with a fixed-table test.**
   - Edit the four rows of §3.1 item 2, and add a unit test that lists every role's expected class.
   - **Test:** the table test passes on the edited data.
   - **Why not chosen:** the expected classes live in a second hand-written list. The next manifest change drifts from it exactly as the routing data did, so it repeats the defect with a test attached (§5 alternative 1).
2. **Removes a named constraint ("routing data is a separate file from the manifests"): derive each role's class from its manifest `default_tier` at load, and delete the routing rows.**
   - **Test:** a selection test that reads only `agents/*/AGENT.md` and checks each role's chosen class, plus the `specs/056` fallback and floor tests. As written, this design drops two behaviours that key on the routing rows: a workspace `model-classes.toml` override would no longer replace a role's class, and a `plan_making` role's plan flag would have no row to sit on. Keeping them means changing how the selector uses `model-classes.toml` (for example as a sparse overlay on manifest-derived defaults), not necessarily its format; either way it is a selector redesign.
   - **Why not chosen for 0.7.6:** the selector's input contract changes. Workspace `model-classes.toml` overrides, floors and plan flags (`specs/056`, `specs/098`) all key on the routing rows, so removing them is a selector redesign with its own migration of homes. That belongs to a later spec if the invariant test of option 3 keeps finding drift.
3. **By a named method, invariant-based testing (a property checked over the whole registry, not over examples): keep the routing data, and assert the §3.1 rule for every role read from the registry, with actual selection and fallback.**
   - **Test:** §6, the three S1 rows. The rule test fails naming the role, and it covers roles added later with no test edit.
   - **Chosen.** It catches the drift this spec fixes: a role whose routing `preferred` class no longer matches the class its manifest `default_tier` maps to, for any role, after any later edit to either side. A manifest edit that keeps the §3.1 rule true is not drift, by that rule. it leaves the selector contract and homes unchanged, and it is the smallest change that stops the defect recurring.

## 9. Erratum 158-E2: the orchestrator's pack loses repeats, and empty scopes get no section (operator, 2026-12-23)

**Status: approved** by the operator on 2026-12-23: "approve and merge 1428 too". The words came before the red-team read; the corrections under Review were made after them. Proposed 2026-12-23 at the operator's request to shrink the orchestrator's pack where nothing is hurt, after the replay test of the cuts the operator asked for passed (the request named the role by its theme name, which this file does not quote). It adds no capability, path, skill, tool or turn budget, and it changes no gate, approval, merge, taint, delegation or one-header rule. It is drift of the kind §1 covers: text that repeats what the pack already carries, and sections with nothing in them. §3.2 item 1's "only manifest diff in this spec" (and the slice table) covers W1-S2; this erratum adds the orchestrator's.

1. **Orchestrator manifest (`agents/orchestrator/AGENT.md`).** The served text drops what another part of the same pack already says:
   - the title's file path (the pack header names the role);
   - the retry ladder and cross-family pairing, merged into one bullet that points at `[H-007]`, which is in the pack and states the ladder, and `specs/003` §3.2, its source;
   - the Council details, pointing at charter §3.2 and `[H-001]`, both in the pack;
   - the Rule of 25 reduced to its three caps;
   - relative links to specs and context files, written as `specs/NNN` (a host cannot follow them);
   - the `specs/116` §5 citation on the closing line, and the 26th-rule remedies, which the `context/heuristics.md` header and charter §6 state (the compact pack omits §6).
   Five texts the operator's replay also cut stay, because approved specs pin them word for word and tests check them: the canonical-ID blockquote ("behavior comes only from this file and [GOVERNANCE.md]", `specs/106` §18.4 item 3), "keeping material dissent (§14.4)" (`specs/087` §14.7), the citations "(107 §10.2, §12)" and "(107 §12.4)" (`specs/107`-A4), and the role-creep clause "never builds code or edits specs to save a dispatch (§2 item 11)" (`specs/107` §10.2, manifest §3). Cutting any of them needs an amendment of the spec that pins it.
   Two texts that only apply inside Delphi move behind `<!-- inside-only -->` markers instead of being cut, so Delphi's own prompt keeps them: the "Knowing your seats" heading of item 6 (`specs/082` premise 4 names it), and, of item 8, only the `kb_search` phrase ("`kb_search` with `about: true` inside Delphi; in a host"). Hosts keep the rest of item 8 as `specs/106` 106-A9 worded it for the host's own tool: "`search_kb`, which searches the release's own specs and reference, `specs/064` §7". The manifest's marker count, 12 in `specs/106` §18.4 item 6, becomes 14 (seven blocks).
2. **Seeded orchestrator lessons (`memory/agents/orchestrator/lessons.md`).** The scope line states its caps in plain text, not LaTeX, and names `specs/004` without a relative link.
3. **Empty scopes (`crates/delphi-engine/src/workspace.rs`).** A heuristics scope (team, operator, workspace) or a lesson file (operator, workspace) whose body is only H1 title lines (`# `) and blank lines gets no section in any role's pack or Delphi's own prompt. A file with any other line keeps its section as before, including an H2 to H6 heading (a rule may be written as one) and a line such as `#[deny(warnings)]`. The release scope is unchanged: it keeps its section even when its file is only a title.

**Verification.** The three repository gates. `a_rule_file_of_headings_only_is_empty` (unit) and `no_pack_carries_a_section_for_a_scope_with_nothing_in_it` (every served role, compact and full, on a home `delphi init` seeds). The G1 fixture test (`the_orchestrators_markers_change_no_word_and_its_daemon_side_body_is_unchanged`) carries the same text edits in its frozen body, so it still proves that the markers change no word. The pack-size pins and the budgets (`BASE_PACK_CAP`, `CARD_BLOCK_MAX`, `WHOLE_PACK_MAX`) are unchanged; every pack is smaller.

**Review (red-team, gemini, ask t_0006, 2026-12-23, at head `45d6c7964`): verdict "changes".** Changed in answer: item 8 keeps the host wording of `specs/106` 106-A9 and hides only the `kb_search` phrase (one marker block fewer, 14 markers); the release scope is never skipped; emptiness counts only H1 title lines and blank lines, so a rule written as an H2 to H6 heading, or a line such as `#[deny(warnings)]`, is no longer dropped (every file `delphi init` seeds is still empty under the stricter rule: titles only); the text of items 1 and 3 says what the `[H-007]` pointer and the 26th-rule remedies rest on, that this erratum adds a manifest diff to §3.2 item 1's, the right `specs/107` reference, the marker count, and that Delphi's own prompt is affected too. Answered without a change: the G1 fixture and the every-role test it reported missing are in the pull request, outside the files it was given; its worry that a blind Round 1 is lost from the compact pack does not hold, since the charter §3.2 excerpt in the compact orchestrator pack carries "Blind Parallel Round 1 (anti-anchoring)" (checked on a pack rendered by the built binary on a scratch home). The final text was not read again.

**Behaviour evidence (frozen-prompt replay, not a gate).** In the operator's testing ground the orchestrator pack with and without these cuts gave the same speech, assignment and malformed-answer rates on one party-pick decision (4 tries per family, three families) and two leader turns (3 tries each). The samples are small and from one game; whole-game effects are not measured.

## 10. Erratum 158-E3: the messenger's manifest tier rises to match its routing (operator, 2026-12-24)

**Status: approved** by the operator on 2026-12-24, at `1b47ccbce`, PR #1455, with the Council waiver: `approved_by: operator (2026-12-24)  # "i approve erratum 158-E3 at 1b47ccbce with the Council waiver, merge 1455 when ready"`, recorded by the orchestrator session that holds the operator's turn. Proposed the same day at the operator's request: "draft the erratum raising the messenger to steady". The cross-family red-team reads (t_0229, t_0230) came before the approval.

**Why.** Building W1-S1 found a row that §3.1 cannot settle. The rule maps the `messenger` manifest's `default_tier: fast` to `quick`, but `model_classes.toml` routes the role at `preferred = "steady"` with no `plan_making`. That is drift above the mapped class on a role without `plan_making`, and §3.1 item 2 sends it back as an amendment and never lowers it there. Premises 1-6 do not mention the messenger. The operator chose to raise the manifest rather than lower the routing or carve out an exception.

1. **Messenger manifest (`agents/messenger/AGENT.md`).** `default_tier` goes from `fast` to `workhorse`. Nothing else in the manifest changes: `cognitive_profile` stays `fast-triage` (so its thinking budget stays 0), and its access scope, skills, turn budget and `host_servable: false` are as before. The manifest's blake3 changes. It reaches a home on the path in item 4.
2. **Routing data.** The `[roles.messenger]` row in `crates/delphi-engine/src/model_classes.toml` is unchanged (`floor = "quick"`, `preferred = "steady"`, `plan_following = true`). With item 1, the §3.1 rule finds no drift on the messenger, and W1-S1 proceeds as written, with no exception in its rule test.
3. **What changes in behaviour.** The manifest tier is the tier a role *starts on* in work Delphi dispatches itself, so raising it is a real change, not only a label. After an operator override in settings (`[roles.messenger] default_tier`, which still wins), the effective tier is read in these places, and each moves from `fast` to `workhorse` for the messenger:
   - **Delphi-dispatched spans.** A messenger span whose handoff names no tier starts on the effective tier (`Engine::plan_of_child` and the span start in `engine.rs`, through `default_tier_of`). Delphi-run messenger work therefore moves from the fast model class to the workhorse class, with the token cost that implies. Its thinking budget stays 0: it comes from `cognitive_profile: fast-triage`, which does not change, unless a handoff sets one.
   - **`dispatch_agent`'s tier check.** A request to run the messenger at `fast` is refused as a lowering (a model is never stepped down to save cost), and `frontier` still needs a `tier_reason`.
   - **The grade step** an attempt records (`engine.rs`, rank of the span's tier minus the role's default).
   - **The briefing's proposed seat tier** (`briefing::seat_tier`), which starts one step higher for a messenger seat.
   - **Council seat plans and the host Council's tier refusal** (`council.rs`, `app_decisions.rs`), if the messenger is ever seated (no current Council seats it).
   - **Display:** the role's tier in packs, `delphi settings`, the app's settings view and the host roster.
   The routing selector in `model_classes.toml`, which already prefers `steady` for the messenger, does not change. Tier is model selection only: the manifest's access scope, skills, execute names, turn budget, approval tiers and outbound rules are unchanged, so no authority widens. A host session that adopts the messenger runs on the host's own model, as item 3.1 of §3.1 states; Delphi seats such a session asks for are dispatched spans and follow the first bullet.
4. **Update path.** As in §3.2 for the administrator: only the operator-run update of a signed release may replace an unmodified shipped messenger manifest with no card; a customized manifest is left as it is on disk and stays served; under `--review` the last ratified manifest is served until the operator approves, and a denial changes nothing. W1-S1's drift rule covers the shipped manifests in the repository only, not a home's customized manifest or an operator's tier override, which may legitimately stay `fast`.
5. **Tests.** The manifest-tier pin in `crates/delphi-engine/src/workspace.rs` (`("messenger", …, "fast")`) becomes `"workhorse"`. W1-S1's rule test runs over every shipped manifest with no messenger exception. Engine tests pin the behaviour in item 3 with a distinct fake model per tier, and assert which model the provider request names, not only the recorded tier: a messenger span with no handoff tier requests the workhorse model with thinking budget 0; with the operator's `fast` override it requests the fast model. Both sides of `dispatch_agent`'s check are pinned: an explicit `fast` for the messenger is refused under the shipped default and accepted under the operator's `fast` override. Update tests in the form of the W1-S2 administrator tests: unmodified manifest updated with no card; customized manifest left alone; under `--review` the previous ratified manifest is served until approval and a denial changes nothing.

**Verification.** The three repository gates, the tests in item 5, and W1-S1's own acceptance criteria.

**Review (red-team, openai, ask t_0229, 2026-12-24, at head `7ffe946b9`): verdict "changes".** Its P0 read erratum E2 as new because the read diffed against a stale local `main`; E2 is already on main and this branch does not change it. Changed in answer: item 3 now lists every reader of the effective tier found in the code, including the dispatched-span start and `dispatch_agent`'s check, and says plainly that Delphi-run messenger work moves to the workhorse class; item 4 states the update path and the drift rule's boundary; item 5 adds engine and `--review` tests. A confirming read (t_0230, at `1b1c3d28c`) found those P1s closed and asked that the engine tests check the model the request names, with a fake model per tier, and both sides of the tier check; item 5 now says so.

**Not in this erratum.** No other role's tier or routing row changes. The §3.1 table and its rule are unchanged. Lowering any role is still never done under this spec.
