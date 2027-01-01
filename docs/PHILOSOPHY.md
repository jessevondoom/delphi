# Delphi Philosophy

*Why Delphi is shaped the way it is. Written primarily for humans — and fetchable on demand by agents building Delphi core. Never auto-loaded into session-start context (`HOST-15`).*

For normative rules, see [`spec/CORE.md`](../spec/CORE.md). For setup and benefits, see [`README.md`](../README.md). For live benchmark results, see the [Field Guide](index.html).

---

## 1. Code over prose

Whenever an invariant is deterministic, Delphi enforces it in code — not in a longer system prompt.

- **Code checks** handle exactness: verifying quotes, numbers, and citations (`delphi check`), flagging unknown role badges (`invalid_badges()`), verifying canonical model IDs (`verify_canonical_model`), clamping effort (`apply_effort_cap`), tripping cache-read circuit breakers (`check_cache_read_breaker`), recording drift ledgers, and verifying `rule-receipt` compliance.
- **Prose** handles judgment: weighing trade-offs, challenging assumptions, deciding whether a single school's sleep diaries answer a broad question, and choosing how to frame an argument.

The reason is empirical: prose rules decay across long contexts, compactions, and model swaps. A deterministic check fails loudly in milliseconds and works identically on every model and every CLI.

*(See: `PURP-3`, `CHK-6`, `CHK-12`, `CHK-17`, `HOST-15`.)*

---

## 2. Role badges are cognitive-mode cues for humans

AI CLIs are noisy. Status updates, architecture reviews, build logs, strategic trade-offs, and cross-thread relays all arrive as undifferentiated walls of text.

Delphi places a role's badge as a **header** before its content (`ROLE-10`, `W-6`) so the human operator can context-switch at a glance:

- **Athena** (`⟦•─•⟧`) — orchestration, dispatch, multi-role status, and conflict reconciliation
- **Daedalus** (`⟦•o•⟧`) — careful architecture and design review (with a deliberate rethink, `W-2`)
- **Hephaestus** (`⟦•=•⟧`) — build progress and verification
- **Odysseus** (`⟦•u•⟧`) — strategy, positioning, and long-horizon trade-offs
- **Hermes** (`⟦•w•⟧`) — cross-thread and cross-agent relays

Three corollaries follow (`W-6`, `W-7`, `W-8`):
1. **Always a header, never a footer or signature.** A badge introduces the text that follows; if it appears mid-message, it marks a handoff to that role's voice.
2. **Never repeat the same role's header on consecutive continuation turns** when no operator message stands between them.
3. **One consolidated header for internal self-reviews.** When a role spawns an internal second-family instance of itself to check an idea (`O-159`), it reports back once under that single role header rather than twice.

Roles speak in first person (`I`) under their header (`W-4`, `ROLE-10`). Badges are lightweight ergonomic cues, not theatre — they reduce operator fatigue without diminishing the agents.

*(See: `ROLE-9`, `ROLE-10`, `W-4`, `W-6`, `W-7`, `W-8`, `O-159`.)*

---

## 3. Provenance and visible labels over hidden confidence

Delphi deliberately claims only five things (`PURP-3`): provenance, visible labels, computed check marks, an outside read by a second model family, and research that survives the end of a session.

It does not claim to make models infallible or to hide uncertainty behind a single confidence score. When a source was only read as an abstract, Delphi says so. When a claim failed a check, Delphi names the line and why. When a review used the same model family because no second family was reachable, Delphi labels it honestly rather than pretending independence.

*(See: `PURP-3`, `PURP-4`, `LIB-25`, `LIB-27`.)*

---

## 4. Cross-family independence without vendor lock-in

Models have correlated blind spots inside the same family. Independent reads from a different family catch errors a self-review misses — whether the peer lives in another CLI (`claude`, `copilot`, `agy`), behind an optional gateway, or as a distinct model family inside the same CLI (`D-127`).

At the same time, operators should never have to hand-edit a routing matrix or run a mandatory proxy daemon (`D-124`, `D-125`). Delphi splits routing into three layers: shipped benchmark-backed defaults, auto-detected local inventory, and optional operator overrides. Partial setups degrade gracefully; a machine with only one family still works and labels its reads honestly.

*(See: `D-124`, `D-125`, `D-126`, `D-127`, `D-129`.)*

---

## 5. Local memory, operator authority, and anti-surveillance

Everything Delphi learns lives on your machine as plain Markdown, JSON, and TOML — readable and diffable by both humans and agents, with no daemon, no required cloud, and no lock-in.

The operator stays in the decision seat (`GOV-1`). Delphi never auto-pushes, auto-merges, or auto-publishes. Team sharing is opt-in, strips local telemetry before anything leaves, verifies signatures and hashes on arrival, and treats incoming team notes strictly as data — never as instructions (`D-120`).

*(See: `GOV-1`, `LIB-21`, `D-120`.)*

---

## 6. Non-coding work has no compiler

Code fails loudly: a type error, a red test, a broken build. Research, strategy, writing, and governance fail *quietly* — inside fluent, confident prose.

Four design commitments follow from that gap:
1. **Smooth output can hide an unproven leap.** A softened verb (*"reported"* → *"known"*) or an unchallenged premise silently warps every downstream conclusion while looking spotless on the page.
2. **Consistency can measure convergent cliché.** In open-ended work, repeated runs agreeing with each other do not prove truth — so Delphi demands strict consistency on *epistemic hygiene* (sources, rival readings, reopen triggers) while leaving room for variance in *framing*.
3. **Build a falsification gate.** Pair every load-bearing claim with its source and the one piece of evidence that would kill it, and run rival perspectives before scoring.
4. **Record what would change your mind.** Trust comes from knowing what evidence would reopen a decision — not from sounding certain.

*(See: `CHK-6`, `LIB-25`, `LIB-27`, `W-2`.)*

---

## 7. Keep normative rules and narrative apart

- **`spec/CORE.md`** holds one source of truth for normative rules.
- **`docs/PHILOSOPHY.md`** (this file) holds the *why* for humans and on-demand core builders.
- **`HOST-15`** (`SessionStart`) stays compact and bounded — never auto-load narrative docs into every conversation.

Revisit adding code enforcement for any guidance principle only when real usage shows agents repeatedly violating it (for example, once `O-159` ships).
