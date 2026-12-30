---
name: threat-modeling
description: "Find how an attacker could abuse a design or change (STRIDE, plus agent threats such as prompt injection): login, uploads, secrets, permissions, untrusted input. Use for security review."
authorized_agents:
  - red-team
input_schema:
  type: object
  required: ["target"]
  properties:
    target:
      type: string
      description: "Design, spec or diff to model"
    boundaries:
      type: string
      description: "Trust boundaries involved, if known"
output_schema:
  type: object
  required: ["model"]
  properties:
    model:
      type: string
      description: "Path of the threat model with ranked threats and mitigations"
required_permissions:
  - read:all
  - write:project
---
# Threat Modeling

Find how it breaks under attack while it is still cheap to change.

## When to use
- A feature handles untrusted input, runs commands, calls the network, or moves data between trust levels.
- In everyday words: hack, hacker, malicious, harden, is it secure, break in, leak, steal, abuse, privacy.

## Steps
1. Draw the data flow in words: sources, processes, stores, and where each crosses a trust boundary. Mark every place external content enters.
2. For each boundary crossing, apply STRIDE: spoofing, tampering, repudiation, information disclosure, denial of service, elevation of privilege.
3. Add the agent-specific questions: can injected text reach an instruction channel or count as approval? Does a Delphi publish match the files and destination the operator confirmed? Can anything write memory or rules that are loaded later? Can a tool be widened beyond the role's scope?
4. For each credible threat, write the attack in one or two sentences, the impact, and the existing control, if any.
5. Rank by impact and likelihood. Propose the cheapest mitigation per top threat, and say which is already covered by a spec or a check. Before you propose a guard, try to go round it with what the attacker already holds at that point (skill `security-theater`); one that stops nobody and catches no mistake goes under **Known, not pursued**, with no severity.
6. List assumptions and what is out of scope.

## Done when
Every boundary crossing has been considered, and the top threats each have a concrete attack and a mitigation or an accepted risk.

When finalizing the review, return each reusable finding with affected `rules:` and project `paths:` when known. The root session saves it with `delphi finding save`, then runs `delphi recall record --from <pointer> --cue <plain retrieval cue>`. The lesson must stay local-only under ignored `lessons/`; do not share or bundle it. Never put the finding itself in the cue; with no durable pointer, the session records no lesson.

## Pitfalls
- A generic list of threats not tied to this design.
- Stopping at the first finding.
