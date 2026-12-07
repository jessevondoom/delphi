---
state: built
date: 2026-12-07
title: "A1-S6b recall queries on the fetch_request card: pages the scout remembers, searched only once the operator ticks them (§20.10 D1a)"
---

Amendment 098-A1, slice S6 part **b** (§20.10 D1a, folded in from S5; acceptance 13 and 14). It adds recall-query items to the
`fetch_request` card of S6a. The card, its index numbering, its hash and its answer are unchanged.

**What it does.**
- **Proposed by the plan call only.** A fresh run's plan call, the stage that has seen nothing but the question and the `known`
  list, may name up to 3 pages it remembers, under `"recall"`: a title and a host, never an address.
  - `LiveScout` keeps them; the runner reads them through `Scout::recall`.
  - A continuation makes no plan call, so it proposes nothing.
- **Built by the daemon.** `research_method::recall_query` builds the only query that may be sent: `"<title>" site:<host>`.
  - **Title.** Letters, digits, spaces and `. , : ; ' ( ) - & ? !` only, spaces folded, at most 120 characters.
  - **Host.** Canonicalised, then refused when it is an address, internal, a public suffix, has a port, path or `@`, or the trusted
    list's entry rules refuse it.
  - **Re-checking.** `split_recall_query` takes a query apart and rebuilds it; only an exact match is accepted.
- **Filtered.** A proposal is dropped, and logged `withheld` with purpose `recall` and no text, when any of these holds:
  - its title names something private (`Library::names_private`, which defaults to yes);
  - the identifier guard (`sendable`) changes or refuses it;
  - the send guard refuses it.

  At most `[research] recall_max` proposals are kept (default 3, 0 to 10; 0 proposes none). Nothing is sent for a proposal.
- **On the card.** The runner leaves the vetted queries, never raw titles, and the provider under `recall_proposals` in its result.
  `queue_run` removes that key before any reader sees the result, as with triage.
  - **Item shape.** After the URL items, in one list of at most 10: `{"index", "type": "query", "query", "provider"}`.
  - **Provider.** The first configured engine that can answer (it needs no key, or has one).
  - **Left off.** A host the operator rejected is not searched.
  - **Card text.** The title is now "Fetch pages or run searches the research proposed?". The summary counts the pages and the
    searches, says the list was influenced by the model and the pages, and says each item is used once.
  - **Queries alone.** A card of queries only is raised.
  - **Read back.** `decision_raised::fetch_evidence` reads a query item back only when the query rebuilds exactly and the provider is
    a provider's name. Otherwise the evidence is void.
- **Answered.** The approve splits the ticks by item type. `fetch_request::Grant { card, urls, queries }` replaces S6a's tuple, and
  `Resume` gains `granted_queries`. An unticked query is granted nothing.
- **Sent once.** `granted_query_round` runs after the granted pages and before the searches. For each ticked query:
  - **Checks first.** It rebuilds the query, runs the private filter again, then `sendable` and the send guard. A query that fails
    is withheld with no text.
  - **Egress.** It takes `ctx.egress(Search)`.
  - **One engine.** It calls `Web::search_once(provider, q)`, which sends to that one engine with no fallback. A provider that is no
    longer configured, or lacks its key, sends nothing.
  - **Recording.** The query is logged with purpose `recall` and recorded in the topic record like any query that was sent.
  - **Results.** They are read as rows, under the page cap and the step budget.

**Build choices for the operator's review.**
- **Results stay out of the observed set.** `search_once` does not remember what it returns. So a recall result is fetched only on
  a host the trusted list reaches; any other result is refused `not_fetchable` and goes on the operator's next card, as a URL to
  tick. This is stricter than the spec, which would let the approved search's results be fetched like any search's.
  - The egress test `only_the_daemons_own_search_adds_to_the_observed_set` was changed on purpose. The one provider search moved into
    `LiveWeb::run_search`, which remembers only for `provider_search`. Its two callers are pinned.
- **The filter runs twice:** at proposal time and again at send time, so a library that became private in between still stops it.
- **The provider is the first configured engine that can answer.** The card names it, and the send goes nowhere else.
- **No raw title in the record.** Only the daemon-built query reaches the result, the card and, once sent, the topic record. A
  withheld proposal leaves no text anywhere.
- **The prompt** asks for `recall` in the same JSON as the plan, so there is still exactly one plan call.

**Known limit.** `names_private` is a literal check: lower-case letters, digits and single spaces, at least 8 characters. It matches
the title against a private source's title or text, and a claim's text when the claim rests on a private source. It catches copied
text, not transformed text: a paraphrase, a translation or an abbreviation of private material passes it. The operator's tick on the
exact query, shown in full with its provider, is the real gate.

**Tests.**
- `research_method`: `a_recall_query_is_built_by_the_daemon_from_a_title_and_a_plain_host_only`,
  `the_plan_reply_may_name_recall_pages_by_title_and_host_at_most_three`.
- `research_run`:
  - `a_fresh_run_proposes_recall_queries_for_the_card_and_sends_none`: a private title is dropped and leaves no text.
  - `no_recall_query_is_proposed_at_zero_without_a_provider_or_in_a_continuation`.
  - `a_ticked_recall_query_is_sent_once_to_its_provider_and_nothing_else_is`: covers a tampered query, a private title, a provider
    that is gone, and a result off the list refused `not_fetchable`.
- `research_host`: `an_approved_recall_query_goes_once_to_its_one_engine_and_its_results_stay_unreachable`. A recording engine sees
  nothing before approval and exactly the approved query after it.
- `fetch_request`: `recall_items_follow_the_pages_in_one_list_of_at_most_ten_and_name_their_provider`.
- `decision_raised`: `a_fetch_cards_query_item_must_be_one_the_daemon_built_for_a_known_provider`.
- `service`: `spec_098_a1_s6b_recall_queries_share_the_card_and_only_the_ticked_ones_are_granted`.
- `boot`: the `recall_max` parse.
