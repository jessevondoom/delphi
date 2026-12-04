---
state: built
date: 2026-12-02
title: "tests of the broker boundary: an agent with only Delphi's tools cannot answer its own card, ratify, raise taint, write never-writable paths or obtain a console token; resumed jobs keep taint"
---

Built (AC-17). Tests in `crates/delphi-engine/src/broker_boundary_tests.rs`, plus one broker fix the tests found.

What the tests show, each tried by an agent holding only Delphi's tools, through the bridge and its token (a stand-in Claude CLI) or through `exec_tool`:
- it cannot answer its own card, ratify, or get a console, relay or app token. The bridge serves none of the daemon socket's methods, it refuses guessed tool names as not offered, and the card waits for the operator: `ac17_through_the_bridge_a_seat_cannot_answer_its_own_card_ratify_or_obtain_a_token`;
- it cannot write a never-writable path, or read or list where tokens and keys live, by any spelling, and no card is raised: `ac17_through_the_bridge_a_seat_cannot_write_a_never_writable_path_or_read_where_tokens_live`;
- no tool raises a span's taint, whatever a file's frontmatter or the arguments claim: `ac17_no_tool_raises_a_spans_taint_whatever_the_file_or_the_arguments_claim`;
- approving a card does not raise the taint of the inputs behind it: `ac17_approving_a_card_does_not_raise_the_taint_of_the_inputs_behind_it`;
- a tainted span that had started is resumed after a restart with its taint: `ac17_a_tainted_span_resumed_after_a_restart_keeps_its_taint`;
- a queued task resumed after a restart keeps its inputs' taint and its read-only mark: `ac17_a_queued_host_task_resumed_after_a_restart_keeps_its_inputs_taint`, `ac17_a_queued_timer_task_resumed_after_a_restart_keeps_the_setters_ceiling`, `ac17_a_queued_task_from_an_older_log_with_no_ceiling_resumes_at_the_lowest_trust`, `ac17_a_queued_operator_task_recorded_at_full_trust_resumes_at_full_trust`.

**Found and fixed (2026-12-02):** a host or timer task that had not started its span when the daemon died used to resume at full trust (L5), and a host's task also lost its read-only mark. `task.created` recorded the source but not the ceiling, `Engine::resume_task` started such a task with `parent: None`, and the mark (`readonly_tasks`) lived in memory only.
- `task.created` now carries `ceiling` and `readonly` (`schemas/event-envelope.schema.json`).
- `resume_task` restores both. A log with no ceiling resumes at L0, and `source: "host"` alone still means read-only.
