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
- **Index**: private topic records, their answers and claims resting on private sources are listed under `research/internal/`, excluded from every ordinary search unless `SearchOpts.include_internal` (set only by the topic gather).
- **Lines**: `init`, `research setup` and `handling status` print the plain line naming `deny`; `status` shows the value (and `private_to_models` in `--json`); `kb health` (text mode) prints the pages line when the mode is not `all`.
- **Tests**: AC-11, AC-12, AC-13 (`label::tests`), AC-18 `handling_cmd::tests::setup_and_status_say_what_private_to_models_is`, config and egress tests; six existing tests updated for the lift.

## Ambiguities met

1. Under `allow` the writer's family is unknown at page-build time, so pages are built as under `deny`.
2. "Filed apart" is the `research/internal/` prefix; a session is never handed such a row, so it is never marked for one. Conservative.
3. Evidence packs and `merge_packs` stay withheld for private runs.
4. Library-private source excerpts and outline rows stay out of the seed.
5. No council-seat caller of `check_for_seat` exists on main; AC-11's seat part is tested at `check_for_seat`.
6. `personal` claims are still not listed in the index.
7. `doctor` still warns on `allow` only.
