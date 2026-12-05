# Hephaestus ⟦•=•⟧: capacity lens (panel round 1)

via delphi · Claude seat

Lens: what one operator directing agents can carry, and what each option really costs. Read from the repo on 2026-12-05; estimates are marked as such.

## 1. Why the research runs produced zero claims (read this first)

I read all 23 records in `research/topics/*/record.json` (main checkout) and the runner (`crates/delphi-engine/src/research_run.rs`, `research_host.rs`, `research.rs`, `route.rs`).

- **18 of 23 records end with zero claims. Every run by the daemon's own reader (`r-t_*` run ids) shows `synthesis: {attempts: 0}` and `plan_kind: fixed`.** That is true of every one, including runs that read 10 pages (`what-are-the-dataset-licence…`, 10 pages in 18 seconds, 0 claims).
- **The cause is routing, not the web.** The scout's plan, page-reading and answer calls are single turns (`research.rs::scout_route`, `turn_by_turn: true, single_call: true`). Until spec 143 a harness could never serve a single turn. On a subscription-only install, `scout_key()` returned `None`, and every `extract` failed at once with `NO_SCOUT_MODEL`. The failure was logged below the default level. The knowledge-v2 handoff (`missions/2026-11-25-knowledge-v2/handoff.md` §1) says so in plain words: "every endpoint a harness, so the writer, the validator and the scout's own calls could never run". So the plan fell back to the fixed plan, whose queries are the question cut at about 200 characters ("…and how strategy").
- **Secondary causes are real but smaller.** The fetcher accepts text content types only, so every `arxiv.org/pdf/*` fails by design (`fact_fetch.rs`, `only_text_content_types_are_accepted`), while `arxiv.org/html/*` is fetched. INFORMS and Springer pages failed. Substack URLs handed back by the host were `not_fetchable` (not on the trusted list). One run hit `step_budget` after spending its 15 steps on failed publisher fetches.
- **The empty knowledge base did not matter.** `kb_empty` is reported, but nothing downstream needed it.
- **What has produced claims:** the 5 host-runner runs (`h-t_*`, 2026-11-28). In those, Claude Code read the pages itself and handed over quotes, and Delphi's check found every quote in the stored text (`quotes_found: 15, quotes_not_found: 0`). The strategy host run `h-t_0017` handed over URLs only (0 steps), so it drew nothing.
- **Status of the fix:** spec 143 (the single-turn harness bridge) is built (A, B, C, D, G) and in v0.6.8 (2026-12-03). Its live proof (slice E, 2026-11-27) wrote topic **pages** through the bridge at about 77,000 tokens per attempt. **No research run through the bridge is on record.**

**Diagnosis:** the loop never ran. Delphi has no evidence yet that its reader fails on strategy questions, because its reader has never read one. That is better news than the brief suggests, and worse news for Odysseus's forecast (below).

## 2. What each option uses, built and proven

| | Uses (built) | Proven live |
|---|---|---|
| **0** | everything; 138a, 058, 135 PRs merged today; about 160 PRs and 375 non-merge commits since 2026-11-21 | plumbing only |
| **F1 Prove the loop** | research runner (112/114), empty-result causes (`research_empty.rs`, 124 S11), library and quote check (`parse_claims`: a verbatim quote of 3 or more words must be in the fetched text), `LiveValidator`, 143 bridge, `delphi research continue/show/log/pack`, evidence packs (144) | host-runner path yes; bridge for pages only; in-daemon scout never |
| **F2 Research desk** | F1, plus pages (139) and the writer | pages: 2 live attempts, both kept the seed (`fabricated citation`) |
| **F3 Shared KB** | library claims, trust ladder; git; Xenia and bundles (011, 012, 022-027) are retired, not used | Xenia and bundles never against a real organisation |

The 037/048 harnesses (`delphi train`; judge, review and report in X4-X6) are built for code cases run by `delphi run` with `--budget-usd`. Adapting them to graded research answers costs more than a spreadsheet does. Do not use them for the first test.

## 3. Operator attention and the maintenance tail

The hour figures are estimates; operator time is not instrumented.

- **Option 0:** at about 80 merged PRs a week, the operator approves specs, merges gate-changing PRs at a terminal and reads Councils. I estimate **15-25 h a week**, and it is the cost that never ends.
- **What stays alive under any freeze, about 3-5 h a week:**
  - **Host CLI drift.** The bridge depends on eight `claude` CLI flags (`--tools ""`, `--strict-mcp-config` and others, handoff §3.1), and three host plugins (Claude Code, Copilot, Codex) follow their CLIs' updates. The bridge is now on the loop's critical path, so "freeze carriers" cannot include it.
  - **Releases.** v0.6.6, 0.6.7 and 0.6.8 shipped in 13 days.
  - **The `deny.toml` zip waivers** fall due **2026-12-17**, inside any test window.
  - **Flaky CI reruns.**
  - **Governance per fix.** Each fix needs a spec amendment, a claim, three gates, a PR and the operator's merge.
- **What freezing frees:** spec approvals, merge reading and Council reading, about 10-20 h a week. It frees nothing if in-flight stacks (136/137 approved, 5 open PRs) keep "just finishing". The freeze has to name them.
- **Weekly cost of each finalist:**
  - **F1:** about 6-8 h a week for two weeks (questions, rubric, blind grading of 20 answers at about 15 minutes each), then about 3 h.
  - **F2:** about 8-12 h a week, and none of it can be delegated: reader relationships, editing, hand fixes.
  - **F3:** about 4-8 h a week of build-free work, but recruiting and review chasing are human work an agent cannot do.

## 4. Hidden work before each first real test

- **F1:**
  - Set up the bridge on the real install (`delphi bridge setup claude`) and confirm the `[search]` engine key.
  - Raise `[bridge.limits]` (ratified). At the defaults (300k tokens per 5-hour window, 1M a day), and at roughly 20-35k tokens per bridged call (measured on pages), one survey run of about 10 pages is about 250-350k tokens. Ten questions plus a rerun fill about 3-6 days of the default daily cap. This is an estimate scaled from the 77k-token page attempt.
  - Make **blindness real.** Delphi's output gives itself away ("(not validated)", claim markers, `noted`), and the grader is its builder.
  - Build a citation check that runs on the **competitor's** report. Delphi's own claims are already checked.
- **F2:** all of F1, plus fixing the page writer's citation overreach (spec 144, still a draft), plus about 77k tokens per page attempt.
- **F3:** export of the library to a repo layout, identity per contributor, merge rules for claim files. Daedalus's labyrinth warning is right that each of these becomes a spec later. Month one needs none of them.

## 5. Where Odysseus is wrong

1. **His first forecast measures a cause that is already fixed.** "Fetch failures and step budget explain ≥60% of failures" (p = 0.55) rests on the brief's account. The records show the dominant cause was no model seat for the scout, which spec 143 addressed. The 10-question run will test a system that has never run, so expect **new** failure classes (bridge caps, CLI-flag drift, the verbatim-quote rule rejecting paraphrase). Rewrite the forecast so the classification is done on the new runs only.
2. **"Confirm or build the URL/passage check" is half done already.** For Delphi's own claims it exists and held 15 of 15. What is missing is running the same check on the host deep-research report, without which "invented sources" cannot be scored for both sides. Build that, about a day of agent work.
3. **The test, as written, can punish the differentiator.** No PDFs, a trusted list and verbatim quotes make Delphi's answers thinner. A single blind "usefulness" score will favour the host. The rubric must score traceability and usefulness separately, and the decision rule must say in advance which one decides.
4. **The operator cannot grade blind.** He named the risk of the operator overruling a loss. The bigger risk is that the operator **recognises** the output. Either normalise both answers by code (strip markers, same template) or add one outside grader.
5. **"No new code for the first month" (F3) is cheap in build and dear in attention.** Under a capacity lens, F2 is the most expensive finalist, not "workable": its load is the one thing agents cannot take.

## 6. Ranking (capacity lens)

1. **F1, prove the loop.** Most of it is built, the binding unknown can be settled on day 1, and it costs about 6-8 h a week.
2. **F3, shared KB, only if the group exists.** Near-zero build. If there is no group, drop it.
3. **F2, research desk.** It needs F1's loop working plus the highest non-delegable load.
4. **Option 0.** It costs the most attention per week and produces no evidence.

## 7. Minimum build list for F1's test in 10 days

0. **Day 1, operator, about 1 h:** bridge credential, search key, raised limits. Then run `delphi research continue` on `how-do-expert-business-strategists-think-core-532f3bc1`. Pass condition: `synthesis.attempts > 0` and `scout_call_failed` = 0. **This one run settles whether the zero-claims cause is gone.**
1. **arXiv rewrite.** A deterministic `arxiv.org/pdf/X` → `/html/X` (or `/abs/X`) rewrite in the fetcher. One small slice; it needs a spec amendment.
2. **Competitor citation check.** It takes a host report (Markdown export), extracts URLs and quoted passages, fetches them through `fact_fetch`, and reports whether each page exists and contains the passage. About a day.
3. **Blind normaliser.** Code strips both outputs to one template, assigns A/B at random and seals the key. Half a day.
4. **Failure table.** A script over `record.json` (`refused`, `stopped`, the causes `research_empty.rs` already enumerates). A few hours.
5. **Questions and rubric,** written by the operator before any run. 3-4 h.

**Not needed:** Councils, pages, the 037 harness, the strategist step. Add the strategist only as a second arm once the bare loop has a score.

## 8. Operator questions that would change my ranking

1. **For the 10 days, will you stop approving new specs and stop merging PRs that are not test fixes, and will test-found fixes run under a lighter governance mode?** If not, F1's 10 days become about 25, and F1's lead over the others narrows.
2. **What is "Delphi" in the test: the daemon's own scout through the bridge, or the host-runner path (your host reads, Delphi checks quotes and keeps claims)?** The host-runner path works today, but if it wins, the winner is a checking layer over Claude. That raises G1 (the sidecar) above F3 and F2.
3. **Do you have two or more people, now, who would share a knowledge base on shared questions?** Yes moves F3 to a close second and sets the order for after F1. No retires Xenia and bundles outright.
