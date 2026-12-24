---
state: built
date: 2026-12-23
title: "hybrid vector part active (spec 041 §4.2 as written)"
---

Follow-up to S2, which built the ranking. Spec 041 §4.2 says the score is the hybrid lexical + vector rank; S2 built the vector part, but only `delphi route` (the CLI) passed the embedding model. The MCP `route` tool and the orchestrator briefing passed none, so the roles were ranked by words alone wherever a host asked.

This slice:

- The MCP `route` tool and the `consult_orchestrator` briefing open the local embedding model (`embed::open_default`, the one compiled into release builds or `$DELPHI_HOME/models/embed.dlphmdl`) and pass it to the ranking; with none they rank by words, as before. No generative model runs.
- The vector part's share is `agent_registry::VECTOR_SHARE` = 0.25 (was a fixed 0.5). On the tune split of the operator's labels (75 tasks, bge-base-en-v1.5), 0.5 lost recall@3 and @5; 0.25 kept them (0.773, 0.827) and raised recall@1 (0.347 to 0.360). The holdout was not measured.
- Determinism: each registry entry is embedded in a pass of its own (a batch pads to its longest text, so a vector depended on what else was missing from the cache), and the vector part is rounded to 0.001. Rounding does not remove every boundary: a float difference that straddles a 0.001 step (another machine or backend, say) can still swap two entries whose scores are that close.
- Budget: per call the vector part embeds at most 256 entries missing from the cache, texts of at most 4,096 characters, on at most 4 threads (started fallibly), within 10 seconds counted from before the model is opened; the vector part runs on a thread of its own and the answer is waited for only until that deadline, so a stalled model call never holds the response (the thread may finish later and only fills the cache). Past any of these, on a worker that cannot be started, and on any model failure or panic (opening it, its id, its floor, a vector, a worker), or a floor or score that is not finite or not in range, the whole pool is ranked by words. What was embedded within the budget is kept, so a large registry warms over calls. At most one vector-part thread runs per model and one open per home at a time (an admission slot taken without waiting and given back when the work really ends): while one is in flight, stalled or not, every other request ranks by words at once and starts no thread, so a stalled model cannot pile up threads. Two requests at the same moment therefore get one hybrid answer and one by words. The model is loaded once per process.
- Adopt coverage on the tune split falls from 0.160 to 0.067 when a model is present: the vector part narrows the gap to the rival, which lowers confidence. The adopt threshold was set on words alone; recalibrating it is not part of this slice (spec 098 OD-3).
