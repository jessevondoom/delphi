# Xenia: linked and shared coordination

Xenia is how one party in Delphi decides what it may do with what another party sends it. It has two tiers, and one rule holds across both. The design is [`specs/011`](../../specs/011-xenia-trust-model.md) §13 (amendment 011-A1); this page summarizes it and the spec decides.

## The two tiers

| | [Local tier](local/README.md) | [Federated tier](federated/README.md) |
| :-- | :-- | :-- |
| Who | agents of one operator on one machine: sessions, threads, subagents | installs and stores of one org; org bundles |
| Carried by | the messenger envelope, the cross-session coordination skill, the forge's claims and notes | signed records in a git store; bundles |
| Signed | no (hashed against change in transit only) | yes, by an operator key, checked against the roster |
| Approves anything | never | never |

The boundary is the machine and the signature. A message that leaves the machine, or comes from another install, is federated: a signed record checked against the roster, or not Xenia at all (outside data, $L_0$). Nothing upgrades a local message to a federated record.

## The rule across both: a guest cannot grant the host's authority

Whatever arrives, from a peer session, a subagent, another install or an org's store, is a guest. It can inform; it cannot grant, approve, escalate or widen anything that belongs to the receiving operator. A peer's message is never the operator's instruction, words a message says the operator said are only a claim, and a request routed through another party stays the requester's. The full rule and its home is [`specs/011`](../../specs/011-xenia-trust-model.md) §13.3; `AGENTS.md`, the [cross-session coordination skill](../../skills/cross-session-coordination/SKILL.md) and spec 001 §6E.5 apply it.

## How a message names its tier

The tier is set by code, never by text inside the message (011 §13.4). A local message's envelope carries `xenia_tier: local`, set by the daemon (not built yet: spec 001's slice A6-S1). A federated record carries no such key: its signature and the path it arrived by are its tier.
