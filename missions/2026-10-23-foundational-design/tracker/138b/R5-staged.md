---
state: built
date: 2026-12-15
title: "Staged changes answered in the app: §19.9 item 6's completion of C3's app.pending_ratify (read the whole diff, ratify or reject by the daemon's hash), AC-28's cross-refusal, and the Decisions badge counting held research"
---

Built 2026-12-15 from 138b-A8 §19.9 items 6 and 7, §19.10, erratum E1 (§19.16) and E2 (§19.17 items 8 to 15, G6's `app.pending_ratify` half), with GOVERNANCE §5.7. The operator's words (2026-12-15): "yes build the missing daemon method to let the ratify tab work and any other missing aspects of the daemon." **No method was added**: §19.9 item 6 names C3's `app.pending_ratify` for staged proposals, so `crates/delphi/tests/app_grants.toml` (a gate path) is unchanged.

**What a staged change is:** a governed file, or `config.toml`'s ratified blocks, whose live bytes differ from its pin (`ratify::list`): an agent, `delphi sync` or a raw edit wrote it, and it does nothing until ratified. Before this slice the app listed them (`app.owed_list`'s `proposal` rows) but no app method showed or answered one.

**The daemon** (`crates/delphi-engine/src/app_staged.rs`, new; `ratify.rs` gains `proposal_texts`; `app_review.rs` routes `sp-` ids; `app_ratify.rs` shares six helpers; `delphi-core/src/server.rs`):

- **Read** (`app.pending_list`, `private`, as C3 gives it): with no `project`, the reply adds `staged`, each change with `entry_id` (`sp-` and 24 hex digits of a hash over the change's id and both sides' hashes, so it names one version; never a path), `kind`, `proposal` (the console's id), `target`, a daemon-built `summary`, the **whole** `diff` (every changed line; the console's cuts a new file at 40 lines and elides), `red` (`is_red` for files; the config's blocks always), `secret`, `apply`, and `content_blake3` over all of it. An approved spec's pin is never listed. The read writes nothing.
- **Ratify** (`app.pending_ratify {entry_id: "sp-…", content_blake3}`, `review`): the key must **also** hold `ratify`, read again now (GOVERNANCE §5.7: "the operator may also approve in a desktop app … whose key holds the `ratify` grant"); the server applies `ratify_not_local` to it as to `app.ratify_*`. Refused: an id no change has now or another hash (`ratify_stale`), a secret (`ratify_secret`), a spec (`ratify_refused`), a ratified copy that no longer matches its pin or a path through a symbolic link or in another case (`ratify_unsupported`), a charter-class or `merge-gates.toml`-listed file in a repository holding `merge-gates.toml` (`ratify_core_repo`), a `deny` hook (`ratify_denied`). Then `/ratify`'s own path (`ratify::apply`, compare-and-swap on the live hash under the scope's lock), `ratify.applied` with `by: app:<key name>`, and a reload for the config.
- **Reject** (`app.pending_discard {entry_id: "sp-…"}`, `review`): `ratify::reject` (the live file put back as its pin says), recorded as `ratify.rejected` with the key. The version-bound id binds it to what was drawn. A config change is put back at a terminal, as at the console.
- **AC-28, each other's targets:** `app.pending_ratify` takes only `he-` and `sp-` ids, never a preview's `rp_`; `app.ratify_apply` takes only an `rp_` id; a preview over a staged change is `ratify_pending`; an edit staged between a preview and its apply makes the apply `ratify_stale`.

**The bridge** (`app/src-tauri/src/review.rs`): an entry id is `he-` or `sp-`; a staged change's nonce (`held:<id>`) is vouched for by the `staged` rows only. No method table changes.

**The app:** the Ratify tab's staged-change rows read `app.pending_list`'s `staged`, draw the whole diff inert (a Red one with the banner), and offer Ratify (the item's nonce, 500 ms guard, no default focus) and Reject; a key without `ratify` is shown the one terminal line that gives it. The sidebar's Decisions badge counts held research and staged changes.

Build contract (AC → test):

| AC | Test |
| :-- | :-- |
| AC-26 (staged) | `service::app_staged::tests::spec_138b_ac_26_a_staged_change_is_read_whole_by_id_and_writes_nothing`, `…_a_staged_change_is_ratified_by_its_hash_with_review_and_ratify`, `…_a_staged_change_is_rejected_as_drawn` |
| AC-27 (whole diff, Red) | `…_a_staged_change_is_read_whole_by_id_and_writes_nothing` (120 changed lines all drawn; GOVERNANCE.md Red; a manifest body change not Red) |
| AC-28 | `service::app_staged::tests::spec_138b_ac_28_pending_ratify_and_ratify_apply_refuse_each_others_targets`, `…_staged_secrets_and_specs_are_held_back`; the bridge's `review::tests::spec_138b_c3_ac_13_a_review_or_a_held_entry_is_named_by_its_id_and_hash` |
| AC-29 (refusal half only) | `service::app_staged::tests::spec_138b_ac_29_in_delphis_own_repository_a_charter_change_stays_at_a_terminal` |
| Red-team fixes (t_0005) | `…_ac_28_a_secret_by_its_name_alone_never_reaches_the_app`, `…_ac_27_a_change_the_diff_cannot_show_is_not_ratified_from_the_app`, `…_ac_29_every_gate_list_above_the_workspace_counts_and_a_bad_one_holds_everything`, `…_ac_26_reject_refuses_a_drifted_copy_and_a_linked_copy_is_not_read` |
| AC-R1-E1 | `service::app_staged::tests::spec_138b_ac_r1_e1_a_deny_hook_refuses_a_staged_ratification`; `server::ratify_peer_tests::spec_138b_ac_r1_e1_a_staged_change_is_ratified_only_from_this_machine`; the audit half in `…_ratified_by_its_hash_with_review_and_ratify` |

Not done here, or decided by the builder:

- **`review` and `ratify` both** for ratifying a staged change: §19.9 item 6 puts it under `review`; GOVERNANCE §5.7 says an app approval needs `ratify`. Both are required (a narrowing). The architect should state it in an erratum.
- **§19.9 item 7 for staged changes:** refused (`ratify_core_repo`), not branched. The branch path is R4's (OD-A8-1 open). "Delphi's own repository" is any directory up from the workspace holding `merge-gates.toml`; every such list counts, and one whose `paths` is not a list of strings holds everything.
- **Cross-family red-team read** (t_0005, OpenAI family, verdict *changes*; an earlier Gemini ask was killed unanswered). Folded in: secret-named values masked on every line; line-ending and final-newline changes not ratified from the app; paths checked before any read; every gate list counts; the change re-checked by its version-bound id under the scope lock right before `apply_locked`/`reject_locked`; reject refuses a drifted copy; staged reject held to this machine like ratify. Left open (P2): the app arms Ratify after the 500 ms guard, with no signal that the whole diff has painted.
- **The `/retro` batch clause of AC-R1-E1** is still unmet: staged changes are answered one at a time.
- **A governed-file edit entry in the app** (§19.9 item 2, "Every row of Settings is editable where a `file` preview exists") is R2's Settings screen, not this slice; not built here.

**Not verified:** a live daemon with the bundled app.
