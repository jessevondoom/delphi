---
state: built
date: 2026-11-29
title: "a verdict's record id is read whole, and a topic page's claim windows and writer evidence are capped"
eval_waived: "the commits with this entry change how a validator's reply names a record, the window a claim's quote is shown in, and how much evidence a topic page's writer is given (page code only), not ranking, chunking or the index"
---

Built 2026-11-29 on the branch `build/144-a4-cost` (based on `knowledge-v2`; no pull request), after S6 run 2 (`tracker/144/E.md`), to amendment A4 (§13) items 2 and 4.

**1. The defect: "its record is not in the validator's material".**
- **The live evidence.** On `how-are-well-known-ai-coding-agents-buil` (the operator's copy, S6 run 2), 17 of 31 judged units were `unchecked` with that reason.
- **The cause.** No record was missing from the material. The validator wrote every `supported` line's record as `<id> (not validated)`, copying the record's standing, and `parse_reply` kept the record as written. So the lookup by id failed for every kind alike: 8 library sources, 4 claims and one knowledge-base passage (`s-kb-916168d2edaf20ad`). The two judged claims that the validator called `uncited` named no record, so they were not affected. Across the copy's pages, 161 verdict records carried the suffix, on 8 sidecars; the other pages' validators wrote the id alone.
- **The fix.** `record_id` in `library_page_validate.rs` reads the id alone: `c-`, `s-` or `f-`, then letters, digits and hyphens, whatever brackets, backticks or words come before or after it. The unit contract also asks for the id alone.
- **Tests.**
  - `a_verdict_naming_its_record_with_its_standing_finds_the_record_of_every_kind`: a page citing a library source, a claim and a knowledge-base passage, judged by a validator whose text reply dresses each id (`(not validated)`, brackets, backticks). It goes through `parse_reply`, and every judged unit is `supported`.
  - `a_verdicts_record_id_is_read_without_its_dressing`.

**2. The cost.**
- **Validator.**
  - The window of a claim's quote is now `page_units::CLAIM_WINDOW`, 1,536 characters, down from 4 KiB.
  - `passage_around` now gives whole sentences centred on the quote. It always keeps the whole sentence that holds the quote, up to twice the window, even when that passes the window.
  - Pinpoint checks still resolve against the stored capture.
- **Writer.**
  - `WRITER_EVIDENCE_MAX` is 24 KiB of records as the brief prints them, about 6,000 tokens.
  - `cap_writer_evidence` drops the lowest-ranked record first. A record's rank is its place in its kind's list as a share of the list. A record that the outline's markers point to is never dropped, and a dropped source takes its pictures with it. It runs in `topic_rebuild`, after the outline is made.
  - A dropped record is not given to the writer, so the writer cannot cite it and it is never in the validator's material. Each cap is logged as `topic_evidence_capped`.
  - An evidence pack's passage per claim uses the same window (`PACK_PASSAGE_MAX = CLAIM_WINDOW`). The per-source cut stays at 3 KiB, and 6 KiB with pack passages.
  - **Why 24 KiB:** the trial's pages cite 10 to 15 records. 24 KiB holds eight full source cuts, or six sources, ten claims and four passages.
- **Measure.**
  - **The test:** `a_topic_with_many_long_records_gives_a_brief_and_validator_material_under_their_caps`.
  - **The fixture topic:** twelve one-paragraph captures of more than 20,000 characters each, with a claim quoted deep in each, and ten knowledge-base passages of 1,800 characters.
  - **Writer's evidence:** 58,417 bytes before the cap, 24,028 after (20 records dropped, the outline's kept).
  - **Writer's brief:** 39,811 bytes, about 10,000 tokens. That is the evidence, the instructions, 60 other topics and the outline.
  - **Validator:** material of 15,506 bytes, every cited unit judged, and a contract of 20,118 bytes (about 5,000 tokens). Each claim window holds its quote and is between 1,152 and 1,536 characters.
  - **What the test asserts:** a brief of at most 40 KiB, material of at most 32 KiB and a contract of at most 40 KiB.
  - `the_claim_window_keeps_the_quotes_whole_sentence` checks the sentence rule.
- **Expected tokens on a page like S6 run 2's.** These are computed from the stored captures, not from a live run.
  - **The coding-agents page** has 24 writer records (14 claims, 8 sources, 2 passages). Its captures are one paragraph of 9,000 to 220,000 characters each.
  - **Validator:** each judged claim's window drops from about 4,000 to about 1,500 characters. On the page's 4 judged claims, and on pages with 7 judged claims (the LLM-as-judge page), that saves about 10 to 18 KB, or 2,500 to 4,500 tokens. Its sources are bounded by the writer's cut.
  - **Writer:** the brief's evidence drops from about 35 to 55 KB (source cuts with pack passages, claims and passages) to 24 KiB, saving about 3,000 to 8,000 tokens a call.
  - **Expected page:** about 10,000 tokens of writer brief, plus the page out (about 4,500), and about 5,000 to 8,000 tokens of validator contract plus its reply. That is roughly 22,000 to 28,000 tokens of content a page.
  - **Not measured:** each `claude-sub` call's own overhead (its system prompt and cache reads), which `page_tokens` counts. Whether pages land under 40,000 needs a live rebuild.

**Not done here.** No live rebuild on the test copy. `MATERIAL_MAX` stays 48 KiB: with the writer's cap and the narrower windows the material of a judged page stays well under it, and it still decides how many units are judged when it does not.
