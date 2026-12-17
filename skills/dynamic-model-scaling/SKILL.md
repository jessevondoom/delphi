---
name: dynamic-model-scaling
description: "Choose the model tier and thinking budget for a handoff from task signals and retry history. Use when writing a routing directive or after a failed attempt."
authorized_agents:
  - orchestrator
input_schema:
  type: object
  required: ["task"]
  properties:
    task:
      type: string
      description: "What is being dispatched"
    signals:
      type: string
      description: "Context size, ambiguity, prior attempts and failures"
output_schema:
  type: object
  required: ["model_tier"]
  properties:
    model_tier:
      type: string
      description: "The tier for the handoff"
    reason:
      type: string
      description: "One line naming the signal that decided it"
required_permissions:
  - read:all
---
# Dynamic Model Scaling

Spend capability where the task needs it and nowhere else. Routing is by tier; the runtime resolves tiers to models.

## When to use
- Writing the `routing_directive` of a handoff.
- A task failed verification, or hit its turn budget, and needs a retry decision.
- The operator set a spend limit or a pause point for the session.

## Steps
1. Read `context/model-capabilities.md` for what each class is good at. The classes are `fast`, `workhorse` and `frontier`; config decides which concrete model serves each.
2. Start from the cheapest class that fits: mechanical lookups and triage are `fast`, ordinary implementation is `workhorse`.
3. Raise the class or the thinking budget for: genuine ambiguity, a large cross-file context, a design decision, or a concurrency or security question. Work that touches GOVERNANCE.md, security boundaries, state machines or update migrations goes to `frontier` with a high budget.
4. After a failed verification gate on a `fast` or `workhorse` model, never retry with the same model and budget. Raise one of them and say which.
5. For review and critique, choose a different model family from the author's when more than one is configured. With one family, use a different class or a fresh context and mark the review `homogeneous`.
6. Put the class in `routing_directive.model_tier` and one line of reason in `scaling_rationale`. Never write model IDs or endpoints; the linter rejects both.

## Managing a spend balance
When the operator sets a spend limit or a pause point for a session:
1. **Name the tier on every dispatch.** Never leave a worker on the host's default. A host default can resolve to the most expensive model and multiply the spend of every turn that worker takes. Pick the class for the task (steps 2–3 above). Choose a frontier class on purpose, with a reason, never by default.
2. **Read spend from a live source, and check how fresh it is.** Before you quote a figure, read its as-of time. If that time is older than the last few minutes of activity, the figure is stale. Say so, and find the live source rather than reporting the stale number as current. A limit can come in more than one unit, such as AI credits or premium-request units. Report both side by side, with the as-of time, and compare against the unit the limit names. The ratio between units moves with the class mix, so never convert one limit into another. Never report spend in money.
3. **Check on a fixed timer.** With a pause point set, schedule a check at a fixed interval the operator names (six minutes is a reasonable default). Also check at each worker notification. Record the threshold, with the operator's words, where the session keeps state.
4. **Pause only at the limit.** A changed threshold, or a hunch, is not a pause. Pause when the live figure reaches the limit, and resume when the operator lifts it. Each pause and resume costs every running worker a turn and loses its momentum.
5. **Pause cleanly.** Tell every running worker at once to finish the edit in progress, start nothing new, and report its PR, head and what is left. Record each reply as resume state. On resume, send each worker back to exactly that state.
6. **Break spend down by worker and class.** When spend runs ahead of plan, total it per worker and per class. An outlier usually means a worker was left on the wrong class, not that the work was too large.

**Host notes.** In GitHub Copilot CLI, the cloud session-usage view can lag an hour or more. The local session store's `assistant_usage_events` table records every model call within seconds: `total_nano_aiu` / 1e9 is the AI credits (every row counts), and `agent_id` names the worker. Premium-request units are `request_multiplier` summed over rows with `initiator = 'user'` only: rows from `agent`, `sub-agent` and `compaction` carry a multiplier that is not billed, so summing every row overstates units many times over. The session's `events.jsonl` `session.usage_checkpoint` (`totalPremiumRequests`, `totalNanoAiu`) is the host's own total to reconcile against.

## Done when
The directive names a class, the reason cites an observed signal, and a retry changed something (class, budget, context or instructions) rather than repeating the same call. Under a spend limit, every dispatch named its class, and every spend figure reported was live and carried its as-of time.

## Pitfalls
- Escalating on the first failure without reading why it failed.
- Giving every task the top tier "to be safe".
- Leaving a worker on the host's default model, which can silently be the top tier.
- Quoting a spend figure without checking its as-of time, then pausing (or not pausing) on a stale number.
