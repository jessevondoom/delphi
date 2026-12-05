---
state: built
date: 2026-12-03
title: "spec 129's arming retired everywhere; trim 1 (an operator-typed lesson accepted on creation); trim 2 cut"
---

Built 2026-12-03 (AC-3, AC-19), after slice G's charter text was on `main` (#943).

**Arming retired (AC-3).** `specs/129` marks each arming clause retired with the operator's words ("retire it"): §6 item 8 (armed sessions; its limits restated as `specs/137` §2's stated limit), §6 item 9 (the presence proof), §6 item 2's "runs only on a connection that armed it", §9 item 11, §10 item 3's `app.arm` and armed connection, OD-9, AC-4's arming clauses, slice S4's arming part and slice S4a. The hourly accept limit (20 an hour per key) is cut. Kept: the card's text-hash code, its origin, the `operator-app` label, one-click unteach and the digest line. Retired text stays in place for the record. Tracker: `129/S4a` is `superseded`; `129/S4` stays `not-built` for its other parts, with its arming part marked superseded. Nothing in code arms: no `app.arm`, `delphi app arm` or hourly limit was ever built (searched `crates/` and `ui/src`).

**Trim 1 (AC-19).** `delphi_engine::teach::teach_typed` stores the typed text as a workspace lesson, accepted on creation at `user_ratified`, origin `operator-terminal`, with no typed `yes`, and records `learn.taught` with `typed` (the bytes), `channel` and `accepted_on_creation` in `local/lessons-log/`. Text that is not `T: … D: …` is refused, and text the redactor would change is refused rather than masked, so what is stored is what was typed. Every other accept check runs (cap, no-relaxation, duplicate, Rule of 25). Reached by:
- `delphi learn teach <role> "<text>"` (terminal required, no `--scope`, `--goal` or `--yes`);
- the console's `/teach <role> <text>` (Ink console, `ui/src/run.ts`) through the new console-scope method `learn.teach`; the narrator and relay refusal tests name it, and a host call is refused.
`delphi learn lessons` shows `operator-terminal (typed by the operator)`. The lessons-log helpers moved from the `delphi` crate into the engine module so the daemon can write the log.

Tests: `teach::tests::spec_137_ac_19_a_typed_lesson_is_stored_as_typed_and_accepted_at_once_in_workspace_scope`, `…_text_that_is_not_a_lesson_or_holds_a_secret_shape_is_refused_and_nothing_is_written`, `service::tests::spec_137_ac_19_the_console_teaches_a_typed_lesson_and_a_host_cannot`, and the ui test `/teach sends the typed bytes after the role, unchanged …`.

**Trim 2 is cut** (D11): nothing built; `specs/129` §14's "no accept in a host's chat" stands.

Not verified: a live `/teach` in the console against a running daemon; the app's one-click unteach (129 S5, not built). The lesson file keeps its fixed `T:`/`D:`/`F:`/`Why:` lines, so separators between the marks (`; `, extra spaces around a mark) are normalized there; the exact bytes are in the lessons log's `typed`. An operator-scope typed lesson still goes through `delphi teach --scope operator` and its typed `yes`.
