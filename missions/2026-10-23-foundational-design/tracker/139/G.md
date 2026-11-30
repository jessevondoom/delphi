---
state: built
date: 2026-11-30
title: "the writer role: the whole skill at long, built_with, stale-writer rebuilds (kept late)"
eval_waived: "touches the writer's call, a topic page's record and its due check, and adds a [library.pages] key in config.rs that only paces rebuilds; no ranking term, search path, chunking or index change"
---

Slice G of spec 139 (§2.6, AC-13, AC-14), built 2026-11-30 on `build/pre-release-writer-app` (from `knowledge-v2`), to fit the page pipeline of 144 A4 (one writer pass, a sampled validator, marks).

## What was built

- **The whole skill at `long`** (`role_call::load_long_blocking`, `LONG_BUDGET_TOKENS` = 6,000: the skill is about 1,500 tokens and the writer's charter excerpt about 2,700). The page skill is loaded first and whole; then the writer's charter excerpt; then lessons and heuristics in what is left, shortened whole rules at a time, oldest first, and listed in `dropped`. A skill missing from the release or too large for the budget is an error beginning `SKILL_NOT_CARRIED`. `EnginePageWriter::long` (the topic page's writer) uses it; search pages keep the default loader.
- **No page without the skill.** `topic_rebuild_in_job` loads the long role text before anything else: on failure no page is written (not even a seed), no model is asked and the topic stays due. At idle the cause is `check_failed`.
- **`built_with`** on every written topic page's record: `writer_pack` (the hash of the role text the writer's call carried, `RoleText::pack_hash`), `writer_model`, `validator_pack` (the validator's compact `pack_hash` from `mcp_packs`) and `validator_model`. A seed page records none (the field is removed). `PageWriter::pack` and `PageValidator::pack` are new trait methods, `None` by default.
- **Due when the writer changes.** `topic_due` compares `built_with.writer_pack` with `Library::writer_pack_now` (the pack a long call would carry now, from the ratified store only, read once per library value): a mismatch is due with `the writer role changed` (`WRITER_CHANGED`). A page without `built_with`, and a seed, are not due for it. The validator's pack is recorded only.
- **The trickle.** `[library.pages] stale_writer_per_day` (default 3; config, schema, example, reference). The idle rebuild leaves stale-writer pages out once the day's count (`library/pages/stale-writer.json`) is reached, and orders them after pages with new material, oldest first. A rebuild that was not admitted, or could not carry the skill, is not counted.
- **`delphi pages rebuild --stale-writer`**: `pages.rebuild {stale_writer: true}` rebuilds every page due for that reason, oldest first, as the operator's `pages` command (the bridge's preflight, confirmation and ceiling as for `--due`).
- **The skill** (`skills/encyclopedia-synthesis/SKILL.md`): `long` in the `depth` enum and a short "Long depth (topic pages)" section that agrees with the brief and the marker rule of 144 A2/A4. The catalog was regenerated.
- The engine's test kit now puts the page skill in the test workspace's release, as a real install has it.

## Acceptance criteria and tests

- **AC-13**: `page_run::tests::a_long_page_call_always_carries_the_whole_page_skill` (the fitness function of §6): the skill word for word, the charter excerpt and the lessons; 80 lessons past the budget are shortened oldest first and listed while the skill stays whole; a budget too small, a skill missing from the release, or a changed skill (tampering) refuses the call; in the call itself the writer's request holds the skill and the lesson; without the skill no page and no model call, and the idle cause is `check_failed`.
- **AC-14**: `page_run::tests::an_unratified_writer_edit_makes_no_page_due_and_a_ratified_one_trickles_three_a_day` (the red-team fitness function `an_unratified_writer_edit_makes_no_page_due` of §6): edits outside the ratified store leave the pack unchanged and make nothing due; a new validator pack makes nothing due; a ratified lesson makes all four written pages due with `the writer role changed`; at idle three are rebuilt, oldest first, each from its seed and never from the page it replaces, the fourth waits, and the next day the trickle starts again.
- `--stale-writer`: `service::tests::pages_rebuild_stale_writer_rebuilds_only_the_pages_the_writer_change_made_due`.
- The key: `config::tests::library_pages_defaults_and_ttl_forms`.

## Deviations from the spec text (written before 144 A4 and 145 B)

- **`writer_pack` is the hash of the loaded role text, not `mcp_packs`' `pack_hash`.** §7 foresaw this: the host pack holds the role's instructions and a skill index, the call holds the charter excerpt, the skill body, heuristics and lessons, so the two can differ. The validator's pack is `mcp_packs`' compact hash, as written, since the page validator's call carries no role text.
- **"Fails with a notice" uses the cause `check_failed`.** 143 §2.7 has a closed list of causes and none for a missing skill; the nearest is a page that cannot be built right.
- **Pages built before this slice carry no `built_with` and are never due for a writer change.** Treating them all as changed would rebuild every page on upgrade.
- **The trickle runs only with `auto_rebuild = true`** (off by default since 144 §2.7 item 5); `--stale-writer` works either way.
- The role text's budget for a long page is 6,000 tokens (the default call's is 2,000, which the skill and the excerpt together do not fit); the spec names no number.

## Not verified

- No live run against a real writer or a ratified lesson on the operator's workspace.
