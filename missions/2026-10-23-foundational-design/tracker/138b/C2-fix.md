---
state: built
date: 2026-12-20
title: "Fix after the cross-family red-team read t_0050 of #1230: a `/retro` batch from the app commits whole or not at all (P0), and the held-research list takes its preview and hash from one read (P1) (138b §2.3 C2/C3, §19.16 item 2)"
---

Built 2026-12-20 against 138b §2.3 C2 and C3 and §19.16 item 2, no spec change. It answers two items of the cross-family red-team read t_0050 of #1230 that the operator chose to fix. The read's other items were accepted as they are and are not touched: `lesson_teach`, and the binding of a discard.

- **P0, a batch could partly commit.** `retro::accept_all` reads each rules file the batch may write before it writes any (the live file, its ratified copy and `ratified.lock`, for each scope, via `ratify::pinned_files`). If any member's write fails, it puts every one of those files back under its scope's lock, and the reply says nothing was accepted. Superseded episodes are marked only after every rules file is written. `app_review` opens every mission first, writes the whole batch, and only then records each member (`retro_record`, split out of `retro_settle`). If the first record fails, the files are put back.
- **P1, the preview and the hash were read separately.** `research_pending::Item` carries `content_blake3`, the hash of the same bytes its title and source were read from. `app.pending_list` sends that hash instead of reading the file a second time. The field is not serialized anywhere else.

Build contract:

| Item | Test |
| :-- | :-- |
| P0 | `app_review::tests::spec_138b_c2_a_batch_whose_second_write_fails_accepts_nothing` (a second member that repeats the first; a second member whose operator ratified folder is read-only); `spec_138b_c2_a_batch_with_one_stale_member_applies_nothing` (kept) |
| P1 | `app_review::tests::spec_138b_c3_the_listed_hash_binds_the_listed_preview` |

Limits:

- After every rules file is written, a failed record of a later member cannot be undone. Mission logs are append-only. The reply names the members that were recorded.
- Each scope's ratify lock is held from the read of its files through the last write or the restore (workspace before operator), so no other writer comes in between.

**Not verified:** a live daemon with the app.
