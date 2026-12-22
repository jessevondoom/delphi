---
state: built
date: 2026-12-17
title: "the lift: private research on local pages; private_to_models all by default with a deny option"
eval_waived: "the slice changes which records a local topic page may be written from and where private index rows are filed; how public rows are chunked and ranked is unchanged, and the ordinary search excludes the filed-apart rows as before"
---

Built 2026-12-17 on branch `build/141-f` (from `origin/main`). Draft PR; not merged.

## What was built

- **`[library] private_to_models`** gains `all`, the shipped default (no `[library]` table means `all`); `deny` and `allow` keep their older behaviour. Parser `de_private_to_models`, typed as `PrivateToModels`. Schema, `config.example.toml`, `docs/reference/config.md` updated.
- **`check_for_seat`** takes the mode and no longer refuses under `all`.
- **The lift (§2.6)**: `library_topics.rs`, `topic_gather.rs`, `topic_seed.rs` and `research_index.rs` carry private and internal research. The seed and the gather always hold it; a written page's writer is stripped of it unless the mode is `all` (under `deny` and `allow` the check scope is external). The seed page keeps it.
- **Index**: private topic records, their answers and claims resting on private sources are listed under `research/internal/`, excluded from every ordinary search unless `SearchOpts.include_internal`, which two callers set: the topic gather, and a seat's start retrieval (`retrieval.rs`) when the workspace's config says `all` (or has no config, the default); a session handed such a row is marked for it (`shared_research::marks_of`).
- **Lines**: `init`, `research setup` and `handling status` print the plain line naming `deny`; `status` shows the value (and `private_to_models` in `--json`); `kb health` (text mode) prints the pages line when the mode is not `all`.
- **Tests**: AC-11, AC-12, AC-13 (`label::tests`), AC-18 `handling_cmd::tests::setup_and_status_say_what_private_to_models_is` and `crates/delphi/tests/private_to_models_lines.rs` `setup_and_status_print_what_private_to_models_is_on_stdout`, config and egress tests; six existing tests updated for the lift.

## Ambiguities met

1. Under `allow` the writer's family is unknown at page-build time, so pages are built as under `deny`.
2. "Filed apart" is the `research/internal/` prefix; a session is handed such a row only under `all` and is then marked for it.
3. Evidence packs and `merge_packs` stay withheld for private runs.
4. Library-private source excerpts and outline rows stay out of the seed.
5. No council-seat caller of `check_for_seat` exists on main; AC-11's seat part is tested at `check_for_seat`.
6. `personal` claims are still not listed in the index.
7. `doctor` still warns on `allow` only.

## Red-team fixes (2026-12-17, uncompiled until a slot)

- P0 titles: under `deny`/`allow` a topic that follows private research is written with the neutral title `A private research topic`; the stored page keeps the topic's own title for the local view; other private topics are left out of `TOPICS` and the hatnote.
- P0 index labels: `Labeller::path` resolves `research/internal/` paths to their records (fail closed otherwise); test on a refreshed, embedded index and `kb::seed_export`.
- P1 policy reader: `PrivateToModels::read_checked`; status reports `unverified` for a malformed, non-table or unreadable config.
- P1 AC-11: `retrieval::span_start` includes private research under `all` only; rebuild result is no longer discarded. No real two-family model-request path exists on main.
- P1 AC-13: `dev/lift-proofs.sh` runs every registered proof (and the app's) requiring exactly one passing test; the guard rejects `cfg`/`ignore` and checks the script's list. The script is not yet part of `gate.sh`.
- P2 AC-18: `crates/delphi/tests/private_to_models_lines.rs` asserts stdout.

## Red-team rounds 2 and 3 (2026-12-17)

- Round 2: public pages carry no private neighbour in `TOPICS`, hatnote or "See also" (`Library::navigation_topics`); an `all` -> `deny` switch keeps a private page's units and stored drafts from a validator; `dev/lift-proofs.sh` runs each proof `--exact`.
- Round 3 title provenance: a title a writer proposes is refused when its brief held private material; a topic whose stored label carries `library_private` counts as privately titled (`title_is_private`), and is left out of other pages' navigation. The export test now uses overlapping titles that would render a link.
- Round 3 replay provenance: `page_draft_failed` saves `private_brief`; under `deny`/`allow` a draft that is private or has no classification (legacy) is skipped; the assembled evidence is checked again at the validator boundary (`replay_topic_draft`, `mark_units`). The replay test is at `Library` level, not through the daemon.
- Round 3 idle starvation: `Library::next_page_to_judge` passes a private page over under a restrictive mode, untouched.
- Round 4: own-title masking uses `title_is_private`; the brief's class (`Gathered::brief_private`, over title, outline and evidence, before stripping) and the topic slug are saved with each failed draft; `Library::replay_target` finds the topic by slug and refuses private and legacy drafts under `deny`/`allow`; the idle tick tries each candidate and goes on after any privacy refusal (`is_privacy_refusal`). The post-gathering skip is tested only as the predicate, not through an `Engine`.

## Follow-ups

- `crates/delphi/tests/must_run.rs` covers env-switched test families (`DELPHI_REQUIRE_*`, required by a CI job), not sink proofs by name or pattern, and it is a merge-gate path (`merge-gates.toml`), so it is not touched here. `dev/lift-proofs.sh` stays as the runner. **Follow-up gate-path PR:** add the registered sink proofs (and the app's `export_refuses_a_private_page`) to `must_run`/CI; `gate.sh` and CI are untouched in this PR.
- No family-routed model-request path exists on main, so a real two-family Council test is not possible yet (AC-11 is tested at `check_for_seat` and `span_start`).

## Erratum 141-E1 (2026-12-22): the slice contract and what was built

Built against `specs/141` §10 (approved, revision 1e), which replaces the per-place patches of rounds 1 to 5 with one rule.

| Criterion | Test (`crates/delphi-engine`) |
|---|---|
| AC-141-E1-1 | `library::topics::origin_tests::title_origin_survives_rebuild` |
| AC-141-E1-2 | `library::topics::origin_tests::deny_masks_title_on_every_rebuild` |
| AC-141-E1-3 | `library::topics::origin_tests::fallback_lead_carries_origin` |
| AC-141-E1-4 | `library::topics::origin_tests::replay_reads_origin` |
| AC-141-E1-5 | `library::topics::origin_tests::origin_lowered_only_by_operator` |
| AC-141-E1-6 | `library::topics::origin_tests::detached_copy_resolves_origin` |
| AC-141-E1-7 | `library::topics::origin_tests::policy_matrix` |
| AC-11, AC-12, AC-13 | `label::tests::ac11_…`, `label::tests::ac12_…`, `label::tests::the_lift_requires_every_sink_test` (unchanged) |

- **`topic_origin.rs` (new).** One origin record per file, `library/topic-origins/<id>.json`, written once (`create_new`); it holds item ids with fingerprints and hashes of the title, slug and question, never their text. `resolve` joins the stored label with the items read now and writes new marks back as an atomic union under a per-topic `flock` (re-entrant within a thread); `relabel` lowers only where every item's fingerprint is the stored one; `capture` takes title, slug, question and origin record id from one snapshot under the lock.
- **Wired:** `topic_create`/`topics_from_research` record the origin; a research record named again and a writer's accepted title each write a new record; `Labeller::page` joins the origin label for a topic page (so the sidecar label, every sink, the index and `page_holds_private` read it); `topic_rebuild` captures under the lock, masks title and fallback lead (`Seed::with_leads`) when the origin label is not empty and the policy keeps it from the route; `topic_store` publishes under the lock and refuses a page built under an origin that has since changed; `page_draft_failed` logs `origin_record` and `brief_items`; `replay_target` ignores `private_brief` and reclassifies the payload (origin, brief items, the draft's cites) under the setting now; `delphi handling relabel` gives legacy topics an origin record and lowers origin records; the daemon's rebuild calls `topic_reorigin` first.

### Ambiguities met (erratum)

1. **Fingerprint.** §2.1 item 4's fingerprint holds the mark-bearing facts, so the operator lowering a mark would always change it and §10 item 2's relabel could never lower. An origin item's fingerprint here is its *identity* (research record: id, question, created; claim: id, text; source: id, type, url; record: path); a replacement changes it, a lowered mark does not.
2. **"A rebuild from a new origin gives a new slug"** conflicts with `specs/139` §2.4 item 4 (a topic with a writer's page keeps its slug for good). `topic_reorigin` re-slugs only a topic with no writer's page; one with a writer's page keeps its slug, and its new record names the old one (`slug_from`), so the title stays at every mark. AC-141-E1-6 is tested on a topic with no writer's page.
3. **Legacy topics** (no origin record) are every mark at a sink until `delphi handling relabel` or a rebuild gives them one; a writer-titled legacy topic keeps its stored label's marks as a floor no relabel lowers.
4. **`allow`.** The daemon does not know whether the writer's route is the host's family, so `allow` masks as `deny` there; `Library::with_route_foreign` decides it where the route is known (AC-141-E1-7).
5. **No workspace.** A research item read by a reader with no workspace is every mark for that use and nothing is written back; an item recorded without one is every mark for good (no later read adopts a version), until a rebuild from a new origin read from a verified snapshot.
6. **A draft's cite** of a claim or source that cannot be read is every mark under `deny`: such a draft is not replayed.

### Erratum red-team read 1 (`t_0128`, gpt-6.2-sol, verdict: changes) and the fixes

- P0 creation bound to the snapshot: `NewOrigin::snapshot` binds the research record version the title came from (`topics_from_research`, `topic_reorigin`); a different version at creation is every mark.
- P0 pending fingerprints: no adoption; a record made with no workspace is every mark until a rebuild from a new origin.
- P0 reorigin mixed snapshot: the rename happens first under the old (every-mark) origin, then the new origin is written at the final slug; the rendered page stays bound to its old origin (`page_origin_record`) until rebuilt.
- P1 identity: a research record's fingerprint includes `subject`; a source's its `content_hash`. A `record/` item is still its path (open, see below).
- P1 relabel race: a topic page is re-read, relabelled and written under its topic lock; `topic_store` refuses a vanished sidecar; a legacy research topic with no follow history gets every mark as its floor; the origin's own `topic_id` is an item.
- P1 navigation and replay: a stored page's `page:` links are bound by the linked topics' origin records (`link_origin_records`), joined into its label; replay refuses a non-string `brief_items` entry and a cite that cannot be read.
- P2: the validator guards use `strips()` like the rebuild.

### Erratum red-team read 2 (`t_0133`, gpt-6.2-sol, verdict: changes) and the fixes

- P0 title provenance: an origin made from a snapshot whose version differs now stores the snapshot's fingerprint, never the live one, so it reads as replaced at every use and no relabel lowers it. A writer's title is bound to every item of its brief (`brief_items`: claims, sources, passages, outline spans, packs), keeps the old origin by reference (`slug_from`) and joins the origins of the topic titles the writer was shown.
- P0 reorigin rename: the old origin's stored label is raised to every mark (`topic_origin::raise`) before the rename publishes the new title.
- P0 replay provenance: a failed draft logs each brief item's fingerprint (`brief_prints`) and the origins of the topic titles the writer was shown (`nav_origins`); replay refuses an item not at its logged version, an entry without them, and a labelled navigation origin.
- P1 navigation: the writer's `TOPICS`, hatnote and "See also" titles are read together with their origin ids (`navigation_topics_bound`); the stored page binds those ids, not ones read again at publication.
- P1 stale sidecar: following a record re-reads the topic under its lock and refuses, rather than restoring a pre-lock copy, when it is gone.
- P1 privacy-only change: a use's last check reads each item again and starts over when its label carries a mark the use's total lacks, as well as when its fingerprint changed.
- Still open: a `record/` item's fingerprint is its path (same-path replacement is not caught); a writer's title's items are read after the model returns, bound by their identity fingerprints, not by a version captured when the brief was assembled.

### Erratum red-team read 3 (`t_0137`, gpt-6.2-sol, verdict: changes): open, not fixed (round cap reached)

- P0 title provenance (open): a writer's title origin reads its items live after the model returns (empty snapshot); a replacement during generation binds the title to the replacement; `record/` fingerprints are path-only; shown peers' origins are folded into the label, not kept as dependencies.
- P0 replay provenance (open): `brief_prints` is taken when the draft fails, not when the writer gets the brief; path-only `record/` fingerprints.
- P0 reorigin partial failure (open): if the rename succeeds and the new origin is not written, the new title stays with the old origin; `raise` changes the label, not the floor, so a later relabel can lower it.
- P1 creation race (open): two creators that both see no sidecar serialise on the lock and the second overwrites the first.
- P1 deadlock (open): concurrent writer-title publications of A and B each hold their own topic lock and resolve the other's origin.
- Closed in round 3: navigation origins captured with the titles; the vanished-sidecar restore; a label-only change at a use's last check; fallback lead masking on the rebuild path.

## Erratum 141-E2 (§11, approved 2026-12-22 at `21e9c697e`): labels captured with the text

§11 replaces §10's fingerprints and version checks. The slice now carries AC-141-E2-1 to 5 beside AC-141-E1-1 to 7.

| Criterion | Test |
|---|---|
| AC-141-E2-1 | `library::topics::origin_tests::label_captured_with_brief` (a `record/` passage lowered in place while the writer writes; a `research/` record turned public between its read and the publish) |
| AC-141-E2-2 | `library::topics::origin_tests::peer_raise_propagates` |
| AC-141-E2-3 | `library::topics::origin_tests::replay_uses_captured_labels` |
| AC-141-E2-4 | `library::topics::origin_tests::relabel_is_per_topic` |
| AC-141-E2-5 | `library::topics::origin_tests::publish_atomic_no_deadlock` |
| AC-141-E1-5, E1-6 | rewritten to §11: lowering is `relabel --topic --record` only; a replaced item no longer reads as every mark by version, the captured label stays |

- **`topic_origin.rs`, rewritten.** A record holds items (ids only), the stored label (the union captured with the text, plus write-backs), `deps` (exact peer origin record ids read with their text; the replaced record when old text is kept) and `slug_from`. No fingerprint. `resolve` walks every reachable record (deps and `slug_from`), joining stored labels and current item labels, between two reads of the lowering epoch, and starts over if it moved; missing, corrupt or cyclic records are every mark; new marks are written back into the root record only, under that record's own short leaf lock (no topic lock). `relabel_topic` (`delphi handling relabel --topic <slug> [--record <id> [--drop-dependency <id>]...]`) writes a new record with an empty stored label, refuses a stale `--record`, and advances the epoch. `replay_label` unions the stored brief label, the effective labels of the brief's origin records and its direct items' current labels under one epoch.
- **Lowering epoch:** three counters read together: `topic-origins/lowering-epoch` (relabel), and a `lowering-epoch` file in each handling store (library and workspace), advanced whenever `Handling::change` removes a trait.
- **Capture.** `topics_from_research` passes the label read with the question; `topic_rebuild` sets `Gathered::brief_label` from the brief's items (and `brief_private`) when the brief is built, before the writer is called; the writer's title record takes that label, `brief_items`, the navigation origins as deps and the old record as `slug_from`.
- **Publish.** Rename (`topic_rename`), retitle and `topic_reorigin` write the complete new record first, then title, slug, question, origin id (and `page_origin_record`) in one atomic sidecar write (`write_topic_side` is now temp + rename). `topic_reorigin` fires when a research-derived title's record now gives a different title or question.
- **Locks.** `topic_origin::lock` refuses a second, different topic lock in the same thread; `resolve` takes no topic lock. A first-time creator locks the slug and looks again under the lock; one that finds a sidecar follows it.

### Choices made (E2)

1. Write-back takes a per-record leaf lock rather than the topic lock (§11 item 6 says "only the lock of the topic being written"): it is held for one read-union-rename and never while any other lock is taken, so a publication holding its own topic lock can write back into a peer's record without taking the peer's topic lock.
2. The research record's own `private` flag has no lowering path in production (only a raise); the epoch counts handling-trait removals and topic relabels. A test that lowers a research record by editing it does not advance the epoch.
3. The captured brief label is read when the brief is built (after gathering), joined with `brief_private` classified when the material was read; a record's label is its handling traits, which have no content version.
4. A writer's title is still refused when the brief is private at publish time (slice F's earlier rule); one accepted after an item was lowered keeps the captured mark.

### 141-E2 red-team round 1 (t_0147, t_0148, t_0151, t_0153) and what changed

- Every lowering (a handling trait removed, a topic relabelled) advances its epoch before and after the lowered state is written; an epoch file that exists and cannot be read fails closed (every mark for a resolution, nothing lowered for a writer).
- A topic page rebuild reads the epoch before its material's text is read (`Gathered.read_epoch`); if any lowering happened by the time the brief's labels are read, the brief is every mark.
- A new slug is published with a no-clobber hard link (`write_topic_side_new`), shared by first-time creators and slug-changing renames; a creator that loses follows the record there.
- Leaf locks live in `topic-origins/leaf-locks/`, apart from topic locks; a malformed `deps` or `slug_from` makes the record corrupt (every mark).
- Replay re-checks the logged provenance after the material is gathered, right before the validator; the log's origin records must include the draft's own title origin.
- A topic page that names other topics with no binding, or holds a malformed binding, is every mark.
- Tests: E2-1 checks the passage reached the writer and moves the reorigin change to after the read and before the record; E2-2 resolves the two-item origin and counts the restart; E2-3 asserts the refusal reason and an eligible control; E2-5 checks each failure on its own fixture with no destination published, both writers inside the write at once with exact peer origin ids, and both creators at the hook.
- Not changed: a seat's start retrieval treats a missing config as `all` (the shipped default; a daemon with no config runs `all` too).

### 141-E2 red-team round 2 (t_0156, t_0157, t_0158, t_0159) and what changed

- A lowering makes its epoch odd, under the epoch file's lock, from before its write until after (`handling::begin_lowering`, `Lowering::end`); a reader treats an odd epoch as in progress and starts over (up to 40 tries, 25 ms apart, then every mark); an odd epoch whose lock nobody holds (a lowering that stopped part way) is settled by the next reader. Test `lowering_in_progress_is_never_read_as_stable`.
- A first-time creator looks for an alias of its slug again under the lock.
- A relabel keeps an already rendered page bound to the record it was rendered under (`page_origin_record`) until the page is built again.
- A page with fewer link bindings than links to other topics is every mark.
- Replay: the second provenance check must see the same topic (slug, origin record, version) as the first, and the policy must be unchanged, or the draft is not sent; unit judging re-checks the policy and the page after gathering.
- `delphi handling relabel --topic --record` is refused inside an agent seat and without a terminal, as `clear` is.
- Seed rows 2-4 reached only through a private followed record are private spans.
- Tests: the publication race now meets at a barrier after each publication holds its own topic lock; creators finish within a bounded wait; the missing-dependency case uses a fresh child; the private index export is checked by vector key.
- Accepted as recorded, not changed: a missing workspace config means `all` at start retrieval (the shipped default); `topic_create`/`topic_create_titled` with a research origin read its label when called (their production caller, `topics_from_research`, passes the label from its own read; the others are tests); AC-11's two-family request test is not run; replay and unit judging are tested at `replay_target` and through the page tests, not through a validator spy on the idle loop.

### Operator decision 2026-12-22: four fixes and test gaps, one scoped read

Operator, verbatim (relayed by the coordinator): "send 1405 back for the four fixes and test gaps with one scoped read; if new design problems appear, ship deny and allow as not yet guaranteed in 0.7.6".

- Link bindings are matched to each title by slug (`{"slug", "origin"}`); a linked topic with no binding of its slug, a binding whose record was made for another topic, or a binding not of that form is every mark. Test `link_bindings_match_each_title`.
- Replay is refused at the validator's dispatch (`replay_topic_draft` takes the logged entry and runs `replay_target` itself); the log holds a digest of the brief's manifest (items, origin records, labels) and an entry whose manifest is not whole is refused. Tests `replay_reads_origin` (now through the dispatch, with partial and changed manifests), `replay_uses_captured_labels`.
- A retitle plan carries the title, origin record and title source it was planned from, and is applied only if the topic still has them, checked under the topic's lock. Test `a_stale_retitle_plan_is_not_applied`.
- A slug is reserved for good by the first topic to publish at it (`topic-origins/slug-reservations/<slug>`, made `create_new`, by creators and moves alike); a creator that finds it reserved by another topic takes the next free slug. Test `a_slug_moved_through_is_not_taken_by_a_creator`.
- Test gaps: `lowering_in_progress_is_never_read_as_stable` now holds a real lowering after its write and before its end and waits for the resolver to start over (hooks, no sleeps); the idle pass's loop is `page_validate::first_judged`, tested with `mark_units` as the dispatch (a page refused after gathering, then a public one judged); AC-11 captures the writer's request for a same-family and a foreign route under `all`, `allow` and `deny`.
- Not fixed, by §11 item 3: the policy can tighten between the last recheck and the send; a send is judged once, at send time.
- Scoped read `t_0168` (diff since `248b6ac95`): verdict changes. Class (a), fixed: a binding is accepted only when its record is shown to have been made for the topic its slug names now (a slug that names no topic, or an unreadable record, is every mark); the titles the writer was shown are recorded apart (`shown_topics`) and each must have its binding (a page with bindings and no such record is every mark); a slug reservation is written whole (temporary file, hard link) and only one read and found to be the topic's own lets it publish; the replay evidence test uses an eligible logged entry in both arms and asserts the refusal reason. Class (b), P2, not fixed: a publication that fails after its slug's reservation leaves the slug reserved for good (no stranded empty reservation since the reservation is written whole; recovery of an unused reservation is not defined by §10/§11).
- Confirming read `t_0169` (by the coordinator, on `5508348e5`): no reopening of the title or replay provenance P0s; two class (a) P1s and one P2 fixed. A malformed entry in the linked or shown title lists is every mark, never skipped (`link_bindings_match_each_title`: a shown-only title whose slug is null, a link that is not a slug). Temporary files for a sidecar and a slug reservation are made with `create_new`, and a name already taken is passed over, never written through (`a_left_temporary_name_never_writes_through_the_live_file`). The replay evidence test asserts that the allowed controls reach the validator.
- Confirming read `t_0170` (by the coordinator): the temp-file P1 closed, no provenance P0 reopened; one class (a) P1 fixed. Both title lists (`links`, `shown_topics`) are checked before the bindings are, with bindings or without; an explicit null list, a list that is not an array, or an entry that is not a slug is every mark; a copied title with no binding is every mark when there are no bindings too. Regressions in `link_bindings_match_each_title` (no bindings: nothing copied is public; a null shown slug, an unbound shown title, explicit null lists, null bindings with a shown title; with bindings: an explicit null link list).
