---
state: built
date: 2026-11-29
title: "the validator is shown only the judged units' records, and held text is refused at the exits, not on the local page"
eval_waived: "the commit with this entry changes which records a topic page's validator is shown and which hard lines a local topic page is built under (page code only), not ranking, chunking or the index"
---

Built 2026-11-29 on the branch `build/144-a4-fix` (based on `knowledge-v2`; no pull request), to amendment A4 (§13) items 1 and 4, with §2.6 item 4 and `specs/141` §2.4.

**The live evidence** (the first run of A4 on the operator's test copy, `~/.delphi-kv2`, events from 2026-11-29T19:46):
- **Cost.** Three topic pages published at 73,171 to 93,474 tokens each. The validator alone took 46,172 to 51,194 (`page_tokens.validator`), against A4's target of under 40,000 per page in all. Sampling units had not cut it: `topic_material` still showed the validator all of the topic's material (37 records on the LLM-as-judge page) up to the 48 KiB cap.
- **Cut records.** On `how-reliable-are-llm-as-judge-setups-for`, 8 of 26 judged units came back `unchecked: its record is not in the validator's material`: the cap had cut records the sampled units cite.
- **Held text on the local page.** `what-are-the-dataset-licence-gating-and` kept its seed (`topic_seed_kept`, 19:58:58): "the draft failed a hard line the page carries more of `s-www-aipotluck-org-product-gaia-0e4a141c` than may leave this machine". The hard line of §13 item 1.3 was applied to the page kept on this machine, though it is about what crosses an exit; model calls are not exits (§2.6 item 4, the operator's ruling of 2026-11-27).

**1. The validator's material.**
- **Exactly the judged units' records.** `library_page_validate.rs` `topic_material` now takes the parsed units and the sample. Its material is the records the judged units cite (`judged_records`), each built as before (`cited_material`: a claim with A4-S2's `passage_around` window of each anchor's quote, a source with the cut the writer's brief held, a passage as source text, a finding or summary as its text), then the topic's claims as the contradicting records, as claim text only, while the cap allows. No other record goes in: the writer's other records, the gathered claims and the windows of contradicting claims are no longer shown.
- **A heading** is judged against the records of its section's judged units. When none of them carries a marker, the records of the first cited unit of its section are added.
- **Never cut.** A cited record of a judged unit is never left out. When the judged units' records pass `MATERIAL_MAX` (48 KiB), fewer units are judged: the last drawn unit first (`page_units::sample_draw` now returns the always-judged units and the drawn ones apart; `sampled_units` is their union), then the last always-judged unit that brings a record. One unit is always judged, with all its records. A unit left out is `unchecked` ("not yet judged") for the idle pass. `PageQuery.omitted` is always empty on a topic page now; it stays for search pages.
- **The idle pass** (`mark_unchecked_units`) uses the same rule for the units it judges, dropping the last of them when they pass the cap.
- **Decision (the brief was silent).** Citation repair (§13 item 3) can now move a marker only to a record another judged unit cites, since no other record is shown.

**Expected input on a page like the LLM-as-judge one** (computed from its stored sidecar, not from a new live run). Its 26 judged units cite 14 records: 7 claims at about 4.2 KB each (claim text and one window of up to 4 KiB, the host captures being one paragraph each), 6 sources at the 3 KiB brief cut, and one 1.8 KB passage. That is about 49.6 KB, so one drawn unit or two would wait for the idle pass, and the material lands at or just under 48 KiB (about 12,000 tokens), against 37 records cut to 48 KiB before. The contradicting claims add about 1.2 KB. So on this page the fix removes the cut records but not much of the size. The rest of the validator's 46,000 to 51,000 tokens is the page body (about 18 KB), the contract, and the `claude-sub` harness's own overhead. Not measured live: getting under 40,000 a page needs narrower claim windows or a lower topic cap, which this slice does not set.

**2. Held text is refused at the exits, not on the local page.**
- **At build.** `hard_lines` no longer runs `held().check`, and it drops `Finding::HeldText` from the page check's findings; its `named` parameter went with it. `check_body` still reports the finding, so search pages and the inventory's "a page's mechanical check" are unchanged.
- **At store.** `topic_store` keeps a written topic page whole (Pass, PassContested). A page code made (the seed, the claims alone) is still cut to fit (`held().fit`).
- **The exits are unchanged.** Each one still refuses such a page: `held_text::check_files` (via `egress::check_output` and `check_path`: a bundle, a page export, a Xenia publish, the daemon's push), `check_in_home` (`delphi pages show`), and the app's `page_gate`. The `SENDERS` entry for the topic page now names the seed and claims-only page.
- **Private material is still a hard line:** a private record on a topic page fails the build, and the seed stays.

**Tests.**
- `page_validate::topic_unit_tests::the_validator_is_shown_the_records_of_the_units_it_judges_and_no_other` checks four things on a page of 12 cited berths: every judged unit's cited records are in the material, no record that only unjudged units cite is in it, the material is under 60% of all the page's records, and no judged unit is marked "not in the validator's material".
- `the_validator_sees_what_the_writer_saw_and_a_long_record_means_fewer_units_judged` replaces the test that expected a cited record named as left out. With two long records, the unit citing the second waits `unchecked`, and the first is shown whole.
- `library_topics_evidence_tests::a_page_quoting_a_held_source_past_the_bound_is_published_and_refused_at_every_exit` builds a page quoting 600 characters of a held source. It publishes (`pass`) and keeps the quotation. Bundle, page export, Xenia, push, `check_files` and `check_in_home` each refuse it. A private source on the page fails the build, and the seed stands.
- The existing A4 tests pass unchanged: `the_validator_is_called_on_exactly_the_sampled_units`, `a_later_idle_pass_updates_the_marks_of_a_published_page` and `the_hard_lines_fail_the_page` (private, not given, not verbatim).

**Not done here.**
- No live rebuild on the test copy.
- The spec texts are not amended. 142 §2.5 item 4 (d) still lists "a page … when it is built", and 144 §13 item 1.3 reads "is on the page or crosses an exit". A short amendment should align both with the operator's ruling.
