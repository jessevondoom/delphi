# Day-1 check: the daemon's own research runner on 0.6.8 (2026-12-05)

Run `r-t_0004`, `runner: daemon`, depth `survey`, `new: true`. Question: the 2026-11-18 strategy topic that drew zero claims ("How do expert business strategists think…", topic `how-do-expert-business-strategists-think-core-532f3bc1`). Install: delphi 0.6.8, daemon restarted by the operator after `[bridge.claude]` was configured (the first attempt, before the restart, answered `scout: no_model_seat`).

## Result

| Measure | 2026-11-18 (0.6.7) | 2026-12-05 (0.6.8 + bridge) |
| :-- | --: | --: |
| Model calls by the scout (synthesis attempts) | 0 | 1 |
| Claims kept | 0 | **18** |
| Sources kept | 0 | 3 (MIT Sloan Management Review, Hall & Partners, a strategy-toolkit site) |
| Sub-questions covered | none | 2 of 4 (kernel logic; critiques). Not covered: Blue Ocean / Wardley / 7 Powers; cascades and OKRs (1 claim) |
| Claims validated | 0 | **0** (all `noted` or `checking`; one trusted source) |
| Status | no claim | `partial`, stopped on `step_budget` (15 steps, 3 check steps, 123 s) |
| Citation check | — | not run: "the step budget was spent" |

Every claim carries a verbatim quote and its URL; the answer marks each statement with its claim and says "Not found." where nothing answered.

## What limited it

1. **The scout spent 9 of 15 steps on fetches the gate refused.** It fetched addresses not in any search result (McKinsey ×4, Emerald ×3, INFORMS, openinnovation.eu): from model memory, outside the trusted list. The fetch rule (spec 098 §7.5 item 7a) allows only trusted hosts and the daemon's own search results, so each was `gate deny`. This is now the main bottleneck, not the model seat.
2. **Survey depth is too small for a four-part strategy question**: 15 steps, 2 searches. `deep` or a continuation (`topic_id`) would cover the rest.
3. **Source quality**: one reputable source (MIT SMR); two secondary blogs paraphrasing Rumelt. No primary text (Rumelt, Porter, Martin, Kim & Mauborgne, Wardley, Helmer).
4. **No validation inside the run**: the validator re-check depends on the bridged `validation` job (`auto`, idle share).

## Verdict for the strategy plan

The zero-claims cause is fixed on the main install: the loop now produces cited claims on a question it failed before. The round-2 forecast ("≥5 validated claims by 2026-12-19") is not met yet: 18 noted, 0 validated. Before the benchmark, the cheapest fixes are (a) tell the scout to fetch only search results or trusted hosts, so steps aren't burned on refusals, and (b) a deeper default for strategy questions. Both need a spec amendment, not a new spec.
