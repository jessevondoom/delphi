---
id: spec-146-parity-ledger
title: "Spec 146 parity ledger: the evidence for each row of the retirement's gate"
author: builder
timestamp: 2026-12-11T00:00:00Z
source_type: internal_generated
confidence: medium
status: active
source_mission: 2026-12-03-app-control-plane-138a
tags: [spec-146, parity, ledger, retirement]
---

# Spec 146 parity ledger

The gate for R1, the deletion of the Ink console (`specs/146` §12.3). One line per row of section 5.1 as amended (§12.2, 146-A2), T1's AC-11 table, and the day trial. `delphi lint` (`check_parity_ledger`) checks it against the spec's own text on every pull request.

**Rules for writing here.**

- An agent never writes an `operator-said:` field. Only the operator does, or a session copying the operator's words from the operator's own turn, verbatim, as for `--operator-said` (AGENTS.md). The lint checks that the field is there where it is needed, not who wrote it.
- A row is `closed` only with evidence of its kind (§12.3 item 1). A slice's row names its merged pull request in `closed by`, a test that exercises the row's act in `evidence`, and its tracker row (`138a/A1`, `146/C2`) in `tracker`, whose state is `built` or `merged`. An `app` (main), `terminal` or `chat` row names a test, or a recorded check: `check: <date>, delphi <version>, what was run on a scratch home, what it did`. A `dropped` row names the decision (OD-5, or an amendment). Anything else is `open`.
- In `evidence`, every name in backticks is a test: a Rust test by its function (a module or file prefix before `::` is allowed), a TypeScript test as `app/test/<file>::<title>`. It must exist and must not be ignored or skipped.
- `kind` is one or more of the status words the spec gives the row (`app`, `terminal`, `chat`, `138a`, `138b`, `dropped`, `gap`), joined by `+`. A `gap` row closes only through the 138b slice that owns it.
- `rehearsal` (rows 19, 33, 36, 39, 46, 51) closes a row only as `outcome: pass; date: <date>; delphi: <version>; app: <version>; private: yes (<how it was given>); operator-said: <the operator's words>`, row 19 adding `raised:`, `digest_answer:`, `digest_review:` and `review: yes|no`, row 33 adding `choose:`. `live check` (the 138a rows) closes a row only as a pass with its date, from 138b H6 item 1.
- While `ui/` exists, open rows are allowed. Once R1 deletes `ui/`, the lint fails on any open row and on a day trial that is not a recorded pass with the operator's words (AC-20).

Written by slice T1 on 2026-12-11 from `main` at 861aff8d. Rows 8, 9, 10, 22, 28, 29, 30, 41, 43, 49 and 52 wait on 138b slices not built (P4b, P6, C1, C2, C3); the six no-fallback rows wait on 138b H6's rehearsal and the 138a rows on its live checks.

## Rows

| # | status | kind | closed by | evidence | tracker | rehearsal | live check | note |
| --: | :-- | :-- | :-- | :-- | :-- | :-- | :-- | :-- |
| 1 | open | 138a + chat | #989 (D1), #1011 (D2) | `spec_138a_ac_11_app_task_submit_has_the_console_checks_and_is_fenced`, `chat_line.rs::spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor` | 138a/D1, 138a/D2 |  | not run | open until 138b H6 item 1 records drive on the bundled app |
| 2 | open | 138a | #989 (D1) | `spec_138a_ac_11_app_task_submit_has_the_console_checks_and_is_fenced` | 138a/D1 |  | not run | `target` is AC-11 of 138a; live check owed |
| 3 | closed | 138b | #1087 (P7) | `app/test/work.test.ts::spec 138b AC-4 delta frames are appended only, under their task, and bounded to the last 20,000 characters with a count` | 138b/P7 |  |  | live reply text in the Work view |
| 4 | open | 138a | #989 (D1), #1011 (D2) | `spec_138a_ac_10_the_app_holds_the_seat_and_a_console_is_refused`, `chat_line.rs::spec_146_ac_7_seat_refused_while_the_app_drives_and_taken_with_take` | 138a/D1, 138a/D2 |  | not run | live check (Take over) owed |
| 5 | open | 138a | #972 (C1), #991 (L1) | `spec_138a_ac_7_app_task_cancel_one_and_all`, `app/test/work.test.ts::spec 138a AC-7 Stop all confirms with the running count only when any run, other Stops never confirm` | 138a/C1, 138a/L1 |  | not run | live check (cancel, Stop all) owed; chat /stop is 146 AC-5 |
| 6 | open | 138a | #991 (L1) | `app/test/work.test.ts::spec 138a AC-8 the Work view lists every task with role, state, elapsed time, tokens and its waiting card` | 138a/L1 |  | not run | live check (the Work view) owed |
| 7 | closed | terminal + chat | chat /build, on main (146-A2) | `chat_line.rs::spec_146_a2_chat_build_starts_a_build_and_optimistic_says_the_merge_waits_for_review` |  |  |  | test added by T1 (146-A2 §13.2) |
| 8 | open | 138b | 138b P6 (PR to be filled in after merge) | `service::app_restart::tests::spec_138b_ac_2_after_a_restart_an_app_timer_never_fires_on_its_own_and_is_listed_in_the_banner`, `app/test/restart.test.tsx::spec 138b AC-10 the restart banner sends nothing on mount, on a read or on an event: only a click acts`, `e2e.rs::killing_the_daemon_mid_request_loses_nothing_and_the_operator_resumes_from_the_summary` | 138b/P6 |  | not run | the app's restart banner (Resume, Leave paused); open until 138b H6 records a restart on the bundled app; the e2e test exercises chat /resume, the terminal fallback |
| 9 | open | 138b | 138b P6 (PR to be filled in after merge) | `service::app_restart::tests::spec_138b_ac_10_timers_under_read_carry_no_prompt_and_the_prompt_is_private`, `service::app_restart::tests::spec_138b_ac_2_an_app_timer_does_not_start_its_turn_after_another_holder_took_the_seat`, `app/test/restart.test.tsx::spec 138b AC-2 set needs the seat and cancel does not; a set takes only a listed role, the typed note and whole minutes`, `timers_cmd::tests::setting_a_timer_sends_the_role_the_time_and_the_whole_note` | 138b/P6 |  | not run | the app's Timers panel in Work (list, prompt on request, cancel, set); open until 138b H6 records it on the bundled app; terminal fallback chat /timer and delphi timers |
| 10 | open | 138b |  | `chat_line.rs::spec_146_ac_14_each_off_list_setting_changed_at_a_terminal_reads_back` |  |  |  | owed by 138b C1 (not built); chat /solo is on main and the named test turns it on and off |
| 11 | closed | terminal + chat | chat /quarantine and /unquarantine, on main (146-A2) | `chat_line.rs::spec_146_a2_chat_quarantine_refuses_the_role_until_unquarantine` |  |  |  | test added by T1 (146-A2 §13.2) |
| 12 | open | app |  |  |  |  |  | the app shows a whole reply on its own page; no named app test found and no recorded check yet. delphi chat prints a reply whole and never cuts it (see the findings below) |
| 13 | closed | app + terminal | start::preflight kept at the terminal (146 O1, #1027); the app Start screen (130) | `start::tests::declining_the_guided_setup_is_asked_once_not_twice`, `chat::tests::a_stopped_task_is_said_to_be_stopped`, `app/test/daemons.test.tsx::with two daemons and none named the window shows the start screen, with one it attaches as before, with none the empty state (AC-6)` | 146/O1 |  |  |  |
| 14 | open | app + 138a | #991 (L1) | `app/test/work.test.ts::spec 138a AC-8 the view is rebuilt on resync and never shows an ended task running`, `chat_line.rs::spec_146_ac_8_chat_reattaches_after_a_daemon_restart` | 138a/L1 |  | not run | live check (reconnect) owed |
| 15 | closed | 138a | #972 (A1), #990 (A2) | `spec_138a_ac_3_an_app_answer_is_bound_like_a_console_answer`, `spec_138a_ac_4_the_app_answers_red_merge_tainted_and_withheld_cards` | 138a/A1, 138a/A2 |  |  |  |
| 16 | closed | 138a | #972 (A1), #990 (A2) | `spec_138a_ac_4_allow_similar_and_allow_session_only_where_the_console_offers_them` | 138a/A1, 138a/A2 |  |  |  |
| 17 | closed | 138a | #990 (A2) | `app/test/card.test.ts::spec 138a AC-5 hashed fields are drawn whole, whitespace visible, cuts show head tail and count` | 138a/A2 |  |  |  |
| 18 | open | 138a | #990 (A2), #991 (L1) | `app/test/work.test.ts::spec 138a AC-8 the Work view lists every task with role, state, elapsed time, tokens and its waiting card` | 138a/A2, 138a/L1 |  | not run | live check owed |
| 19 | open | 138b | #1049 (P1), #1068 (P2) | `spec_138b_ac_5_owed_list_carries_no_body_lists_every_raised_and_digest_decision_and_starts_no_brief`, `spec_138b_ac_7_each_raised_kind_and_each_digest_kind_are_answered_bound` | 138b/P1, 138b/P2 | not run |  | no fallback: 138b H6 rehearsal owed, with private and review |
| 20 | closed | terminal + chat | chat /permissions, on main | `chat_line.rs::spec_146_t1_permissions_and_budget_change_at_a_terminal_and_read_back`, `chat_line.rs::spec_146_ac_22_a_piped_permissions_set_is_refused_and_the_mode_is_unchanged` |  |  |  | first test added by T1 |
| 21 | closed | terminal + chat | chat /ratify, on main | `e2e.rs::an_operator_ratifies_endpoints_runs_a_task_and_reads_the_cost`, `ratify_console::tests::the_list_marks_red_changes_and_says_nothing_is_active_yet`, `chat_line.rs::spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload` |  |  |  | the chat_line test applies a proposal at a terminal (its ratify step) |
| 22 | open | 138b |  | `decisions::tests::the_list_shows_state_risk_and_what_is_waiting_and_says_what_to_do` |  |  |  | owed by 138b C3 (not built); delphi decisions and chat /decisions are on main |
| 23 | open | terminal + chat |  | `service::tests::build_merge_needs_a_task_with_a_kept_branch` |  |  |  | chat /merge is on main, but the named test checks only build.merge refusals: no test or recorded check runs the gates and the merge card again on a kept branch |
| 24 | closed | terminal + chat | the app Settings shows it; chat /budget changes it, on main | `e2e.rs::an_operator_ratifies_endpoints_runs_a_task_and_reads_the_cost`, `chat_line.rs::spec_146_t1_permissions_and_budget_change_at_a_terminal_and_read_back` |  |  |  | closed on its terminal half; the app show half has no named app test |
| 25 | closed | terminal | delphi xenia, on main | `xenia_cmd::tests::join_then_sync_then_status_work_through_the_commands`, `xenia_cmd::tests::an_endorsement_goes_through_the_card_and_a_no_sends_nothing` |  |  |  |  |
| 26 | closed | 138b | #1087 (P7) | `service::tests::spec_138b_ac_11_org_view_reads_for_the_app_and_changes_nothing` | 138b/P7 |  |  | the read view; add, update and remove stay at a terminal (delphi bundle) |
| 27 | closed | terminal + chat | delphi kb attest (on main); chat /attest (146 A1-C3, #1040) | `chat::tests::spec_146_ac_16_attest_lists_what_kb_attest_lists`, `chat::tests::spec_146_ac_16_attest_answers_are_refused_from_a_pipe_and_inside_an_agent_seat` | 146/A1-C3 |  |  |  |
| 28 | open | 138b |  | `chat_line.rs::spec_146_ac_17_a_held_entry_is_ratified_by_its_number_and_is_noted_not_validated` |  |  |  | owed by 138b C3 (not built); chat /validate (146 A1-C3) is its terminal fallback |
| 29 | open | 138b |  |  |  |  |  | owed by 138b C2 (not built); delphi retro is on main, no named test of it found |
| 30 | open | 138b |  | `cli.rs::teach_and_unteach_refuse_stdin_that_is_not_a_terminal_and_write_nothing` |  |  |  | owed by 138b C2 (not built); delphi teach is on main |
| 31 | closed | 138b | #1068 (P2) | `service::tests::spec_138b_council_start_and_follow_are_the_consoles_with_narrower_parameters` | 138b/P2 |  |  |  |
| 32 | closed | app | the app Council screen, on main | `app/test/view.test.ts::a council names its stage, and the one shown first is one still running` |  |  |  |  |
| 33 | open | 138b | #1068 (P2) | `service::tests::spec_138b_council_follow_is_bound_to_the_verdict_drawn_and_starts_once` | 138b/P2 | not run |  | no fallback: rehearsal owed, with a Choose |
| 34 | closed | 138b | #1072 (P3) | `app_work::tests::spec_138b_ac_8_session_and_mission_twins`, `chat_line.rs::spec_146_ac_7_new_session_after_the_ack` | 138b/P3 |  |  |  |
| 35 | closed | 138b | #1072 (P3) | `app_work::tests::spec_138b_ac_8_session_and_mission_twins`, `chat_line.rs::spec_146_ac_7_context_report` | 138b/P3 |  |  |  |
| 36 | open | 138b | #1071 (P4a) | `export::tests::spec_138b_ac_9_every_session_across_a_reconnect_and_a_restart` | 138b/P4a | not run |  | no fallback: rehearsal owed |
| 37 | closed | 138b | #1072 (P3) | `app_work::tests::spec_138b_ac_8_session_and_mission_twins`, `chat_line.rs::spec_146_ac_8_chat_reattaches_after_a_daemon_restart` | 138b/P3 |  |  |  |
| 38 | closed | app | the app workspace switcher, on main | `app/test/workspaces.test.tsx::specs 136 AC-13: needs you sorts first and offers no answer; a running row is one button that attaches` |  |  |  |  |
| 39 | open | 138b | #1049 (P1) | `service::tests::spec_138b_ac_6_the_notebook_and_history_are_read_for_the_app_and_write_nothing` | 138b/P1 | not run |  | no fallback: rehearsal owed |
| 40 | open | app |  |  |  |  |  | the app Settings (read-only) is on main; no named app test found and no recorded check yet |
| 41 | open | 138b |  | `chat_line.rs::spec_146_ac_14_each_off_list_setting_changed_at_a_terminal_reads_back` |  |  |  | owed by 138b C1 (not built); chat /settings (146 A1-C3) for the off-list moves |
| 42 | open | app + 138a + chat | #991 (L1), #1008 (146 C1) | `app/test/motion.test.ts::spec 138a AC-9`, `chat_line.rs::spec_146_ac_6_reduce_motion_changes_no_byte` | 138a/L1, 146/C1 |  | not run | live check (reduce motion) owed |
| 43 | open | 138b |  | `chat::tests::spec_146_ac_14_settings_and_pace_send_the_consoles_calls` |  |  |  | owed by 138b C1 (not built); chat /pace (146 A1-C3) for the other moves |
| 44 | closed | app + chat | the roster now lives in Agents & Skills (spec 151 bundle C, #1125); chat /models, /agents, /usage, on main | `app/test/view.test.ts::the roster lists the six roles of the mark first and says what each is doing`, `e2e.rs::an_operator_ratifies_endpoints_runs_a_task_and_reads_the_cost` |  |  |  | the e2e test reads /usage; /models and /agents have parse tests only |
| 45 | closed | terminal | delphi connectors, delphi mcp --check, on main | check: 2026-12-11, delphi 0.7.2 (built from this branch on main 861aff8d), on a scratch home: delphi connectors status said no connectors are configured and exited 0; delphi mcp --check claude-code (which reads the host's own plugin state, not the home) printed configured with its launch, hooks and status-line lines and exited 0 | | | | a recorded check by T1, no named test |
| 46 | open | 138b | #1072 (P3) | `app_work::tests::spec_138b_ac_8_handoff_resume_needs_an_id_binds_target_agent_takes_no_folder_and_keeps_taint` | 138b/P3 | not run |  | no fallback: rehearsal owed |
| 47 | closed | terminal + chat | chat /distill, on main | `distill::tests::a_distill_run_writes_only_under_its_staging_directory_and_the_model_never_sees_a_secret_or_a_forbidden_file` |  |  |  | the named test is the daemon side of the act; the chat line that sends bundle.distill has a parse test only |
| 48 | closed | app | the app Knowledge screen, on main | `app/test/kb.test.ts::a read is addressed the way the daemon expects, with the query encoded` |  |  |  |  |
| 49 | open | gap |  |  |  |  |  | owed by 138b P4b (not built); no verified terminal fallback (§12.4) |
| 50 | open | app |  |  |  |  |  | the app Activity shows what each agent read; no named app test found and no recorded check yet |
| 51 | open | 138b | #1049 (P1), #1071 (P4a) | `service::tests::spec_138b_ac_6_the_notebook_and_history_are_read_for_the_app_and_write_nothing`, `service::tests::spec_138b_ac_9_a_document_pin_is_bound_and_a_private_one_needs_private` | 138b/P1, 138b/P4a | not run |  | no fallback: rehearsal owed |
| 52 | open | gap |  |  |  |  |  | owed by 138b P4b (not built); terminal fallback delphi kb import is on main |
| 53 | open | app |  |  |  |  |  | app.research_ask and app.research_continue are on main; no named test found and no recorded check yet |
| 54 | closed | app | the app Encyclopedia and DocView, on main | `app/test/ency.test.tsx::a page is taken apart into its banner, lead, sections and bibliography, and nothing of it is rewritten` |  |  |  |  |
| 55 | closed | app | the app DocView, on main | `app/test/md.test.tsx::a link or a picture in a document resolves inside the workspace, and only a web address is a web address` |  |  |  |  |
| 56 | closed | app | the app Badge and avatar library, on main | `app/test/avatar.test.tsx::every role has a face of three cells for every activity, with at most one mouth`, `avatar::tests::ui_spec_fixture_is_current` |  |  |  |  |
| 57 | open | 138a | #991 (L1) | `app/test/work.test.ts::spec 138a AC-16 no waiting card clears the badge and the title count` | 138a/L1 |  | not run | live check (window title, Dock badge) owed |
| 58 | open | app |  |  |  |  |  | the app theme is on main; no named test found and no recorded check yet |
| 59 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 60 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 61 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 62 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 63 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 64 | closed | chat | chat writes through the Rust log, on main | `errorlog.rs::a_failing_command_is_one_record_with_the_shape_of_its_arguments_and_none_of_their_values` |  |  |  | the test fails a command of the same program; no test fails inside delphi chat itself |
| 65 | closed | dropped | OD-5 (decided 2026-12-05) | dropped by OD-5 |  |  |  |  |
| 66 | closed | 138b + dropped | #1068 (P2); the other three acts dropped by 146-A1 | `service::tests::spec_138b_ac_7_each_raised_kind_and_each_digest_kind_are_answered_bound` | 138b/P2 |  |  | the named test answers with conditions; retry_brief, reply and the bulk answer are dropped |

## AC-11

Each console-only test of `specs/146` §2.5 with its replacement on `main` and its result. Results are from T1's gate run (`cargo test --workspace --locked`, 2026-12-11); the app's tests under `app/test` were not run by T1.

| Test today | What it proves | Replacement | Result |
| :-- | :-- | :-- | :-- |
| ui/test/seat.test.ts; e2e specs_136_ac_3_a_second_console_beside_the_full_screen_one_is_refused_without_a_fallback | the console claims, holds and loses the driver seat | `app_socket.rs::driver_refused_on_app_socket`, `app_socket.rs::spec_138a_ac_10_the_app_holds_the_seat_and_a_console_is_refused`, `chat_line.rs::spec_146_ac_7_seat_refused_while_the_app_drives_and_taken_with_take` | Rust replacements pass (T1 gate run); app tests not run by T1 |
| e2e a_console_of_another_release_hands_over_to_the_inline_console | a console of another release hands over (exit 3) | none: the handover is dropped (row 63, OD-5) and R1 removes it | deleted in R1 |
| ui/test/reduce-motion.test.ts | nothing in the console moves under reduce motion | `app/test/motion.test.ts::spec 138a AC-9`, `chat_line.rs::spec_146_ac_6_reduce_motion_changes_no_byte` | Rust replacements pass (T1 gate run); app tests not run by T1 |
| e2e the_decision_inbox_approves_one_card_bound_to_its_payload_and_shift_tab_changes_the_mode, esc_stops_a_task_waiting_on_an_approval_in_the_full_screen_console_and_nothing_runs, the_inline_console_stops_a_task_with_esc_and_asks_before_ctrl_c_throws_anything_away, the_full_screen_console_asks_before_ctrl_c_throws_a_draft_away | a card is answered bound to its payload; a task waiting on a card is stopped and nothing runs; the mode changes | `chat_line.rs::spec_146_ac_3_a_card_is_answered_inline_bound_to_its_payload`, `chat::tests::spec_146_ac_4_a_red_card_takes_only_a_typed_y`, `chat_line.rs::spec_146_ac_4_no_card_is_answered_from_a_pipe`, `chat_line.rs::spec_146_ac_5_stop_cancels_a_task_waiting_on_a_card_and_nothing_runs`, `chat_line.rs::spec_146_ac_5_ctrl_c_at_idle_leaves_and_the_daemon_stays`, `chat_line.rs::spec_146_t1_permissions_and_budget_change_at_a_terminal_and_read_back`, `app_socket.rs::spec_138a_ac_3_an_app_answer_is_bound_like_a_console_answer`, `app_socket.rs::spec_138a_ac_4_allow_similar_and_allow_session_only_where_the_console_offers_them` | Rust replacements pass (T1 gate run); app tests not run by T1 |
| e2e the_full_screen_console_attaches_to_the_real_daemon_sends_a_task_and_replays_history, the_console_survives_a_daemon_restart_and_picks_up_where_it_was | the console attaches, sends a task, replays history, reattaches after a restart | `chat_line.rs::spec_146_ac_8_chat_reattaches_after_a_daemon_restart`, `e2e.rs::the_plain_console_is_still_there_and_gives_the_same_answers` | pass (T1 gate run) |
| e2e research_panels_search_the_knowledge_base_cite_into_the_prompt_and_pin_to_the_notebook; ui/test research, archives, library, pages, links | the knowledge window searches, cites and pins | `app/test/kb.test.ts::a read is addressed the way the daemon expects, with the query encoded`, `app/test/ency.test.tsx::AC-4: a citation marker leads to the claim, its anchor, and the source with the quoted passage highlighted`, `app/test/md.test.tsx::a link or a picture in a document resolves inside the workspace, and only a web address is a web address`, `app/test/notes.test.tsx::spec 138b AC-6 the Notebook shows each entry with its attribution, taint and selected_by, inert` | app tests, on main, not run by T1; no terminal replacement (OD-1). Citing into the prompt is row 49, open (138b P4b) |
| e2e the_terminal_is_given_back_and_the_mouse_can_be_left_to_the_terminal, a_scripted_session_through_the_full_screen_console_ends_with_the_terminal_given_back, the_full_screen_console_writes_no_colour_code_under_no_color; the inline console's three (the_inline_console_pins_a_block_prints_into_scrollback_and_never_takes_over_the_screen, the_inline_console_writes_no_colour_code_under_no_color, and its Esc test above) | the screen is restored; no colour code under NO_COLOR | `chat_line.rs::spec_146_ac_1_chat_writes_lines_only_and_never_moves_the_cursor`, `chat::tests::spec_146_ac_1_rendered_output_has_no_control_sequence`, `chat_line.rs::spec_146_ac_6_no_colour_code_under_no_color` | pass (T1 gate run) |
| e2e a_new_session_clears_the_screen_and_the_context_and_export_all_covers_both_sessions | /new and /export all | `chat_line.rs::spec_146_ac_7_new_session_after_the_ack`, `chat_line.rs::spec_146_ac_7_context_report` | pass (T1 gate run); /export all is the app's (138b P4a, row 36, open until its rehearsal) |
| e2e declining_setup_asks_once_and_a_prompt_with_no_model_says_so_plainly | the setup is offered once; a prompt with no model says so plainly | `start::tests::declining_the_guided_setup_is_asked_once_not_twice`, `chat::tests::a_stopped_task_is_said_to_be_stopped` | pass (T1 gate run) |
| e2e a_long_reply_is_cut_to_a_screenful_saved_whole_and_available_with_more | the inline console cuts a long reply, saves it whole, /more prints the rest | none: deleted with the inline console. delphi chat prints a reply whole into scrollback, and the app shows a whole reply on its own page (row 12, open) | deleted in R1; see the findings |
| e2e question_mark_opens_the_key_list_on_an_empty_prompt_and_esc_closes_it, a_long_reply_is_pinned_at_its_label_row_and_space_pages_and_enter_jumps_to_the_end, the_left_deck_is_the_knowledge_window_and_a_finished_span_never_shows_in_the_chat, the_colour_detector_sees_colour_and_ignores_attributes; the remaining ui/test/*.test.ts and golden screens | the full-screen console's own drawing | none: deleted with it | deleted in R1 |

Each e2e test above carries a line saying R1 deletes it and naming its replacement (`crates/delphi/tests/e2e.rs`). Kept after R1: `the_plain_console_is_still_there_and_gives_the_same_answers`, `specs_136_ac_3_and_5_the_plain_console_holds_the_seat_and_a_take_ends_the_old_one` and `spec_138a_ac_10_console_refused_while_app_drives`; they pass `--plain`, which OD-3 accepts and ignores for one release after R1, then refuses, so they drop the flag then.

## Findings from T1

- `specs/146` §2.2 item 4 says `delphi chat` cuts a reply longer than a screenful, saves it whole and offers `/more` ("today's behaviour"). On main only the inline console (`console.rs`) fills `/more`; line mode prints the whole reply and `/more` answers "nothing more". When R1 deletes `console.rs`, `/more` has nothing to print. Not changed by T1 (it is `delphi chat`'s behaviour, C1's); a spec correction or a C1 follow-up decides.
- `app/test/avatar.test.tsx` reads `ui/test/fixtures/avatar-spec.json`. R1 (or the app's own work) points it at `app/src/avatar-spec.json` before `ui/` goes; T1 does not edit `app/`. `avatar::tests::ui_spec_fixture_is_current` now keeps `app/src/avatar-spec.json` current, and the `ui/` copy only while `ui/` exists.

day-trial: open (not run)
