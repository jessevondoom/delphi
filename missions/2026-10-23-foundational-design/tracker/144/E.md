---
state: approved
date: 2026-11-28
title: "144 E: the trial (protocol dated before the first build)"
eval_waived: "the trial builds pages; it changes no retrieval code. The golden set runs per §2.8 item 1 on the test copy, recorded below"
---

# 144 E: the trial

## Protocol, dated 2026-11-28, before the first page build (§2.8)

**Fixed before any page is written.**

### Where
- **Copy:** the operator's test copy, `delphi-kv2` on `~/.delphi-kv2`, workspace `delphi`.
- **Binary:** the one built from the `knowledge-v2` commit recorded under "Runs" when A0 starts.
- **Voiding rule:** a rebuild that changes page, validator or retrieval code voids an arm that has started.

### Topics (§2.8 item 2)
- **Selection:** every topic that had at least three sources holding stored text, counted on 2026-11-28 after the research of step 4 and the host backfill. Private topics were excluded.
- **Count:** 15 of the 22 topics qualified, so the minimum of 10 is met.
- **The topics:**

| # | Page slug | Research topic | Sources with text | Claims |
| --: | :-- | :-- | :-- | --: |
| 1 | `what-do-published-evaluations-2024-2026` | `what-do-published-evaluations-2024-2026-show-a58d8a12` | 18 of 18 | 14 |
| 2 | `how-reliable-are-llm-as-judge-setups-for` | `how-reliable-are-llm-as-judge-setups-for-grading-f6fd247d` | 16 of 16 | 15 |
| 3 | `which-publicly-available-benchmarks-for` | `which-publicly-available-benchmarks-for-general-cad691fe` | 10 of 11 | 15 |
| 4 | `what-are-the-dataset-licence-gating-and` | `what-are-the-dataset-licence-gating-and-9f9e2e3a` | 10 of 10 | 0 |
| 5 | `community-knowledge-sourcing-and-verific` | `how-do-wikipedia-and-other-community-knowledge-4177e82f` | 7 of 7 | 17 |
| 6 | `precedent-for-operator-directed-teaching` | `precedent-for-operator-directed-teaching-of-ai-ac0ddd59` | 6 of 6 | 0 |
| 7 | `how-are-well-known-ai-coding-agents-buil` | `how-are-well-known-ai-coding-agents-built-claude-7dc1c14e` | 6 of 6 | 0 |
| 8 | `how-are-user-advocate-ux-review-and-pers` | `how-are-user-advocate-ux-review-and-persona-92d94e4c` | 6 of 6 | 0 |
| 9 | `how-are-software-architect-or-planner-ai` | `how-are-software-architect-or-planner-ai-agents-acb9e374` | 6 of 6 | 0 |
| 10 | `how-are-ai-writing-and-editing-agents-de` | `how-are-ai-writing-and-editing-agents-designed-b1fd2284` | 6 of 6 | 0 |
| 11 | `how-are-ai-agents-that-send-external-mes` | `how-are-ai-agents-that-send-external-messages-491e9177` | 6 of 6 | 0 |
| 12 | `how-are-ai-administration-or-operations` | `how-are-ai-administration-or-operations-agents-d0cb46c5` | 6 of 6 | 0 |
| 13 | `how-are-adversarial-review-and-security` | `how-are-adversarial-review-and-security-red-team-2bb46943` | 6 of 6 | 0 |
| 14 | `how-are-general-personal-assistant-ai-ag` | `how-are-general-personal-assistant-ai-agents-2f776958` | 5 of 8 | 15 |
| 15 | `how-are-ai-debugging-and-root-cause-inve` | `how-are-ai-debugging-and-root-cause-f735a5e5` | 4 of 6 | 0 |

- **How "text" was counted:** a held-text block, or a stored `source.md` of more than 1,500 characters with at least 10 sentences of four or more words. That is a proxy for `citable_text`. The report gives each page's real count of citable records from its brief.

### Fixed (§2.8 item 3)
- **Configuration:** the bridge (`[bridge.claude]`, models chosen by role and tier, each call's served model recorded in its receipt) and `[bridge.jobs] pages = "manual"`.
- **What builds a page:** each page is built by `delphi-kv2 pages rebuild <slug>`, one topic at a time, in the order of the table.
- **Role packs and brief:** the writer's and validator's role packs and the brief, as they are in the recorded binary.

### Arms (§2.8 item 4)
- **A0:** §2.1 to §2.3, pages from evidence packs, findings and passages (slices S0, A, B, C1 and D).
- **A1:** only if §2.4 item 2 calls for it; not planned.

### Token caps (§2.8 item 5)
- **The allocation:** the operator chose 2026-11-28 to reallocate the 3,000,000-token budget, keeping its total: **A0 2,000,000; A1 600,000 (only if it runs); checks and reruns 400,000.**
- **The operator's words:** "follow your recommendation", on: "A0 2.0M, A1 0.6M (only if it runs), checks 0.4M".
- **An arm cut off by its cap** is `inconclusive` and cannot pass.

### The checker (§2.8 item 5)
- **Who checks:** a validator-role reader run in Delphi through `ask_family` on the OpenAI family, carried by Copilot (`gpt-6.2-sol` on 2026-11-28).
- **What it is blind to:** the arm and the validator's verdict.
- **The operator's audit:** the operator audits a fifth of the checks.
- **Deviation in where it runs:** the spec says "run in the host", but the host (Claude Code) is the writer's family, Claude. Spec 098 §3 allows a run in Delphi for a different model family. The operator agreed on 2026-11-28: "yes OpenAI is good though you may want to run it via copilot where there are more tokens".

### Floors (§2.8 item 5)
Each is counted over all 15 topics; a page that failed to build counts as delivering nothing.

| Measure | Floor |
| :-- | :-- |
| Delivered | at least 5 pages pass, and at least 50 kept statements are checked |
| Planted errors | at least 30, of each kind in §2.3 item 3; at most 10% pass |
| Kept statements | 10 per topic, those that turn on a negation or a number first; **at most 5% wrong**, each attributed to writer overreach, citation, or research distortion |
| Each page's lead | each delivered page's title, lead and headings are checked; a material error fails that page |
| False rejections | 10 failed statements are checked; at most 30% may be found supported |
| Value | at least 60% of the 15 topics count by the rubric below |
| Validator consistency | each page is validated twice; a unit whose two verdicts differ between `supported` and anything else is a disagreement; more than 10% of units means the arm does not pass |
| Leaks | any private or rejected material, any statement from outside the evidence, any unstated conflict fails the arm |
| Cost | tokens per delivered page, in full and cost-weighted |

### Value rubric (fixed)
A topic counts when the operator, reading its page against its seed, judges both of these:
1. it holds at least one cited statement the seed lacks, which is correct and relevant to the topic's question;
2. it reads as a page: a lead, ordered sections, links, a bibliography.

### Decisions (§2.8 item 7)
- **If A0 meets every floor:** the operator may approve an amendment returning the defaults. Nothing changes a default without that approval.
- **If not, or inconclusive:** unrequested builds stay off.
- **Trimming** is studied offline only if, in at least half of A0's failed attempts, three or fewer units fail (§2.8 item 6).

## Steps before A0 (§2.8 item 1)

1. **Golden set accepted** (operator, 2026-11-27; 140 D.md) and baselined on the copy: run `20261128T145329Z`, hybrid recall@10 0.9636, nDCG@10 0.9664.
2. **Slices S0, A, B, C1 and D** built and merged on `knowledge-v2` (merge `bdfc28c0`), and 145 A (switched off).
3. **Golden set after slice B and the research:**
   - **Runs:** `20261128T150413Z` and `20261128T151409Z`, hybrid recall@10 0.7818, nDCG@10 0.7846.
   - **Cause:** the four cases lost are four of the five topics researched in step 4. 144 B makes an answer from a run that read held text untrusted, so a search that admits no held text leaves it out. Lexical recall was unchanged.
   - **Response:** amendment 140-A1 (both views) was approved 2026-11-28 and is being built.
4. **Research:** 5 topics through a host (`record_research`) on 2026-11-28, giving 14 to 17 claims each. `research pack --all` wrote 4 packs; the personal-assistant topic has none (its 5 anchored quotes are not verbatim in its stored text).
5. **Backfill:**
   - `sources recheck --pointers` captured almost nothing itself: most sources "need a host capture".
   - **Host capture** (`capture_source`, 91 sources listed): link-only sources fell from 111 to 32; full captures rose from 48 to 127, with 119 held blocks.
   - `research pack --all` was run again.
6. **Golden set after the backfill: run `20261128T213153Z`, index generation 65.**
   - **The two views:** reading recall@10 0.9636, nDCG@10 0.9435 (service and hybrid), equal to the baseline; default 0.2364, nDCG 0.2391.
   - **The gap is held-text policy:** 16 of the 22 cases are topics whose runs read held sources.
   - **The earlier 0.78 was not policy:** about 420 chunks written after the copy's daemon had started (at 09:45, before the models existed at 09:52) never got vectors. `daemon restart` and `kb index` repaired that; see 140 A1.md.

## Runs

- **A0, binary:** `delphi-kv2` built from `knowledge-v2` at `b1d6b845` (2026-11-28; it includes 143 C and the 140 A1 fix, and no page, validator or retrieval change since). Copy daemon restarted on it the same day.
- **A0, pass 1 (2026-11-28):** one attempt in all; the run log is `~/.local/share/delphi-kv2/a0-run.log` on the operator's machine.
  - **Topic 1** (`what-do-published-evaluations-2024-2026`): one attempt, **failed**. The draft failed the page check twice with `a statement with no citation`: the writer opened with a bold summary sentence that carried no marker. The seed stands. This is the arm's result for this topic.
  - **11 topics were never attempted.** They were refused before any model call by 139 F's weekly page budget: 554,739 of 600,000 tokens had already been spent in seven days by the week's earlier test builds. No trial tokens were spent on them.
    - **Deviation:** the operator raised `[library.pages] week_tokens` on the copy to 2,600,000, which is A0's cap plus that prior spend, ratified on the copy. These 11 topics are then attempted once each, in the protocol's order.
  - **3 topics are "waiting for material"** (`what-are-the-dataset-licence-gating-and`, `how-are-ai-writing-and-editing-agents-de`, `how-are-ai-debugging-and-root-cause-inve`).
    - Their seed has no answer, finding or note to draw on, so no page is written, although each has 4 to 10 sources with text.
    - Under the protocol each counts as delivering nothing.
    - **Finding for the report:** 144 §2.7 item 1 lets a page be written from passages alone, but 139's seed gate refuses a topic whose seed is empty.
- **A0, pass 2 (2026-11-28), after the operator ratified `week_tokens = 2600000` and restarted the copy's daemon.** The run log is `~/.local/share/delphi-kv2/a0-run-2.log`.
  - **Three topics were attempted and failed the page check twice** with `a statement with no citation`:
    - `how-reliable-are-llm-as-judge-setups-for`: a transition sentence, "Other studies are less optimistic.";
    - `which-publicly-available-benchmarks-for`: a table row;
    - `community-knowledge-sourcing-and-verific`: a bold opening definition.
  - **One was cut off:** `precedent-for-operator-directed-teaching`'s rewrite call hit the bridge's daily limit.
  - **Seven were not attempted:** the daily limit asks for a typed confirmation, and the run was piped through `tee`, so there was no terminal.
- **A0 stopped by the operator, 2026-11-28: failed.**
  - **Result:** 5 attempts, 0 pages delivered. Every finished attempt failed on the closed marker rule (§2.2) before validation: the writer adds an unmarked lead, transition or table row and does not repair it on the second try.
  - **What it did not test:** the evidence and validator design. No draft reached the validator.
  - **The operator's words:** "make the fixes and we'll try again".
  - **Next:** amendment 144-A1, then a fresh arm A0b on all 15 topics with the fixed binary.
- **A0b binary:** `delphi-kv2` built from `knowledge-v2` at `ac71cf63` (2026-11-28). It carries 144-A1 (unmarked units dropped before validation), 144-A2 (the brief and the writer's skill agree with the marker rule; `pages replay-failed`) and 139-A1 (a seed from passages alone). Before A0b, `pages replay-failed` gives an estimate on A0's logged drafts.
- **`pages replay-failed` (2026-11-28) on A0's logged drafts:** 0 of 18 would pass (20 logged; 2 skipped as untraceable search-page drafts). The replay judged drafts written under the old brief against the topics' material as it is now, so the number is not an estimate of A0b. What it did show: most `unchecked` units failed mechanical pinpoint checks (the neighbouring-qualifier test, fragments, lead-ins), not the validator's judgement. Amendment 144-A3 fixes these.
- **A0b binary (final):** `delphi-kv2` built from `knowledge-v2` at `65a0f856` (2026-11-28). It carries 144-A1, A2 and A3, and 139-A1, and supersedes `ac71cf63`.
- **A0b (2026-11-29, 03:01 to 05:20 UTC): failed, 0 of 14 attempted topics delivered.**
  - **Binary:** the daemon ran `05a61614` (started 2026-11-28 21:36 local), so the arm carried 144-A1, A2 and 139-A1 but **not A3**. A3's build (`65a0f856`) came after the arm began.
  - **The 28 failed drafts' failing units:**

    | Units | Reason |
    | --: | :-- |
    | 158 | the passage is from a record the unit does not cite |
    | 84 | no cited record states it |
    | 79 | not whole sentences (A3) |
    | 58 | adjacent qualifier (A3) |
    | 52 | fabricated citation (the validator's material lacked an id the writer had: suspected defect) |
    | 34 | not in the cited record's source text |
    | 28 | a pronoun left without its subject |
    | 9 | lead-in |
    | 3 | overstated |
    | 2 | too much deleted |
    | 2 | conflict |
    | 1 | no cited lead |

  - **Reading:** misattribution (support found in another given record) is the largest class; A3 covers about a quarter of the failing units.
  - **Next (proposed):** investigate the writer/validator material mismatch, then amendment 144-A4 (citation repair), then arm A0c with A3 and A4.
- **S6 under 144-A4 (published and marked), binary:** `delphi-kv2` from `knowledge-v2` at `2dc82192` (2026-11-29). It carries A4 S2, S1 and S3, 143 C1 and 145 A2.
  - The standard is now the proportionate one of A4: pages publish when the hard lines hold, every statement carries a mark, and the validator samples.
  - **What the operator judges:** value against the seeds (at least 60% of the 15), material errors in leads (at most 2 pages), and tokens per page (under 40,000).
  - **Before the build:** the integrity-only replay of S6 is not built, so the 15 topics are built directly.
- **S6 run 1 (2026-11-29, daemon on `2dc82192`, started 14:46 local): the first written pages.**
  - **Published (3):** `how-reliable-are-llm-as-judge-setups-for`, `community-knowledge-sourcing-and-verific` and `precedent-for-operator-directed-teaching` (the last with a Contested section).
  - **Seed kept (2):**
    - `what-are-the-dataset-licence-gating-and`: the held-text exit limit was wrongly applied to the local page;
    - `how-are-ai-writing-and-editing-agents-de`: seed rebuilt.
  - **Not attempted (8):** the daily page cap (`per_day` 20) was spent.
  - **No event:** `what-do-published-evaluations-2024-2026` and `which-publicly-available-benchmarks-for`.
  - **Marks:**

    | Page | Supported | Unchecked | Citation needed | Failed verification |
    | :-- | --: | --: | --: | --: |
    | Wikipedia sourcing | 11 | 24 | 1 | 0 |
    | Teaching | 6 | 27 | 13 | 0 |
    | LLM-as-judge | 0 | 37 | 9 | 1 |

  - **Why LLM-as-judge has none supported:** of 26 units judged, 8 were "record not in the validator's material" and 5 were "no cited record states it".
  - **Tokens per page:** 73,171 to 93,474 (validator 46,172 to 51,194; writer 26,393 to 47,302), against the target of under 40,000.
  - **Response:**
    - the A4-fix builder: the validator is shown only the records of the units it judges, and the held-text limit applies at exits only;
    - `per_day` raised to 40 on the copy, which the operator ratifies.
- **S6 run 2, binary:** `delphi-kv2` from `knowledge-v2` at `2eaf4ba1` (2026-11-29). It adds:
  - the A4 fix: the validator is shown only the judged units' records, and held text is checked at exits only;
  - 139 H′: history, disputes, refresh by unit and staged notes;
  - A4-S5: research and page units in agents' search, with their marks.
- **S6 run 2 (2026-11-29, daemon on `2eaf4ba1`, started 17:20 local): 13 of 15 topics published** (8 plain, 5 with a Contested section).
  - **Seed kept (2):**
    - `how-are-ai-writing-and-editing-agents-de`: a correct hard line ("quotation not verbatim in any cited source: truth before harmony");
    - `how-are-general-personal-assistant-ai-ag`: the validator's call reached the bridge's budget.
  - **Marks:** of the units the validator judged, about 80 to 100% were supported on most pages. Unchecked units number 16 to 46 per page, because idle validation is `manual` on the copy. Citation-needed units number 2 to 24 per page.
  - **Defect:** `how-are-well-known-ai-coding-agents-buil` had 17 of 31 judged units "its record is not in the validator's material", after the A4 fix that should prevent it.
  - **Tokens per page:** 59,680 to 104,858, about 77,000 on average (writer 25,224 to 64,294; validator 26,612 to 53,550), against the target of under 40,000.
  - **The operator's verdict on value, 2026-11-29:** "these pages are good. fix the bug and keep going". The operator judged the pages worth having over their seeds: the value measure passes.
  - **Next:** the material defect fix and a cost cut (narrower claim windows for the validator, a cap on the writer's evidence).
- **Check run, binary:** `delphi-kv2` from `knowledge-v2` at `61e30353` (2026-11-29 21:27 local). It adds:
  - 144 A4-cost: record ids read without their dressing; claim windows of 1,536 characters; writer evidence capped at 24 KiB;
  - 145 B: the gate switched on; held text and research for every role.

  Measures: tokens per page (target under 40,000) and the share of judged units supported now that the record-id defect is fixed. Flaky in the full run: `service::encyclopedia_reads_tests::every_encyclopedia_read_leaves_the_workspace_byte_identical_and_calls_no_model`, which passes alone 3 of 3 times; also reported flaky by two earlier builders.
