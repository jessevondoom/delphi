---
name: due-diligence
description: "Research a company with source provenance: vendor due diligence (legal, procurement, security, compliance) or sales prospect scouting. Recent history, public claims, verified sources, read depth and reopen triggers."
authorized_agents:
  - orchestrator
  - scout
  - strategist
  - validator
  - red-team
  - advocate
  - writer
required_permissions:
  - read:all
  - network:gated
  - shell:scoped_scripts
---
# Due Diligence

One way of researching an organisation, for two uses: deciding whether to rely on a vendor, and preparing to approach a prospect. The provenance rules are the same for both; only the questions differ.

## When to use
- **Vendor due diligence:** legal, procurement, security or compliance review before signing, renewing or sharing data with a supplier, partner or processor.
- **Sales scouting:** prospect or account intelligence before outreach or a meeting: recent history, what they say about themselves, what can be verified.
- In everyday words: vet this vendor, check out this company, can we trust their claims, prospect research, account brief.
- Not for checking one claim, limit or price (`primary-source-verification`).
- Not for sizing up competitors to choose a position (`advantage-analysis`).
- Not for the licences or vulnerabilities of a code dependency (`dependency-audit`).
- Not legal advice, a security test or a certification: it reports what sources show.

## Steps
1. **Frame it.** Write down the mode (`vendor` or `sales`), the exact legal entity and product, the decision it serves, the time window and what would change the decision. A sales question used for a vendor decision (or the reverse) is a new frame.
2. **Search the library first.** `delphi library search <words>`, one subject at a time. An old hit is a lead: check its date and how far it was read.
3. **Gather by mode.** Prefer the primary source; note who published each one and when.
   - `vendor`: registry and court or regulator records, contract terms, privacy and processor terms, security advisories and incident notices, audit or certification listings from the issuer, ownership and funding changes.
   - `sales`: filings, the organisation's own announcements and job posts, leadership changes, product launches, public statements by people in their work role. Use public, professional information only; leave personal life out.
4. **Capture what you may rest on.** `delphi capture <file|url>`. A search result or a host's summary of a page is not source text. A failed or uncitable capture is not evidence. No shell? Return the addresses to your caller to capture, and say they are not captured.
5. **Read, and label the depth.** Use `delphi library read <source>` and report the state it records:
   - **full read** (`in full`): every part of the saved text.
   - **excerpt** (`in part`): some parts; name which.
   - **summary** (`abstract`, or only a snippet): a lead, never a foundation.
   - `unread` or `not known`: say so.
6. **Label each claim.** `self-claim` (the organisation about itself), `independent` (a source that did not take it from them) or `inference` (yours). "They state they are certified" stays a self-claim until the issuer's listing or report shows it, with its scope and period.
7. **Run three checks before writing the verdict.**
   - **Unchallenged premises:** what is taken for granted (same entity, same product or region, source still current, silence means no incident) that would break the conclusion if false? Test it or list it as untested.
   - **Softened verbs:** find where *says, reports, may, plans* hardened into *is, does, will*. Put the source's verb back.
   - **Reopen triggers:** every load-bearing conclusion names the event or evidence that would overturn it (a new incident, ownership change, lapsed certificate, changed terms, missed launch) and a date where one applies.
8. **Check and save.** `delphi check <file> --strict` for pointers, quotes and numbers, and `delphi check sources <file>` for the kind of source under each claim. A pass does not show that a claim is true. Save reusable results with `delphi finding save` (add `--valid-until <YYYY-MM-DD>` for prices, certificates and office holders), and list a report that is to stay with `delphi library made <path> --as research`.
9. **Before it leaves the project.** For a consequential decision, or a report for other people, get a reader who did not write it (`fresh-read`). Sharing is the operator's choice and opt-in (`D-120`): never publish or send on your own. They may hold back parts, publish by hand (`share_mode = "manual"`) or pull a project out at any time. Contract terms, security answers and prospect notes stay local unless the operator says otherwise.

## Output format
- **Frame:** mode, entity, decision, as-of date, window.
- **Bottom line:** `vendor`: proceed / proceed with conditions / hold / not enough evidence. `sales`: what matters now, and openings to test, marked as inference.
- **Claims table:** claim | `self-claim`, `independent` or `inference` | source and date | `full read`, `excerpt` or `summary` | what is not shown.
- **Recent history:** dated events, newest first.
- **Untested premises and gaps:** including sources sought and not found.
- **Reopen triggers:** one for each load-bearing conclusion.
- **Checked by:** whether anyone but the author compared it with the sources.

## When facts are missing
- Write `not found` with where you looked. Finding nothing is not evidence that nothing happened.
- A paywalled, blocked or login-only page is `not read`; do not fill it from a summary, and do not work round the block.
- If two entities could be meant, stop and ask which before combining facts.
- If a vendor decision rests on a self-claim, ask for the document (report, certificate, terms) and list it as a condition.

## Done when
- Every load-bearing claim has a label, a dated source and a read depth, and none rests on a summary alone.
- The three checks of step 7 were run, and each conclusion has a reopen trigger.
- `delphi check` was run and what it still reports is shown to the reader.
- Nothing was shared or sent without the operator's yes.
