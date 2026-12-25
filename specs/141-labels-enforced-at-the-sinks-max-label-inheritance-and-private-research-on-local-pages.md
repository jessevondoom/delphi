---
id: spec-141-labels-enforced-at-the-sinks-max-label-inheritance-and-private-research-on-local-pages
title: "141: Labels enforced at the sinks: max-label inheritance, and private research on local pages"
author: architect
timestamp: 2026-11-25T21:00:00Z
status: approved   # by the operator, 2026-11-25: "approve 139–143 as recommended, waive §1.3". The words are the operator's, as relayed by the coordinating session to the architect agent that wrote this line; the approval takes effect when the operator merges the pull request that carries it. "As recommended" settles every open decision of section 8 at its recommended value. "waive §1.3" is the operator's own waiver of the review GOVERNANCE §1.3 asks for, and it is needed: no independent review of this text exists. Council t_0003 read an earlier draft with its context cut, and its red-team seat (the one seat of a second family) gave no readable final critique; Panel t_0004 read the text whole, with a red-team seat, on one model family only, the family that wrote the spec, so it does not count as an independent review and cannot be cited in reviewed_by. The findings of both, and of the Panel's recheck, are applied (section 9).
approved_by: "operator (2026-11-25); 141-E3 approved 2026-12-25, PR #1482, at b21d082eb, with no Council (two cross-family reads recorded): \"i approve 153-A5, 106-A10 and 141-E3. merge #1476, #1477 and #1482?\""
reviewed_by: [council:t_0003]   # daemon Council of session host-e11ba3fe9035ccf9, 2026-11-25, on the earlier draft of this spec and of 142 (commits 80df2642 and 4d581338); record committed under missions/2026-11-25-knowledge-v2/councils/ with one line redacted (section 9). Every seat's context was cut short. Architect and strategist (one model family) ruled PROCEED-WITH-CHANGES; the red-team seat's Round 2 could not be parsed, so NO red-team has read this text as a whole, and the verdict was escalated to the operator with four P0 findings. The changes are applied here; nobody has reviewed the amended text. GOVERNANCE §1.3 is met only by the operator's own waiver in the approval words or by a witnessed Panel with a red-team seat.
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: internal_generated
confidence: medium   # code anchors read on 2026-11-25 at origin/main 52bdd3b8 (0.6.7). Nothing was run. The operator's rulings are written from the coordinating session's relay of them, not from the operator's typed words.
source_mission: 2026-11-25-knowledge-v2
tags: [spec, labels, handling, private, egress, sinks, pages, export, bundle, authority]
---

# Spec 141: Labels enforced at the sinks

> **Status: approved by the operator, 2026-11-25:** "approve 139–143 as recommended, waive §1.3" (see the frontmatter for what those words settle and for the limits of the reviews behind them). One of five specs from the knowledge audit of 2026-11-25 (139 to 143). Nothing is built yet.
> **Build order (confirmed by the operator, 2026-11-25; steps 2 and 4 and the late group were added after Panel `t_0004` and confirmed with the approval of that day):** (1) the single-turn harness bridge (`specs/143`), with the seed slices of `specs/139` (A, B, D, E) alongside; (2) the retrieval baseline, slices A, B and D of `specs/140`, run before the index changes; (3) the source text cache (`specs/142`: A, E, the cache cap, B, C, G); (4) a bounded backfill of the existing pointer sources, started by the operator (142 §2.7); (5) the writer slices of 139 (C, F); (6) the rest of 140; (7) label enforcement (`specs/141`); (8) kept late, and not before half of the last ten written pages pass validation: 139 G and H, 140 H, the rest of 142's cache slice and 142 F; then the one knowledge record and the later steps, which have no spec yet. This spec is seventh. Because the only claims on the operator's workspace are on private records (step 0), private research reaches pages late; the operator decided not to pull this spec forward (`specs/139` OD-6).
> **Designs** the deferred slice S4 of [`specs/121`](121-data-sensitivity-private-internal-and-confidential.md) §10 (exit channels) and builds the page part of its §8. **Amends:** [`specs/098`](098-where-agents-run-host-first-locus-and-the-inside-exceptions.md) §7.2 (the foreign-family clause), [`specs/117`](117-the-encyclopedia-in-the-desktop-app-topic-pages-navigation-and-a-view-of-agent-memory.md) §2 (what a topic page may carry), [`specs/112`](112-one-research-record-a-single-runner-topics-that-persist-and-claims-that-reach-the-library.md) §3 (private research in the index), 121 §5 item 1, §6 item 8, §9 item 2 and §16 question 3. **Builds on:** [`specs/055`](055-the-central-library-sources-claims-and-pages.md) §10.1 and 098 §12 item 16 (the one egress check), [`specs/103`](103-the-private-read-mark-closing-the-four-unaudited-egress-channels.md) §4 (the private-read mark, unchanged), [`specs/119`](119-research-readiness-setup-private-text-for-retrieval-health-checks-and-a-live-proof.md) §15 (queries under the mark).
> **Not legal advice.** Where an employer's policy or a licence bears on what may leave, that is a question for counsel. This spec states a mechanism and the operator's rulings.

---

## 1. Scope and objectives

**The operator's rulings, 2026-11-25.** Rulings 1, 2, 5 and 6 quote the operator's words of that day as typed, with the employer's name replaced by `[employer]` because this repository is public. Rulings 3, 4, 7 and 8 are as relayed by the coordinating session. They narrow the two P0 findings an earlier Council escalated.

1. "Any model access on a [employer] machine is operating on a [employer] license… assume that any model usage on a corporate machine is governed by the operator who is acting appropriately." So sending private material to any configured model, a Council seat of another family and a writer model included, **is not a leak to guard against**.
2. "web searches should also be considered safe… no research gathering should be considered risky."
3. So the guards apply **only to sinks that leave the operator's control**: export or publication of pages and bundles, the app, relay and sharing paths, and anything written to a public repository or sent to an outside person. Model dispatch and web search stay unblocked.
4. Private and internal research appears on local pages **once the guards pass their tests**. A page's label is the maximum of the labels of what it cites, computed by the daemon and never declared by the writer.
5. **Model access.** "yes private research can go to model routes. models should have access to all of the knowledge base when operating as delphi agents." On this workspace `private_to_models` is `all`.
6. **Council seats.** "third party models are restricted from company accounts, and most of the research was gathered by models in the first place so witholding from models is security theater at best. allow it." That includes seats of other model families; 121 §6 item 8 is lifted. Labels therefore guard only the sinks that leave the operator's control, and every model-side and seat-side filter is removed from this design.
7. **`personal` items (decision 3)** appear on local topic pages without the ask of 121 §5.
8. **Web queries (decision 4)** get an advisory `planned_with` notice and are never refused (§2.5).

| # | Observation (origin/main 52bdd3b8) | Where |
| :-- | :-- | :-- |
| O1 | One deny-by-default check guards every exit, with a registry and a test that fails when a path does not call it. It reads **one bit**: is this source library-private. | `egress.rs:12-17`, `:84-100`, `:186`; `library.rs:203-216` |
| O2 | The three handling traits of 121 are assigned and carried to derived records (slice S1, built). Nothing at an exit reads them: 121 §10 is deferred, and its §8 (labels on output) is not built. | `handling.rs:553`, `:999-1011`; tracker `121/S1-left.md` |
| O3 | A topic page is built at the external scope, so no private record reaches it; a private research record makes no topic and is not in the index; an `internal` hit is not gathered. | `library_topics.rs:44`, `:449`, `:580-584`; `research_index.rs:64-66`; `topic_gather.rs:77` |
| O4 | A library-private entry never goes to a foreign-family seat, whatever the setting; on the host's own family the setting decides, and its default in code is `deny` although 098 §7.2 says `allow`. | `egress.rs:21-29`; `config.rs:1146` |
| O5 | A page has no label of its own. The app writes a page to a file and prints it with no check. | `library_topics.rs:707`; `app/src-tauri/src/lib.rs:154`, `:165` |
| O6 | Two paths can carry text out and are not in the registry: the vectors written by `delphi kb seed-export`, and `delphi kb serve --allow-remote`. | `kb.rs:3390`; `kbserve.rs:623` |

Objective: every source, chunk, record and page carries a label the daemon computes; a thing made from other things carries the maximum of theirs; each sink that leaves the operator's control checks the label in one place, with a test for each sink; and when those tests pass, private and internal research may appear on local pages.

### 1.1 Non-goals

- **No block on model dispatch or on web search** (rulings 1 and 2). §2.5 adds a notice, never a refusal.
- **No change to the private-read mark** of 103: what sets it, what it holds. Rule (b) of the audit is kept.
- **No change to taint.** A label is not a `source_type`, counts for no promotion and unlocks no tool (121 §2 item 4, `handling_tests.rs:245`).
- **No model-side or seat-side filter.** This spec adds none and removes the one that exists (§2.4 item 2). It builds neither the reader grant for confidential (121 §6, slice S3) nor the placeholder-and-ask (121 §5, slice S2); whether those are still wanted after rulings 5 and 6 is OD-7.
- **No enforcement inside a host's own tools** (121 §9 item 1). §2.4 item 6 gives the host a check it can run.
- **No access control between people.**

### 1.2 Simpler alternative considered

- **Alternative:** keep the one bit. Mark every page that used a private record `private: true` and let today's `egress::check` refuse it.
- **Why rejected:** one bit cannot say "internal: may go to a colleague, labelled" against "private: never", so it would either refuse everything internal or let everything through. It also cannot express licence-held text, which may leave as short quotations and not whole (rule (a)). And the traits of 121 already exist as a set; a second, coarser flag beside them would be a fifth meaning of "private" (121 §1, E-1).

### 1.3 Options considered

| Option | Method | What it is | How it would be tested |
| :-- | :-- | :-- | :-- |
| A | conventional | one computed label type; the existing egress check takes it; each sink has a policy row and a test | for every sink and every mark, a labelled fixture is sent through the sink's real entry point and the outcome is compared with the row |
| B | constraint removed: "private material may be read anywhere inside" | filter at retrieval: an agent, a seat or a writer never receives a labelled passage unless its route is local | a foreign seat's prompt holds no labelled passage. This is what the Council asked for and what rulings 1 and 3 decline |
| C | inversion: label the destinations, not the data | each sink declares the highest label it accepts; data flows anywhere below it | the same matrix as A, read by column |

Chosen: **A**. B is ruled out by the operator. C is A's table turned on its side and needs an order between marks, which 121 §2 item 3 denies. Flagged by the guard (a new layer of abstraction with no test of its own): none; `Label` is tested by the matrix of AC-4.

## 2. Design

### 2.1 The label

1. A **label** is a set of marks. Five marks exist:

| Mark | Shown as | Set by (already built unless said) |
| :-- | :-- | :-- |
| `personal` | private | 121 §3 (`handling.rs`) |
| `internal` | internal | 121 §3 |
| `confidential` | confidential | 121 §3 |
| `library_private` | private (library) | a source's `private: true` or licence `private` (`library.rs:203`); a research record's `private` (`research_record.rs:336`, `:583`); a claim that rests on such a source (`library_claims.rs:1391`) |
| `text_held` | text kept for local reading | a source whose whole text is kept though no licence allows copying it (`kept_privately` today, `library.rs:809`; `specs/142` §2.5) |

2. **Maximum means union.** The marks are not a ladder (121 §2 item 3), so the least label that is at least as strict as each input is the union of the inputs. `Label::join` is that union. An empty label is unlabelled.
3. **Computed, never declared.** `Label` values are made only by the daemon, from its own records: the handling record (`handling.rs:316`), the source's `meta.json`, the research record. A label written in a file's frontmatter, a tool argument, a writer's draft or a host's report is a view or a note and is never read as the label. An agent or a host may still **add** a handling trait (121 §3 item 4); nothing lowers a label but the operator (121 §3 item 3) or, for `library_private` and `text_held`, the operator's own source commands.
4. **Unreadable, missing and stale are strictest.** A record that cannot be read has every mark, at every sink (as `egress.rs:13-15` does for the one bit). So does a thing with **no label at all**: a page whose sidecar has no `label`, and an index row whose `marks` is empty because it was written before this spec. They were made before labels existed, and reading them as unlabelled would let them leave freely. And so does a thing whose label is **stale: computed from label-bearing facts that have since changed**. Staleness is not judged by dates, because a source's record is rewritten on every revisit. With each label the daemon stores a fingerprint of exactly the facts that decide it, for each item of the material: the item's handling traits, a source's `private` flag, its licence when that is `private`, its `rights`, and a research record's `private` flag. A label is stale when, and only when, that fingerprint no longer matches; a revisit, a new `last_checked`, a new version of the text or a changed citation changes none of those facts and makes nothing stale. Each stays at every mark until it is rebuilt, reindexed, or relabelled by `delphi handling relabel` (which recomputes the label of every page from its recorded material, and of every index row, without calling a model).
5. **What a label covers.** The item's text and everything derived from it by code: title, slug, anchors, excerpts, vectors, chunk headers. A sink that refuses an item sends none of them.

### 2.2 Where the label is kept

| Thing | Label | Kept in |
| :-- | :-- | :-- |
| source | its handling set, `library_private`, `text_held` | as today; no new store |
| record (claim, finding, note, research record, summary) | the join of what it used (121 §4 item 1, `handling.rs:553`) and of its sources' library marks | as today, plus the research record's `label` |
| chunk | the label of its document | a new column `marks` of `kb_documents`, written at sync from the daemon's records (`handling::item_of`, `handling.rs:146`), never from the document's frontmatter; a hit carries it |
| page | the join over **everything in its material**: every seed span, claim, source and record gathered for the build, cited or not | the sidecar's `label` (`marks`, and for each mark the ids it came from); `handling:` in the page's frontmatter as a view; the visible line of 121 §8 items 3 and 4 at the top |

A page's label is taken from its material and not only from its markers, because a writer can restate an uncited record (121 §9 item 3). Material contains everything cited: a marker that names something outside it already fails the page check. The label is recomputed at each build (121 §8 item 6) and when a trait of a material item changes (the page is then due).

**Read at the sink, not from the page.** A sink never trusts the label stored with a page. It recomputes the label from the material the sidecar lists, against the daemon's records as they are at that moment, and uses the stricter of the two. A page whose sidecar lists no material is unreadable (§2.1 item 4).

### 2.3 One check

1. `egress::check_label(label, sink) -> Decision`, beside `egress::check` (`egress.rs:12`), with `Decision` one of `Send`, `Quotations` (the whole text is refused; quotations of at most 300 characters per citation pass), `SendLabelled` (the output carries the visible line and the operator confirms the send) or `Refuse(reason)`. `egress::check` stays and is implemented by it.
   **A label with several marks takes the strictest decision.** Each mark gives its own decision from the sink's row; the label's decision is the strictest of them, in the order `Refuse` > `SendLabelled` > `Quotations` > `Send`. So a page that is `internal` and `text_held` at the page-export sink is sent labelled, after the operator confirms, **and** under the quotation bound; one that is also `personal` is refused. A stricter decision never drops a weaker one's condition: `SendLabelled` on a label that holds a `Quotations` mark still applies the 300-character bound.
2. The registry `PATHS` (`egress.rs:84`) becomes the table of §2.4: each sink, the file that sends, and its policy for each mark. The enumeration test (`egress.rs:186`) requires each wired sender to call `check_label` with its own sink.
3. A refusal names the marks and the items they came from to the operator, and names no text.

### 2.4 The sinks and their policy

Only sinks that leave the operator's control (ruling 3). `R` refuse; `L` send labelled, after the operator confirms; `S` send; `Q` what the one held-text predicate of 142 §2.5 item 4 allows, `body_may_leave(source, output)`: no run of more than 300 characters of the source, and no more of it in all than the aggregate cap for one output. The `Q` column is that function and nothing else.

| Sink | Sender | `library_private` | `personal` | `confidential` | `internal` | `text_held` |
| :-- | :-- | :-: | :-: | :-: | :-: | :-: |
| a page or document written out or printed: the app's export and print, `delphi pages` output to a file | `service.rs` (`pages_get` gives `label` and `may_export`), `app/src-tauri/src/lib.rs:154`, `:165` | R | R | R | L | Q |
| a bundle: sources copied in, distill, package, publish, export | `library_export.rs:41`, `delphi-bundle` | R | R | R | L | Q |
| a bibliography export | `library_bib.rs:67` | R | R | R | L | S for the citation only (item 7) |
| a document or a deck written out (095; 121 §8 is not built) | the document path of 095 | R | R | R | L | Q |
| the app copying a page or a source to the clipboard ("copy as Markdown" and the like) | the app's commands (`app/src-tauri/src/lib.rs:251`) | R | R | R | L | Q |
| a reply to an app client that is not on this machine: a paired key used from another device, or any relay of the app's traffic | `service.rs` (the app scope of 120) | R | R | R | R | R |
| a Xenia publish | `service_xenia.rs:108`, `xenia_cmd.rs:380` | R | R | R | L | Q |
| vectors written out (`kb seed-export`) | `kb.rs:3390` | R | R | R | R | R |
| `kb serve` on a non-loopback address | `kbserve.rs:623` | R | R | R | R | R |
| a public repository | `worktree.rs:525` (the daemon's push) and `delphi handling check` (item 6) | R | R | R | L only to a remote on `[handling] internal_remotes`, else R | Q |
| mail, relay, connector and other outbound sends | `private_read.rs`, `connector_run.rs:160`, `harness_run.rs:508` | held by the mark, as today | the Red card names the marks (item 5) | the same | the same | Q |

1. **Not sinks under this spec:** a model prompt on any configured route (ruling 1), a web search query (ruling 2; §2.5), the operator's console, and the paired app reading the daemon on this machine (the operator's own view, 115 §11.3). The debug bundle, logs and telemetry carry no entry text and keep their proofs (`egress.rs:89-95`).
2. **No filter on the way to a model.** `check_for_seat` (`egress.rs:21-29`) no longer refuses: a labelled entry may enter the prompt of any configured route, a foreign-family seat included (rulings 5 and 6). `[library] private_to_models` gains the value **`all`**. On this workspace the value is `all` (the operator's ruling). **The shipped default is `all`, on every install, with `deny` as an option** (decided by the operator after the Council, OD-1): "no keep it as i asked — set to all by default with a deny option." `deny` and `allow` are still read, and this spec designs nothing further on that side. **It is said plainly, where an operator will see it:** `delphi init` and `delphi research setup` print one line (private and internal research is sent to every model you have configured, other model families included; set `[library] private_to_models = "deny"` to keep it from them), and `delphi handling status` prints the value in effect and the same key. Retrieval, start passages, a writer's brief and a seat's evidence are filtered by no mark.
3. `SendLabelled` at a command asks at the terminal; at the app it is a confirmation in the app; with no person to ask it is refused, never sent.
4. A labelled page handed to a sink is refused or sent **whole**: the daemon never strips the labelled parts and sends the rest, because what is left may still carry their substance.
5. **Outbound sends.** Every outbound action is already Red and waits for the operator. The card gains one line: the marks of the items the sending task was given (`handling.rs:255`), with counts. Handling traits still never set the 103 mark (121 §2 item 4); the line adds what the operator is told and removes nothing.
6. **A public repository.** One check, `delphi handling check <path>... | --staged | --range <a>..<b> [--remote <url>]`: it reads each file's label (the page's or document's sidecar and the daemon's record, never the file's own frontmatter alone), scans for a run of more than 300 characters of any `text_held` or `library_private` source (`library_private::shares_run`, `library_private.rs:66`), applies the row above and exits non-zero on a refusal. It runs in two places. **The daemon's own push** (a task finished in `merge = "pr"` mode, `worktree.rs:504-525`, after the operator's card, `finalize.rs:317-321`) runs it on the branch's range before pushing; a refusal stops the push and the card names the files and marks. An agent's own `git push` is refused by the command policy (`exec.rs:536`, and the test at `:1035`). **A host** commits and pushes with its own tools, which Delphi cannot stop (121 §9 item 1): `delphi connect` offers the check as a pre-push hook, and a hook can only refuse (GOVERNANCE §5 item 11).
7. **A citation is not a way round.** The bibliography row sends a `text_held` source's citation. The fields it sends are the closed citation list (`library_export.rs:12-14`), which has no abstract and no note. Every free-text field that is sent (the title, the container title, the attribution text, and an abstract or a note if the list ever gains one) is scanned with the same 300-character run scan against the source's held text (`library_private::shares_run`), and a field that fails is cut to the bound.
8. **The inventory comes first, and it is first done in 142.** 142 slice B, which is built before this spec, begins with this inventory, because it has to close every exit for held text; slice C here starts from that list and brings it up to date before it wires any sink: each file that can reach the network (`NETWORK_FILES`, `egress.rs:312`), each app command that hands text out of the app (`generate_handler!`, `app/src-tauri/src/lib.rs:251`), and each command that writes entry text to a path outside the home. Each is registered as a sink of this table or as carrying no entry text, with the test that proves it. **The registry test fails on any sender that is not listed**, in the daemon and in the app. Whether the app has a clipboard command, or a path that serves a client off this machine, is found by that inventory; the rows above stand either way and are tested with a fixture sender where the real one does not exist.
9. **The bundle crate is not asked to know labels.** The check runs in the engine before any call into `delphi-bundle` that copies, packages, distils or publishes: the engine computes the label of every file it is about to hand over and refuses there. A test fails when an engine file calls one of those `delphi-bundle` functions outside a function that calls `check_label` first.
10. **A host's own push is not enforced, and the hook is not hidden.** Delphi cannot stop a host that pushes with its own git (§3). `delphi connect` prints, every time, whether the pre-push hook of item 6 is installed in the project, and the one command that installs it.

### 2.5 Web queries: a notice, never a refusal

1. **Chosen: an advisory notice.** When a query is planned by a span that was given labelled items, the planned-query reply to a host (119 §13.1), the search log line and the research result carry `planned_with: [marks]`, beside today's `planned_under_mark` (`research_record.rs:548`). `delphi handling status` counts such queries. This builds 121 §9 item 2. Nothing is withheld for it.
2. **Why a notice.** The alternatives were a refusal, which ruling 2 excludes, and a card for every such query, which stops research for a question the daemon cannot answer: it knows the span was *given* a labelled item, not whether the query *contains* its substance (121 §9 item 2). A person can tell. In a host session the host runs the search with its own tools, so the notice arrives where a person or the host's own policy can act on it.
3. **An organisation's policy, noted here, not a Delphi block.** An organisation's AI policy may require a person to confirm queries containing confidential material. Delphi does not enforce such a policy and does not claim to satisfy one. The notice gives the person, or a host that carries such a policy in its own instructions, the fact they need: this query was planned with private, internal or confidential material in view.
4. What already limits a query is unchanged: the cleaning of 066, and the identifier guard for the words the operator configured (`query_guard.rs`, 119 §2 item 7), which still withholds a query that names one.

### 2.6 The lift: private and internal research on local pages

Built last, in its own slice, after the sink tests of §6 pass on main.

1. A private research record makes a topic (`library_topics.rs:449`) and its claims join the page's material (`:580-584`).
2. Topic pages are built at the internal scope (`SCOPE`, `library_topics.rs:44`). A seed (139 §2.1 item 4) takes spans from private records, from hits flagged `internal`, and from ingested project research files, and the writer's prompt receives them, whatever family the writer's model is.
3. A private research record and its answer are listed in the index with their marks (`research_index.rs:64-66`), filed apart as claims on private sources are today (`research_index.rs:105-109`), so a session that is handed one is marked as today (115 §11.1).
4. **Nothing is left out for a mark.** A `confidential` item may be in a page's material like any other; the page then carries `CONFIDENTIAL` and no sink sends it. (121 §6 item 1 is not built, so no reader is filtered today either; OD-7.)
5. **`personal` on a local page (ruling 7).** 121 §5 item 1 counts a page as work output and asks for a placeholder and an ask. A topic page in the library is the operator's local view: a `personal` item appears on it, labelled, with no ask. The page can never leave (§2.4). Documents, decks and exports stay under 121 §5.
6. An operator who sets `private_to_models = "deny"` or `"allow"` gets the older behaviour for written pages on the routes that value excludes: the seed page, which no model writes, still carries private material, and `delphi kb health` says in one line that written pages are leaving it out and which key changes that.

## 3. Authority

- **What this widens.** (1) A labelled entry, library-private and confidential included, may enter the prompt of any configured model route, a foreign-family seat included. 098 §7.2 forbade that for a foreign family "whatever the setting", and 121 §6 item 8 for confidential. This is the operator's ruling (5 and 6) for this workspace; and by the operator's decision of OD-1 it is the shipped default, with `deny` as an option that setup names. (2) Private research becomes visible on local pages and in the index of the operator's own agents. Neither lets any agent do a new thing; both widen what is read and what is sent to a model provider.
- **What this narrows.** The sinks of §2.4 now refuse or ask on five marks where they read one bit; two unregistered exits (vectors, remote serve) are closed to labelled material.
- **Content cannot lower its own label.** §2.1 item 3; the test of AC-2.
- **Not enforced, said plainly.** A host that writes or pushes with its own tools (121 §9 item 1); a paraphrase a model writes into an unlabelled reply (121 §9 item 3); software running as the operator (121 §9 item 6). A model on a configured route that misuses what it was sent is the operator's accepted risk under ruling 1.
- **The Council's findings.** P0 "leak paths before sink enforcement": this spec is that enforcement, and the lift waits for its tests. P0 "foreign-host exfiltration by handoff" and P1 "foreign seats and cloud writers": answered by ruling 1, recorded in §1. P1 "metadata and embedding side channels": §2.1 item 5 and the vector and serve rows; inside the machine they are not sinks.

## 4. Slices

| Slice | Content | Criteria | Files | Hours | Depends on |
| :-- | :-- | :-- | :-- | --: | :-- |
| S0 | this spec; the operator's answers to §8; a Council or Panel with a red-team seat | (the spec) | this file | 2-3 | none |
| A | `Label`: the type, the join, of a source, a record, a chunk (`marks` column, the hit) and a page (sidecar, frontmatter view, the visible line); the decision order for several marks; missing and stale labels read as every mark; `delphi handling relabel` | AC-1, AC-2, AC-3, AC-14, AC-19, AC-21 | `label.rs` (new), `handling.rs`, `kb.rs`, `library_topics.rs`, the `handling` command | 10-12 | S0 |
| B | `check_label`, the sink table in the registry; bundle, bibliography and Xenia wired | AC-4, AC-5 | `egress.rs`, `library_export.rs`, `library_bib.rs`, `service_xenia.rs`, `delphi-bundle` | 6-8 | A |
| C | **the inventory of senders first** (§2.4 item 8), then: `may_export` in the page reply, the app's export, print and copy, a document or deck written out, a reply to a client off this machine, `kb seed-export`, remote `kb serve`; the registry test in the daemon and in the app | AC-6, AC-7, AC-15, AC-16 | `service.rs`, `egress.rs`, `app/src-tauri/src/lib.rs`, `kb.rs`, `kbserve.rs`, the document path | 8-10 | B |
| D | `delphi handling check` and the hook; the marks line on outbound cards | AC-8, AC-9 | the `handling` command, `worktree.rs`, `finalize.rs`, `private_read.rs`, `harness_run.rs` | 6-7 | B |
| E | the query notice: `planned_with`, the log line, the status count | AC-10 | `research_run.rs`, `search_log.rs`, `research_record.rs` | 3-4 | A |
| F | the lift of §2.6; `private_to_models = "all"`, which is the shipped default; the lines in setup and in `handling status`; `check_for_seat` no longer refuses; the health line | AC-11, AC-12, AC-13 | `library_topics.rs`, `topic_gather.rs`, `research_index.rs`, `egress.rs`, `config.rs` | 4-5 | B, C, D green on main; 139 A and B |
| | **Total** | | | **39-49** | |

F is refused by its own test (AC-13) while any sink row has no passing test.

**Live and manual steps are dated.** A criterion that is proved by a run on the operator's workspace, or by a person reading something, counts as met only when the slice's tracker file holds a dated entry that says what was run and what was seen.

## 5. Acceptance criteria

1. **AC-1:** the join of two labels is their union; the label of a claim anchored to a library-private source and written from a `personal` email holds both marks; an unreadable record has every mark.
2. **AC-2:** a page whose draft, frontmatter or closing comment declares a label, or declares none, is stored with the label computed from its material; a tool argument naming a lower label changes nothing; an agent's call cannot remove a mark.
3. **AC-3:** a page built from one internal and one library-private record carries both marks in its sidecar with the ids they came from, `handling:` in its frontmatter, and the headline line; when the internal trait is cleared by the operator the page is due and its next build drops the mark.
4. **AC-4:** for every row and column of §2.4, a fixture with that one mark sent through the sink's real entry point yields the decision in the table.
5. **AC-5:** a bundle package that includes a page with `text_held` material carries no run of more than 300 characters of that source's text; a refusal message names marks and item ids and no passage.
6. **AC-6:** the app's export and print of a `personal` or `library_private` page are refused with the marks shown; of an `internal` page they ask once and the file begins with the visible line; of an unlabelled page nothing changes.
7. **AC-7:** `kb seed-export` writes no vector of a labelled chunk and says how many were left out; `kb serve --allow-remote` returns no labelled document; on loopback its results are unchanged.
8. **AC-8:** `delphi handling check --staged` exits non-zero for a staged file that is a labelled page (and the daemon's push of a branch that holds one is stopped, with the file named on the card), and for an unlabelled file that holds 301 characters of a `text_held` source; it passes an `internal` file only with `--remote` on the configured list.
9. **AC-9:** the Red card of an outbound send by a task that was given two `personal` items shows `private (2)`; the same task's private-read mark is unchanged by it.
10. **AC-10:** a query planned by a span that was given a `confidential` item is sent as it would have been, and the reply, the search log and the result carry `planned_with: ["confidential", "internal"]`; no query is withheld for a mark.
11. **AC-11:** after the lift, a private research record has a topic and a seed page labelled `library_private`; with `all` a foreign-family writer's prompt and a foreign-family Council seat's evidence hold its text; with `deny` set, the writer's prompt holds none of it and the seed page still does.
12. **AC-12:** a `confidential` item gathered for a page is in the writer's prompt and on the page, the page's headline is `CONFIDENTIAL (internal)`, and every sink of §2.4 refuses the page.
13. **AC-13:** the lift's guard test fails when any sink of §2.4 lacks its named test or when that test is ignored.
14. **AC-14:** for every combination of the five marks at every sink, the decision is the strictest of the single-mark decisions, in the order refuse, send labelled, quotations, send; an `internal` and `text_held` page at the export sink is sent labelled and holds no run over 300 characters.
15. **AC-15:** a sender added to the daemon or a command added to the app that is not in the registry fails the registry test; each of the three added rows (document or deck, clipboard, a client off this machine) follows its row with a fixture sender.
16. **AC-16:** a bibliography export for a `text_held` source whose title holds 400 characters of the source's text sends at most 300 of them, and sends no abstract and no note.
17. **AC-17:** a bundle package of a labelled page is refused in the engine before any `delphi-bundle` function runs; `delphi connect` prints whether the pre-push hook is installed and how to install it.
18. **AC-18:** a fresh install with no `[library]` table behaves as `private_to_models = "all"`; `delphi init`, `delphi research setup` and `delphi handling status` each print the line that says so and names `deny`; with `deny` set, no library-private entry enters any model prompt and the status line says `deny`.
19. **AC-19:** a page built before this spec (no `label` in its sidecar) and an index row with no `marks` are refused by every sink as if they carried every mark; a page labelled `internal` whose material gained a `personal` trait afterwards is refused at the export sink although its stored label says `internal`; after `delphi handling relabel` each has its true label and is sent or refused by its row. The sink's decision is computed from the daemon's records at the time of the send, never read from the page alone.
20. **AC-20:** wherever a row says `Q`, the decision is `body_may_leave`'s: an output with ten quotations of 290 characters from one held source is refused, as 142 AC-27 has it.
21. **AC-21:** revisiting a source, capturing a new version of its text and editing its citation leave every page that used it with its label and not stale; adding a handling trait to it, flagging it private or changing its `rights` makes those pages stale at once.

## 6. Verification plan

| Criterion | How it is verified |
| :-- | :-- |
| AC-1 to AC-3 | unit tests in `label.rs`; library tests with a scripted writer that declares a false label |
| AC-4, AC-14 | the matrix test below, one named test per sink, over single marks and over every combination |
| AC-5 | a bundle test that scans the archive (the scan of 119 AC-4, extended) |
| AC-6 | daemon tests for `may_export`; the app's own tests for export and print |
| AC-7 | CLI tests on a fixture index |
| AC-8 | CLI tests on a temporary repository |
| AC-9, AC-10 | daemon tests; the separation test of 121 (`handling_tests.rs:245`) unchanged and still passing |
| AC-11 to AC-13 | engine tests with pools of one and two families |
| AC-15 | the registry test, with a planted sender and a planted app command |
| AC-16, AC-17 | export and bundle tests; a CLI golden test for `delphi connect` |
| AC-18 | a config test for the default; CLI golden tests for the three commands |
| AC-19 | sink tests with a fixture page from before labels and a page with a stale label; a CLI test for `relabel` |
| AC-20 | the sink matrix, with the fixture of 142 AC-27 |
| AC-21 | label tests over a revisit, a new version, a citation edit and each label-bearing change |

**Fitness functions: one per sink** (owner `red-team`; built by `builder`; all to be written unless said):

| Sink | Test that fails when the sink stops checking |
| :-- | :-- |
| page export and print | `egress::tests::sink_page_export_follows_its_row` and the app test `export_refuses_a_private_page` |
| bundle | `egress::tests::sink_bundle_follows_its_row` |
| bibliography | `egress::tests::sink_bibliography_follows_its_row` |
| Xenia | `egress::tests::sink_xenia_follows_its_row` |
| vectors | `egress::tests::sink_seed_export_writes_no_labelled_vector` |
| remote serve | `egress::tests::sink_remote_serve_returns_no_labelled_document` |
| public repository | `egress::tests::sink_repository_check_follows_its_row` |
| outbound | `egress::tests::sink_outbound_card_names_the_marks`; the mark's own tests (`private_read.rs`), exists (read) |

| Invariant | Check that would fail | State |
| :-- | :-- | :-- |
| every sender is registered and calls the check | `egress::tests::every_registered_egress_path_calls_the_one_check` (`egress.rs:186`), extended to `check_label`; `NETWORK_FILES` (`egress.rs:312`) | exists (read), to be extended |
| a label is computed, never declared | `label::tests::no_writer_tool_or_frontmatter_lowers_a_label` | to be written |
| a label decides no trust | `handling_tests::no_trust_decision_reads_handling` (`handling_tests.rs:245`), extended to `label.rs` | exists (read), to be extended |
| the lift waits for the sinks | `label::tests::the_lift_requires_every_sink_test` (AC-13) | to be written |
| several marks take the strictest decision | `egress::tests::every_combination_of_marks_takes_the_strictest_decision` (AC-14) | to be written |
| no sender is unlisted | `egress::tests::every_sender_is_a_registered_sink_or_proved_to_carry_no_entry_text`, and the app's `every_command_that_hands_text_out_is_registered` (AC-15) | to be written |
| the default that sends private research to models is never silent | `handling_cmd::tests::setup_and_status_say_what_private_to_models_is` (AC-18) | to be written |
| a missing or stale label is never read as unlabelled | `label::tests::no_label_and_a_stale_label_are_every_mark` (AC-19) | to be written |
| a sink computes the label, it does not trust the stored one | `egress::tests::every_sink_recomputes_the_label_from_the_records` (AC-19) | to be written |
| the `Q` column is the one predicate | `egress::tests::q_is_body_may_leave` (AC-20) | to be written |
| the bundle crate is reached only after the check | `egress::tests::no_engine_file_calls_a_bundle_writer_before_check_label` (AC-17) | to be written |
| a citation carries no body text | `library_bib::tests::no_exported_field_holds_a_run_of_held_text` (AC-16) | to be written |
| model dispatch and web search are not blocked by a mark | `label::tests::no_mark_withholds_a_query_or_a_prompt_under_all` | to be written |

### 6.1 Premortem (three months after release): how this most likely fails

| # | Cause, as it happened | Likely | Damage | Early sign | Response in this spec |
| :-- | :-- | :-- | :-- | :-- | :-- |
| 1 | A sink nobody listed carried a labelled page out: a new export command, or a document tool that embedded a page. The registry only knows the senders it was told about. | medium | high | a file outside the home that holds a page's visible line | the registry test fails for a network sender that is not listed (`egress.rs:312`); writing a page's text to a path outside the home goes through `may_export` (slice C); AC-13 |
| 2 | Everything became labelled: one private record in a broad topic made the whole page private, so no page could be exported and the operator stopped trusting labels. | high | medium | the share of pages with a refusing mark in `delphi kb health` | the sidecar says which items gave each mark, so the operator can clear or remove one; whole-page refusal is kept on purpose (§2.4 item 4); OD-5 |
| 3 | With no filter before a model, a confidential document the operator had forgotten was in the workspace went into a foreign-family seat's prompt during a Council on something else. | medium | medium to high, by what the document was | a seat receipt for a foreign family in a mission whose given list holds a `confidential` item | accepted by rulings 5 and 6, and said in §3; `delphi handling status` counts labelled items by mark so the operator can see what the knowledge base holds; OD-7 keeps the question of a confidential grant open |
| 4 | A host pushed a labelled file to a public repository with its own git. | medium | high | a commit that holds a visible line | stated limit (§3); the hook is offered at `delphi connect`; the visible line makes it findable afterwards |
| 5 | The notice was noise: every query in a workspace full of internal notes carried `planned_with`, and nobody read it. | high | low | the count in `handling status` equals the count of all queries | accepted: the notice is cheap; if it proves useless it is removed by amendment |
| 6 | The label was computed from stale records: a trait cleared by the operator still refused an export a day later. | medium | low | an export refused for a mark `handling status` no longer shows | the label is recomputed at the sink from the daemon's records, not read from the sidecar, when the sidecar is older than the handling record |

Not acted on: 4 beyond the hook (enforcing inside a host's tools is outside what Delphi can do), 5.

## 7. What is not verified

- **Rulings 3, 4, 7 and 8 are relayed**, not quoted; rulings 1, 2, 5 and 6 quote the operator. The operator confirms §1 by approving this spec.
- That the app has a clipboard command, or that any path serves an app client off this machine. Slice C's inventory finds out (§2.4 item 8).
- That every path that can write a page's text outside the home is found. Slice C begins by listing them; the list goes into the registry.
- That the handling "given" list is fine enough for the outbound card: it is kept per mission and role, not per span (tracker `121/S1-left.md`), so the card may name marks the sending span never saw.
- That every engine call into `delphi-bundle` that writes can be found by a text test. The check is committed to the engine side (§2.4 item 9); the test's list of bundle functions is made in slice B.
- That whole-page refusal leaves enough pages exportable to be useful.
- Whether a notice meets an organisation's policy of the kind §2.5 item 3 describes. That is for the organisation and counsel to judge.

## 8. Decisions for the operator

| OD | Question | Recommendation | Reversible? (operator decides) | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-1 | The shipped default of `private_to_models` | **Decided (operator, 2026-11-25, after Council `t_0003`): `all` on every install, with a `deny` option.** "no keep it as i asked — set to all by default with a deny option." Setup and `handling status` say so plainly (§2.4 item 2). The Council had split (§9) | decided | none |
| OD-2 | Web queries planned with labelled material in view | **Decided (operator, 2026-11-25, as relayed): an advisory `planned_with` notice, never a refusal**, as §2.5 | decided | none |
| OD-3 | Does the model-route ruling lift 121 §6 item 8? | **Decided (operator, 2026-11-25, as relayed): yes**, seats of other families included | decided | none |
| OD-4 | May a `personal` item appear on a local topic page without the ask of 121 §5? | **Decided (operator, 2026-11-25, as relayed): yes** | decided | none |
| OD-5 | Export of a page with a refusing mark: refuse outright, or an override at a terminal? | **Decided (operator, 2026-11-25, "use your defaults"): refuse outright in the first cut.** | decided | none |
| OD-6 | Printing from the app: the same rule as export? | **Decided (operator, 2026-11-25, "use your defaults"): yes.** | decided | none |
| OD-7 | 121's unbuilt slices | **Decided (operator, 2026-11-25): withdraw S3 (the reader grant for confidential), keep S2 (the placeholder-and-ask for documents and decks).** By an amendment to 121, which this spec does not make | decided | none (121) |
| OD-8 | Does ruling 5 reach project-history records (`[history] to_models`)? | **Decided (operator, 2026-11-25): no, leave it unchanged.** | decided | none |

## 9. Review

Council `t_0003` (a daemon Council of 2026-11-25, session `host-e11ba3fe9035ccf9`) read the earlier draft of this spec (commit `80df2642`) together with 142, and ruled **PROCEED-WITH-CHANGES**. Its record is committed at `missions/2026-11-25-knowledge-v2/councils/003-review-draft-specs-141-labels-enforced-a.md`.

**What the record is, said plainly.** Every seat's context was cut short, so no seat read both specs whole. Architect and strategist sat on one model family; both recommended PROCEED-WITH-CHANGES, and the strategist did not concur in Round 2. The red-team seat, on another family, gave a Round 1 stance; its Round 2 could not be parsed. **No red-team has read this text as a whole.** The daemon escalated the verdict to the operator with four P0 findings unresolved. Nobody has reviewed the amended text. Approval therefore needs either the operator's own waiver of GOVERNANCE §1.3, quoted in the status line, or a witnessed Panel with a red-team seat on the amended text. The committed copy has **one line redacted** (the operator's project names, which the daemon prints into every Council's question), because this repository is public.

| Finding (on this spec) | Severity | Response |
| :-- | :-- | :-- |
| the sink list lacks the app's clipboard, document and deck export, and relay and pairing paths; enumerate first; the registry test must fail on an unlisted sender | P0 | §2.4: three rows; item 8; slice C; AC-15 |
| no rule for a label with several marks | P1 | §2.3 item 1; AC-14 |
| `delphi-bundle` may not see labels | P1 | §2.4 item 9: the check is in the engine, before the bundle crate; AC-17 |
| the bibliography row passes `text_held` | P2 | §2.4 item 7; AC-16 |
| a host's own push cannot be enforced | P2 | kept as a stated limit (§3); §2.4 item 10; AC-17 |
| the shipped default of `private_to_models` | P1 | left open in the amended draft with both positions; decided by the operator afterwards (OD-1) |
| `reviewed_by` empty; the rulings relayed, not quoted | P0, P1 | `reviewed_by` filled, with its limits; four rulings quoted |

**The Council's recommendations on open decisions, for the operator to confirm:** OD-7, withdraw 121 S3 and keep S2. OD-8, leave `[history] to_models` unchanged. `specs/139` OD-6, do not pull this spec's guard forward. On OD-1 the seats split. The record's structured findings give the architect as keeping `deny` shipped; its verdict paragraph says the architect and the strategist would ship `all` and the red-team would keep `deny`. This text takes the structured findings and the coordinating session's account (architect and red-team for `deny`, strategist for `all`) and does not choose.

**Not adopted:** nothing on this spec was rejected.

### 9.1 Panel `t_0004`

Panel `t_0004` (a witnessed host Panel of 2026-11-25, session `host-e11ba3fe9035ccf9`; architect, red-team and strategist seats, a blind Round 1, all three parsed in both rounds) read specs 139 to 143 and ruled **B: apply the fixes, then approve**. Its record is committed at `missions/2026-11-25-knowledge-v2/councils/004-witnessed-red-team-review-of-draft-specs.md`, with one line redacted (the operator's project names), because this repository is public.

**It is not cited in `reviewed_by`, and it does not count as an independent review.** The record says so itself (`counts_as_independent_review: false`, `not_independent_because: single family`): every seat ran on one model family, which is also the family that wrote these specs, and `delphi lint` refuses a citation of such a Panel. The red-team seat did read the texts whole this time, and every P0 and P1 it and the other seats raised is applied below. What GOVERNANCE §1.3 still needs is a review by a second model family, or the operator's own waiver in the approval words. Nobody has re-read the amended text.

| Finding (on this spec) | Severity | Response |
| :-- | :-- | :-- |
| pages and index rows made before labels exist read as unlabelled and export freely | P1 | §2.1 item 4: no label is every mark until rebuilt or relabelled; `delphi handling relabel`; AC-19 |
| the sink trusts a stored page label that can be stale-low | P1 | §2.2: the label is recomputed at the sink from the daemon's records; AC-19 |
| the 300-character bound in the `Q` column is per run | P1 | the `Q` column is `body_may_leave` of 142, with its aggregate cap; AC-20 |
| run the sender inventory at the start of 142 slice B | P1 | §2.4 item 8 |
| "older than a source record" made a page every-mark on every revisit | P2, `t_0004` red-team recheck | §2.1 item 4: staleness is a fingerprint of the label-bearing facts only; AC-21 |
| live and manual criteria need dated tracker entries | P2 | §4 |

**Not adopted:** nothing on this spec was rejected.

## 10. Erratum 141-E1 (approved 2026-12-21, revision 1e): a topic's title and slug keep their origin's label

**Status: approved, revision 1e, at `53ada7aaa`.** `approved_by: operator (2026-12-21)  # PR #1407, with the Council waiver, "i approve erratum 141-E1 at 53ada7aaa with the Council waiver, and please merge 1407 when ready."`. Revision 1e answers red-team reads t_0115, t_0117, t_0119, t_0121 and t_0123: one-snapshot capture and one versioned source read; copies bind to an origin record that a rebuild never overwrites; new marks are stored by an atomic union under the topic lock, relabel needs matching fingerprints; replay reclassifies the payload, the origin label can gain marks, copies are bound to their origin). This erratum was found while building slice F (#1405). Five red-team rounds there reopened the same leaks under `private_to_models = "deny"`; the findings are in Copilot's read of #1405 at `fefe77e81` (agent `3d8e5cae-64c8-4c27-b317-f1804b00cfea`). The cause is a gap in this spec. §2.2 recomputes a page's label from its *current* material at each build, and §2.1 item 5 says the label covers the title and slug. Nothing keeps a topic's *origin* attached to the title and slug it gave the topic. So a rebuild whose material no longer holds the private record (under `deny`, or after the record is dropped) gives a title that still states the private question an unmarked label. That title then reaches a writer's brief, an export or a replay log as if it were public. This erratum adds one rule, and the places that must read it.

1. **Origin label.** When a topic is made (§2.6 item 1, `library_topics.rs:449`), the daemon records its **origin**: the ids of every item the topic's title, slug and question were derived from (a research record, a seed span, a claim; when several supplied them, all of them), and the **origin label**, the join of those items' labels with their fingerprint (§2.1 item 4). It is kept in the daemon's own topic record, never read from a page's frontmatter (§2.1 item 3).
2. **Sticky, and it can only gain marks by itself.** Wherever the origin label is read, the daemon uses the join of the stored origin label and the label recomputed now from the origin items' current records. Any mark seen this way that the stored label lacks is **written back** to the stored origin label before the use goes on. The write-back is an atomic union into the stored label of the current origin record (it adds marks and never replaces the stored set), done under the same per-topic lock as relabel and rebuild, so two concurrent uses that see different new marks both keep theirs. So a mark added to an origin item later (public to private) takes effect at once and stays, and a rebuild, new evidence, a source edit, a later clean read or a change of `private_to_models` never removes one. An origin item that cannot be read, has been replaced, or whose fingerprint no longer matches the stored one gives every mark, and that is written back too.
   **Lowering.** The stored origin label is lowered only by `delphi handling relabel` after the operator lowers a mark of an origin item itself (§2.1 item 3), and only when every origin item's current fingerprint equals the stored one, so that the item lowered is the item the title came from. If any fingerprint differs (the item was replaced), relabel does not lower it. The title then stays at every mark until the topic is rebuilt from a new origin, which gives it a new title, slug and origin record from the new items.
3. **Bound to every copy, by origin record.** Each origin record has its own id. A rebuild from a new origin writes a **new** origin record and keeps the old one; no origin record is ever overwritten with a different origin. Anything that carries a topic's title, slug or question away from the topic record (a writer's brief, a queued export, a replay log entry, an index row) carries the **origin record id** it was made under, not only the topic id. A producer captures the title, slug, question and origin record id together, under the topic lock, from one snapshot of the topic record, never from two reads. Where it is used, the origin label is resolved from that record as in item 2, and fingerprint check, label resolution and any write-back for one use happen under the topic lock against that same record. An origin item's fingerprint and label are taken from one versioned read of its record. If the item's version changes during the use, the use fails closed (every mark) and is retried from the start. So an old copy always resolves to the origin it came from, whatever was rebuilt meanwhile. A copy with no origin record id, an unknown one, or a fingerprint that no longer matches gives every mark.
4. **Joined everywhere the title or slug goes.** The label of a page, and of anything that carries its title, slug or question, is the join of its material's label (§2.2) **and** its topic's origin label. That covers:
   - the page's sidecar `label`, and the sink check of §2.2 ("read at the sink"), which recomputes both parts;
   - the classification of a **model-facing brief** (a writer's brief, a fallback outline's lead, a seat's evidence), where under `deny` or `allow` a title, slug, question or lead that carries a mark those values exclude is replaced by a neutral placeholder in what the model receives and kept unchanged in the local seed and page;
   - the **replay log** of failed drafts: the replay gate never trusts the entry's stored `private_brief` bit. Before any validator call, it classifies the exact logged payload again, using the payload's own labels and its topic's origin label resolved as in item 3, under the `private_to_models` value in effect now. Under `deny`, an entry with missing, invalid or stale provenance (a legacy entry written before this erratum included) is rejected. The writer still logs the bit, as a view only.
5. **What does not change.** Under the default `all`, nothing new is withheld from a model (§2.4 item 2). The origin label only adds marks to labels that §2.4's sinks already read; it removes no mark and adds no prompt to the operator.

### 10.1 Acceptance criteria (slice F carries them)

- **AC-141-E1-1** (`title_origin_survives_rebuild`): a topic made from a private research record keeps `library_private` on its page label after a rebuild whose material no longer holds that record, and the page-export sink refuses it.
- **AC-141-E1-2** (`deny_masks_title_on_every_rebuild`): under `deny`, the writer's brief receives a neutral placeholder for that title and slug on the first and on the second rebuild; the local page keeps the original.
- **AC-141-E1-3** (`fallback_lead_carries_origin`): with a private-question canary and only public source material, the fallback outline's lead in the model-facing outline does not contain the canary; the local seed does.
- **AC-141-E1-4** (`replay_reads_origin`): a real failed-draft log entry, passed through the production replay decision under `deny`, is rejected when the brief's title has a private origin, with a validator spy showing no validator call; an eligible control with a public origin is accepted. A legacy entry falsely marked `private_brief: false` that carries a private-origin title is also rejected, before any validator call.
- **AC-141-E1-5** (`origin_lowered_only_by_operator`): changing `private_to_models` or rebuilding never lowers an origin label; the operator's lowering of the origin item's own mark, followed by `delphi handling relabel`, does. A public origin item later marked private makes the title masked under `deny` and refused at export on the next use, with no rebuild, and still after a later clean read with no relabel. An origin that was unreadable once stays at every mark after it becomes readable again, until the operator relabels. Two concurrent uses that observe different new marks leave both marks stored (an interleaving test).
- **AC-141-E1-6** (`detached_copy_resolves_origin`): a queued export and a brief made before an origin item is replaced (same lookup key, new fingerprint) are refused or masked as every mark when used after the replacement; a copy with no topic id is treated the same. After a private origin item is replaced by public content under the same key and the operator relabels, the old title stays at every mark; only a rebuild from the new origin gives a public title. A rebuild started while a queued export of the old title holds the topic lock waits for it, and the old copy is still refused after the rebuild completes. A brief captured while a rebuild publishes a new origin carries one consistent pair (old title with the old record id, or new with new). A copy with a topic id but no origin record id gives every mark. An origin item replaced during a use makes that use fail closed.
- **AC-141-E1-7** (`policy_matrix`): for one private-origin title, the model-facing brief masks it under `deny` and under `allow` on a route `allow` excludes, and shows it unchanged under `all` and under `allow` on a route it permits; the local page shows it in every case.

### 10.2 Options considered

1. **Conventional: patch each place that recomputes the title's privacy.** That is what rounds 1 to 5 did. Each patch was tested where it was made, and the next read found another path. Rejected: it does not converge, because the derived places can keep growing.
2. **Removes a named constraint ("a page's label comes only from its current material"): a durable origin label on the topic, joined wherever its title goes.** Tested by AC-141-E1-1 to 7. **Chosen.** One stored fact, read at every place that carries the title, closes the class.
3. **By a named method (taint tracking: mark each string with its source as it flows): a tainted-string type for titles, slugs and questions, checked at each sink.** Tested by a type-level test that a sink cannot accept an untainted title. Not chosen for 0.7.6: it changes the type of every function that carries a title. Option 2 gives the same guarantee at the points the spec already names.

### 10.3 Verification plan

AC-141-E1-1 to 7 run in slice F's tests: AC-1, 5 and 6 in `cargo test -p delphi-engine library_topics` (with `delphi handling relabel`), AC-2 and 7 in the brief tests of `library_topics` and `topic_gather`, AC-3 in `topic_seed`, and AC-4 in the replay tests of `library_page_validate`. The red-team read of #1405 is re-run against this rule, and it must name the three P0s of its round 5 as closed.

## 11. Erratum 141-E2 (approved 2026-12-22, revision 1b): capture labels when the text is read; never verify versions

**Status: approved, revision 1b, at `21e9c697e`.** `approved_by: operator (2026-12-22)  # PR #1412, with the Council waiver, "i approve erratum 141-E2 at 21e9c697e with the Council waiver, merge 1412 when ready"`. Revision 1b (answers t_0139: relabel bound to the previewed record; `--drop-dependency`; a lowering epoch makes each resolution coherent; replay includes the current labels of direct brief items. Answers red-team read t_0138: every reachable record's items are resolved; any kept text keeps a dependency on the old record; relabel writes a new record; records are never deleted while referenced, and a missing record gives every mark; tighter race tests). This erratum was found while building slice F against §10 (#1405, head `56a7820b0`). Three red-team reads there (t_0128, t_0133, t_0137) left the title and replay P0s open. The builder named four places where §10 cannot be built as written:
1. §2.1 item 4's fingerprint covers the marks, so lowering a mark changes it, and relabel could then never lower anything.
2. `record/` items have no content version.
3. Nothing defines capturing "the versions the writer saw".
4. §10's "new slug on rebuild" conflicts with `specs/139` §2.4 item 4.

The common cause is that §10 decides a title's privacy by **checking, later, that the inputs are still the ones it came from** (fingerprints and versions). Every check of that kind leaves a window in which the input changes, and some inputs have no version at all. This erratum drops that approach. A label is taken **in the same read that produces the text**, and from then on it can only gain marks. §10's rules stand except where this section replaces them.

1. **A label is captured with the text it labels.** Whenever the daemon reads an item's text into anything a model or a sink will receive, it takes the item's label from the same read of its record. That covers a writer's brief, a seed, a fallback outline's lead, an export and an index row. The text and the label are one snapshot, so there is no later check against a version. A `record/` item needs no version.
2. **A topic's origin label is the union of what was captured.** A topic's origin record holds three things:
   - the union of the labels captured for every item its title, slug and question were made from, including the items of the brief the writer actually received (item 1);
   - **dependencies**: for each peer topic whose title, slug or question it used, the exact origin record id read **in the same snapshot** as that text, never that topic's current id looked up later;
   - the id of the origin record it replaced, as a dependency too, whenever a rebuild or rename keeps any text of the old record: its title, slug, question or a phrase of them. The rule is not limited to the slug.

   **Resolving the effective label.** The effective origin label is computed whenever the label is read. It is the union, over **every record reachable** through dependencies (the record itself included), of:
   - each record's stored label;
   - the current labels of that record's origin items (§10 item 2).

   Resolving a topic therefore picks up a mark newly added to an item under a dependency, even if no one has resolved the dependency's own topic yet. Any new mark found is written back to the stored label of the record being resolved, as in §10 item 2.

   **Records are immutable except for union.** A dependency names only an origin record that is already published, so the dependency graph cannot form a cycle. Origin records are never deleted while a topic, a copy or a replay entry still references them. A missing, unreadable or corrupt record, or a cycle (which would be a bug), gives every mark.
3. **Lowering is the operator's act on the topic, and it makes a new record.** No fingerprint or version is compared. The stored origin label is lowered only when the operator runs `delphi handling relabel --topic <id>` after seeing the topic's title, slug and question, and lowers it by name.
   - **Relabel never edits a record in place.** It writes a **new** origin record with the same items and dependencies and the lowered stored label, then points the topic at it in one atomic write. A resolver still holding the old record can only write a mark back into that old record, which no longer lowers or raises the topic. Every record stays one that only gains marks.
   - **Relabel is bound to what the operator saw.** The command names the origin record shown in the preview: `--topic <id> --record <origin id>`. It is refused, and a fresh preview is shown, if the topic points to another record by the time it runs.
   - **Relabel clears only the topic's own stored marks.**
     - A mark that still comes from a current item label comes back at the next resolution. So does a mark from a dependency, because a dependency is pinned to a record that only gains marks, and relabelling that dependency's topic does not change it.
     - To clear a mark from an item, the operator lowers that item's mark.
     - To clear a mark from a dependency, the operator relabels this topic with `--drop-dependency <origin id>`. The new record then leaves that dependency out, so the text stands on the label the operator chose. Later raises on the dropped dependency no longer reach this topic: the operator chose that after seeing the text.
   - **A send decision uses one coherent snapshot.** Every lowering anywhere advances a single **lowering epoch**: an item's mark lowered, or a relabel. Raises do not advance it. A resolver reads the epoch, resolves, then reads it again. If the epoch changed, the resolver starts over. So a result can never mix a lowering in one place with a stale public read in another.
   - **A send is judged once.** A send is authorized against the label resolved at that moment. A later raise does not recall a send already made; it applies to every send after it. Lowering an item's mark (§2.1 item 3) does not lower any topic's origin label. A rebuild, new evidence, a change of `private_to_models` or a clean read never lowers one either. This replaces §10 item 2's paragraph on lowering. §2.1 item 4's fingerprint is no longer used by §10 or by this section.
4. **Replay carries what the writer saw.** When the daemon logs a failed draft, it writes three things: the labels captured for the writer's brief (item 1), the origin record ids of the brief, and the ids of every **direct** evidence item in the brief. The replay gate uses the union of three labels, under one lowering epoch (item 3):
   - those stored labels;
   - the effective origin labels of those records, resolved now;
   - the current labels of those direct items.

   A direct item that cannot be resolved gives every mark. An entry with no stored labels, which includes a legacy entry, is treated as every mark under `deny`. A replacement of an item after the brief was built cannot lower anything, because the labels were taken when the writer's text was read. This replaces the "stale provenance" test of §10 item 4.
5. **A rebuild that keeps the slug keeps its label.** Where `specs/139` §2.4 item 4 keeps a topic's slug (a topic with a writer's page), the new origin record names the old one in `slug_from`. The effective label of the slug is the union along that chain, because the slug still states the old origin's text. §10 item 3's "a rebuild from a new origin gives a new title, slug and origin record" applies only where 139 lets the slug change.
6. **A title and its origin are published together.**
   - **A rebuild or rename** first writes the complete new origin record. Its stored label includes the old record's label whenever any old text is kept. Then one atomic write of the topic record sets the title, slug, question and origin record id together. A failure before that write leaves the old title paired with the old origin record. No state pairs a new title with an old origin.
   - **Locks.** A daemon task holds **at most one topic lock at a time**. Dependency records are read without taking their topics' locks: an origin record changes only by an atomic union of its label, so any read gives a valid label that later reads can only raise. Write-back takes only the lock of the topic being written.

### 11.1 Acceptance criteria (slice F carries them, with AC-141-E1-1 to 7)

- **AC-141-E2-1** (`label_captured_with_brief`): an evidence item is replaced by a public version after the writer's brief is built and before the title is published. The published title's origin label keeps the private mark. The test runs once with a `research/` item and once with a `record/` item replaced in place.
- **AC-141-E2-2** (`peer_raise_propagates`): A has a title derived from peer topic B.
  - **With no rebuild of either topic:**
    - an origin item under B gains `library_private`. A's **first** use under `deny` masks A's title, without B ever having been resolved;
    - B's origin label gains `library_private`. A's next use masks the title.
  - **Separately:**
    - A is renamed so that its slug changes but its question is kept. A still resolves B's marks;
    - a dependency record that is missing or corrupt gives every mark;
    - an interleaving under `deny` where one item is raised and another lowered during a resolution: the resolver retries and never returns a label without the raised mark.
- **AC-141-E2-3** (`replay_uses_captured_labels`): an item is replaced by a public version **between the writer receiving its brief and the failed draft being logged**, and again after logging. In both cases, replay under `deny` rejects the entry before any validator call. A direct brief item captured as public and raised to `library_private` before replay makes the gate reject the entry. An entry with no stored labels is rejected.
- **AC-141-E2-4** (`relabel_is_per_topic`):
  - The operator lowering an item's mark does not lower the topic's origin label; `delphi handling relabel --topic` does, by writing a new record.
  - A resolver that read the old record before the relabel and writes a mark back after it does not raise the relabelled topic.
  - A mark still carried by a dependency returns after the relabel of A, and after the relabel of the dependency's topic B. It is cleared only by `--drop-dependency`.
  - A relabel whose `--record` no longer matches, because a rebuild ran between the preview and the command, is refused.
  - A rebuild that keeps the slug keeps the old origin's marks.
- **AC-141-E2-5** (`publish_atomic_no_deadlock`): a failure injected between writing the origin record and writing the topic record leaves the old title with the old origin. Two concurrent publications whose titles use each other's topics both finish (a test with a timeout). Two concurrent first-time creators of a sidecar both keep their research association, because each rechecks under the same lock. An interleaving test drives both creators past the first absence check before either takes the lock.

### 11.2 Options considered

1. **Conventional: keep §10's fingerprints and add a version to every item kind, checked at publication and at replay.**
   - Tested by version-mismatch tests.
   - Not chosen: three more rounds found new windows, `record/` items have no version, and a fingerprint that covers the marks blocks relabel.
2. **Removes a named constraint ("an origin is verified against its inputs later"): capture the label in the read that produces the text, and only add to it.**
   - Tested by AC-141-E2-1 to 5.
   - **Chosen.** There is nothing to verify later, so no window is left.
3. **By a named method: taint-typed strings (§10.2 option 3).**
   - Still not chosen for 0.7.6, for the same reason as in §10.2.

### 11.3 Verification plan

AC-141-E2-1 to 5 run in slice F's tests, beside AC-141-E1-1 to 7: `cargo test -p delphi-engine library_topics`, the replay tests of `library_page_validate`, and `topic_origin`. The red-team read of #1405 is run on every file slice F changes, with as many seats as its size needs. It records, for each of t_0137's three P0s and two P1s, whether it is closed and on what evidence.

## 12. Erratum 141-E3 (approved 2026-12-25, revision 2): a claim takes the private mark of the research records its `topics` name

**Status: approved** by the operator on 2026-12-25 (PR #1482), at `b21d082eb`, in their words: "i approve 153-A5, 106-A10 and 141-E3. merge #1476, #1477 and #1482?". Revision 2; nothing is built. Slice G (§12.2) may start only after the operator's own recorded approval of this section is on main; the approval of §1 to §11 does not cover it, and the relayed decisions below are the reason for drafting, not an approval. Revision 1a answers red-team read t_0321; revision 1b made one change after the confirming read t_0322. **Revision 2 (2026-12-25, on the operator's instruction) narrows this erratum to the claim rule:** the requirements on when a search index is brought up to date are taken out of it and listed in §12.7 as open issues for a follow-up erratum on index freshness, and OD-E3-1 and OD-E3-2 are answered (§12.6). Revision 2 was not read by a reviewer.

Found on 2026-12-24 by an investigator on the operator's install, at `origin/main` `506e9c91d`. One research record marked `private: true` has 7 claims whose `topics` name only that record. The claims carry no private mark, and five of them have no anchor. They appear on 11 topic pages that are not private. A page rebuilt on that main cites them, is labelled `text_held` only, and `delphi handling check` says it may be sent.

**The cause is a gap in this spec.** §2.1's table gives `library_private` to a research record that is private and to "a claim that rests on such a source". It says nothing of a claim that belongs to a private record and is anchored to no private source. §2.6 item 1 lets such a claim join any page's material. The code follows the text:
- `Labeller::claim` (`label.rs:568-590`) joins the claim's handling traits and the marks of its anchored sources, and nothing else;
- `Library::rests_on_private` (`library_claims.rs:1719`) reads anchors only, so a claim with no anchor is never private;
- the gathers (`library_topics.rs:1511-1525`, `topic_gather.rs:140-150`) take any live claim that matches, and `strip_private` (`library_topics.rs:1846`) asks `rests_on_private`.

**The operator's decision (2026-12-24, as relayed by the coordinating session):** a claim takes `library_private` from every private research record in its `topics`. A claim shared by a private and a public record is private.

**Why this is filed as an erratum.** It changes behaviour, and every change narrows: some claims, the pages that hold them and their index rows gain a mark; under `deny` a writer receives less; no sink sends anything it refused before. It adds one "set by" case to a mark §2.1 already defines and changes no row of §2.4. Errata 141-E1 and 141-E2 added rules of this size in the same way. It needs the same approval as they did. §2.1 to §11 stand; this section adds to them.

1. **The rule.** A claim's label (§2.2, "record") is the join of what §2.2 already names and, for **each** id in the claim's `topics`, the label of that research record as `Labeller::research_record` reads it (`label.rs:593`):
   - a record that is private gives `library_private`, from the item `research/topics/<id>`;
   - a record that is not private gives nothing;
   - a record that is missing or cannot be read, or a claim with a topic when no workspace is known, gives every mark (§2.1 item 4).

   The join is a union (§2.1 item 2), so one private record among several is enough. A public record, a public anchor or a public source beside it removes nothing.

   **The limit of the rule.** It reads the claim's `topics` and nothing else. A claim that a private record lists in its own `claims` and that does not name the record in `topics` is not made private by this erratum (§12.5). The operator decided on 2026-12-25 that it stays so (OD-E3-1: no).
2. **`topics` only grows, and it is the daemon's.**
   - A claim's `topics` is written only by the daemon, from the run that reported the claim (`library_claims.rs:603`, `:664`). No agent, host or tool argument adds to it or takes from it (§2.1 item 3).
   - No daemon operation removes an entry from a claim's `topics`: not an update of the claim, not a later run that reports it again, not a merge.
   - **A claim that supersedes another carries the union of its own `topics` and the superseded claim's.** Today the new claim starts with none (`library_claims.rs:498-513`), so a restatement of a private record's claim would be unmarked. The daemon copies them when it saves the new claim.
   - The mark is lowered in one way: the operator makes the record itself not private. The claim then loses the mark when its label is next computed, as for any other fact. Nothing lowers it claim by claim.
3. **One question, one computation.** "Is this claim private?" has one answer everywhere: the claim's label holds `library_private`.
   - One function computes a claim's library marks from the claim: the marks of its anchored sources, as `Labeller::source` gives them, and item 1. `Labeller::claim` and `Library::rests_on_private` both call it. `rests_on_private` is true exactly when it gives `library_private`; there is no second rule. `rests_on_internal` is true whenever `rests_on_private` is.
   - This makes `rests_on_private` stricter in one more case, as §2.1 item 4 already asks: a claim anchored to a source whose record cannot be read is private, where today the unreadable anchor is skipped.
   - **One read.** The label and the facts line of a record (item 4) come from the same read of it, as `Facts` already pairs them. A decision never joins a label from one read with a line from another.

   Every place that asks today follows without a rule of its own. Those places are:
   - **the page gather:** under `all` a private claim still joins a local page's material (§2.6 item 4 is unchanged), and the page's label now holds `library_private` with the record's id (§2.2). A gather that already leaves out a claim resting on a private source leaves this one out too: a search page at an external scope (`library_page_search.rs:281`), the evidence-pack merge (`library_topics.rs:1960`), and the claims list of `library_pages.rs:74`;
   - **`strip_private`** (`library_topics.rs:1846`), and so `judge_material` (`page_run.rs:409`): under `deny`, or `allow` on a route it excludes, the claim is taken from the writer's claims and from the contradicting list;
   - **the brief's classification** (`brief_private`, `library_topics.rs:1572`, `:2191`; `library_page_validate.rs:1635`) and the seed's private labels (`topic_seed.rs:790`), which §10 and §11 read. A claim is a direct item of the brief, so §11 item 1 captures its label with its text and §11 item 4's replay gate reads it; this erratum changes only what that label holds;
   - **the index** (§2.6 item 3): when the index is next synced, the claim is filed apart (`research_index.rs:119`; a project's claim under its internal directory), and its row's `marks` hold `library_private`. This erratum sets no rule for when that sync happens (item 4);
   - **the text shown for a claim pointer** (`claim_slice`, `library_claims.rs:1892`), the digest, the known-research list and the background fact check (`digest_review.rs:47`, `research_known.rs:96`, `fact_background.rs:165`, `research_host.rs:907`, `library_page_check.rs:585`, `library_page_learn.rs:366`).
4. **Fingerprints, and what is stale after the update.** A page's fingerprint (§2.1 item 4) is made from the facts lines of its material. A claim's line gains, after its anchors, one part for each id in its `topics`, sorted and without repeats: `|topic:` and the record's own line (`research/topics/<id>=rr:private=<true|false>`, or `=unknown`). So:
   - flagging a record private, or making it not private, makes every page that holds one of its claims stale at once, as AC-21 has it for a source;
   - **pages.** The first start on the build of this erratum changes the fingerprint of every page that holds a claim with a topic, in its material or in its contradicting list. Research runs put their topic on the claims they report, so plan for every page. Each such page is stale: it is every mark at every sink (§2.1 item 4, §2.2) and it is due (`library_topics.rs:1422`). It stays so until its label is computed again and stored, by `delphi handling relabel` or by a rebuild under the `private_to_models` value in effect. Relabel recomputes each label from the material the sidecar records, calls no model and changes no page's text but its `handling:` view and its visible line. A page whose sidecar lists no material stays every mark (§2.2);
   - **index rows are not covered here.** A row has no fingerprint, so it is never stale by itself: the row of a claim this erratum makes private keeps its old marks and its old public path until the index is next synced. This erratum requires nothing about when that is. Index freshness is left to a follow-up erratum, and §12.7 lists what it has to answer.
5. **What the release says.** The release note of the build names `delphi handling relabel` as the step to run after `delphi update`, and says why: until a page is relabelled or rebuilt it refuses to leave, and a page that is due may be rebuilt by a writer. The relabel is not run by the update or by the first start: it is the operator's command (OD-E3-2: no, the operator decided 2026-12-25).
6. **What does not change.** No sink row, no decision of §2.4, and nothing of §10 or §11. Under the default `all`, nothing new is withheld from a model or from a local page: a claim of a private record is still on the page, and the page now says so and cannot leave.

### 12.1 Acceptance criteria (slice G carries them)

- **AC-141-E3-1** (`claim_takes_private_from_its_topics`, `label_tests.rs`): a live claim with no anchor whose `topics` name one private record is labelled `library_private` from `research/topics/<id>`. With one private and one public record it holds the mark. With a private record and an anchor to a public source it holds the mark. With public records only it holds none. A topic whose record is missing or unreadable, and a claim with a topic read with no workspace, give every mark; when the record becomes readable and public, the next computation gives none. A claim with no `topics` is labelled as before this erratum. **The limit, pinned:** a claim that a private record lists in `claims` and whose `topics` do not name it is labelled as before (item 1; the test names OD-E3-1, answered no on 2026-12-25).
- **AC-141-E3-2** (`private_predicate_is_the_label`, `library_claims.rs` tests): for each fixture of AC-141-E3-1, and for a claim with no topic anchored to a private source, to a held source, to a source whose record cannot be read, and for a claim with a `personal` handling trait and no private input, `rests_on_private` is true exactly when `Labeller::claim` gives `library_private`; `rests_on_internal` is true whenever it is. A text test finds one function that reads a claim's library marks, and no other place that reads a claim's anchors or `topics` to decide privacy.
- **AC-141-E3-3** (`page_with_private_record_claim_cannot_leave`, `library_topics` tests): the operator's case as a fixture. A topic that follows no private research gathers, by its words, an unanchored claim of a private record. Under `all` the claim is in the page's material, the sidecar's `label` holds `library_private` with the record's id, the page-export sink refuses the page, and `delphi handling check` on the page file exits non-zero and names the mark (`handling_cmd.rs` tests). The same holds when the claim is on the page only in its contradicting list.
- **AC-141-E3-4** (`deny_keeps_record_claims_from_models`, `library_topics` and `library_page_validate` tests): the claim's text is a canary. Under `deny`, and under `allow` on a route it excludes, the prompt the writer is sent and the input the validator is sent hold no canary, once with the claim in the gathered claims and once with it only in the contradicting list; `brief_private` is true; the seed page still holds the claim. Under `all`, and under `allow` on a route it permits, the writer's prompt holds it and the page is labelled as AC-141-E3-3. **Replay:** a failed-draft entry whose brief held the claim as a direct item is rejected under `deny` before any validator call (as AC-141-E2-3), both when the record was private at the time of the brief and when it was made private afterwards.
- **AC-141-E3-5** (`record_flag_makes_pages_stale`, `label_tests.rs`): making a public record private makes a page that holds one of its claims stale, and the sink reads every mark; after `delphi handling relabel` the page is `library_private` and not stale. Making the record public again makes it stale again, and after relabel the mark is gone. A record made unreadable gives every mark at the sink, before and after a relabel; readable again, one more relabel gives the true label. A sidecar stored with the fingerprint of the build before this erratum, once with the claim in its material and once only in its contradicting list, is every mark at the sink and due; one relabel gives it its true label, the bytes of the page's body are equal before and after, and only the `handling:` view and the visible line differ; a second relabel changes nothing. A rebuild in place of the relabel leaves it not stale too. A sidecar that lists no material is every mark before and after.
- **AC-141-E3-6** (`index_follows_the_rule`, `research_index.rs` and `kb.rs` tests): after a sync, a team claim of a private record is listed under the private prefix, **no row is left at `research/claims/<id>.json`**, and its row's `marks` hold `library_private`; a project's claim is listed under its project's internal directory. An index that held that claim's public row before the sync holds none at the public path after it. What a reader sees before that sync is not a criterion of this erratum (§12.7). A search page at an external scope counts the claim as withheld, and `claim_slice` withholds its text.
- **AC-141-E3-7** (`superseding_claim_keeps_topics`, `library_claims.rs` tests): a claim saved as superseding a claim of a private record holds that record in its `topics` and is labelled `library_private`. An update of a claim, and a second run reporting it under another topic, leave every earlier entry of `topics` in place.
- **AC-141-E3-8** (live, dated; §4): before the build, the investigator's list (the record's id, the 7 claim ids, the 11 page slugs) is saved in the workspace home, outside this repository, because a topic's id states its question. After the build and one `delphi handling relabel`, the tracker file records the date, the commands and **counts only**: how many of the listed claims are labelled `library_private`, how many of the listed pages hold the mark, that `delphi handling check` on one of them refuses, how many listed items were missing or had changed, how many pages were stale before the relabel, and how many claims read as every mark because a record in their `topics` was not found. No id, slug or text of a private item goes into the tracker.

### 12.2 Slice

| Slice | Content | Criteria | Files | Hours | Depends on |
| :-- | :-- | :-- | :-- | --: | :-- |
| G | items 1 to 3: the one function for a claim's library marks, used by `Labeller::claim`, `rests_on_private` and `rests_on_internal`; topics carried to a superseding claim; item 4: the fingerprint part; the tests; the release-note fragment of item 5; the dated run of AC-141-E3-8 | AC-141-E3-1 to 8 | `label.rs`, `label_tests.rs`, `library_claims.rs`, `kb.rs`, `research_index.rs`, the tests of `library_topics` and `library_page_validate`, `handling_cmd.rs`, `changelog.d/` | 4-6 | this erratum approved on main; slice F on main |

No sink, command, setting or stored value is added. The hours fell from 5-7 to 4-6 when revision 2 took the index's label-rules value and its sync before a read out of the slice. **The estimate holds only if** the two checks of §12.5 marked "first" come out as expected: every caller of item 3 is reached through the two functions, and the sync drops a path it no longer lists. The builder makes those two checks first and stops for a spec change if one fails (GOVERNANCE §1.4); a caller that needs its own change is added hours, not a reason to leave it out.

### 12.3 Options considered

1. **Conventional: add the record clause to `Labeller::claim` only.** Tested by AC-141-E3-1. Not chosen: the page's label would be right, and `strip_private`, the index and the external gather would still ask `rests_on_private` and treat the claim as public. Under `deny` its text would still reach a writer.
2. **Removes a named constraint ("a claim is private only through an anchored source"): one rule in the label, and the one predicate is that label.** Tested by AC-141-E3-1 to 7. **Chosen.** It is the smallest change that makes the label and every existing guard agree, and it adds no new place to keep in step.
3. **By a named method (stamping at write time): write a `private` flag on the claim when the run records it.** Tested by a write test and a migration test. Not chosen: a stored flag is a declared label (§2.1 item 3), it goes stale when the record's flag changes, and the claims already written would need a migration. Reading the record when the label is read needs none.

**Simpler alternative considered:** leave the claims unmarked and keep them off pages that do not follow their record. Rejected: §2.6 item 4 says nothing is left out for a mark, and the claims would still be unmarked in the index and at `strip_private`.

### 12.4 Verification plan

AC-141-E3-1, 2, 5 and 7 run in `cargo test -p delphi-engine label` and the tests of `library_claims`; AC-141-E3-3 and 4 in `cargo test -p delphi-engine library_topics`, the replay tests of `library_page_validate` and `cargo test -p delphi handling`; AC-141-E3-6 in the tests of `research_index` and `kb`. AC-141-E3-8 is a dated tracker entry (§4). The egress sink tests of §6 and the tests of AC-141-E1-1 to 7 and AC-141-E2-1 to 5 run unchanged and must stay green: no row of §2.4 moves.

### 12.5 What is not verified

- **Nothing was run for this erratum.** The investigator's finding (the record, the 7 claims, the 11 pages, what `delphi handling check` printed) is taken from the coordinating session's relay. The code anchors were read at `origin/main` `506e9c91d`.
- **First: that every caller is reached through the two functions.** The callers of `rests_on_private` were listed by a text search; a place that decides a claim's privacy without calling it was not looked for. AC-141-E3-2's text test looks.
- **First: that the sync removes the old row** when a claim's path moves to the private prefix. It is expected to drop a path it no longer lists; no test of that was read. AC-141-E3-6 tests it.
- **What a reader of the index sees before the next sync.** Not required by this erratum and not read: whether every reader refreshes before reading (`Kb::refresh`, `kb.rs:876`; `sync_workspace`, `kb.rs:2957`) is a question for the follow-up erratum (§12.7).
- **That the E1 and E2 paths need no change.** Item 3 says the brief, the seed and the replay gate read the claim's label and so follow. That is read from the code's call sites, not run; AC-141-E3-4 runs it.
- **How many pages go stale.** "Every page" is the planning figure. The exact set is the pages that hold a claim with a topic; it was not counted on any install. AC-141-E3-8 counts it.
- **How many claims name a record that is not found.** `research_record::find` looks in the workspace and its registered projects. A claim whose topic was made in a workspace or project that is no longer registered would read as every mark, and so would every page that holds it. AC-141-E3-8 counts them; none were counted here.
- **A claim that a private record lists and that does not name the record.** A project run's topic id is not put on a claim of another scope (`library_claims.rs:599-604`). Such a claim is in the record's `claims` list, has no entry in `topics` for it, and is **not** made private by this rule. Whether the operator's workspace holds one was not checked. The operator decided on 2026-12-25 to leave the limit as it is (OD-E3-1).
- **Other ways one claim is made from another.** Superseding was read (item 2). Whether any other operation writes a new claim from an old one's text was not searched.
- **Relabel trusts the sidecar's list.** It recomputes a page's label from the material and the contradicting list the sidecar records. A page whose text restates a claim its sidecar never recorded gets no mark from that claim. That is §2.2's standing limit, not new here, and it was not measured on old pages.
- **Whether a stale page that is due is rebuilt by a writer before the operator runs relabel**, how many would be, and what that would spend. The due reason is read from the code (`library_topics.rs:1422`); the scheduler was not read.
- **The time the claim's label now takes.** It reads one record file for each topic of each claim, at each page label, each sink check and each call of `rests_on_private`, some of which run over every claim. It was not measured; the builder measures it on a library of the operator's size and says so in the tracker.
- **Text already written.** A page written before the build keeps its text. Relabel gives it the mark; it does not find copies of the page that have already left.

### 12.6 Decisions for the operator

| OD | Question | Recommendation | Answer | Blocks |
| :-- | :-- | :-- | :-- | :-- |
| OD-E3-1 | Should a claim also be private when a private record lists it in `claims` although the claim's `topics` does not name that record (item 1's limit)? | None was given; the text builds `topics` only. A yes would need a scan of every record or a reverse index, and more hours | **No. Operator decided 2026-12-25.** Such a claim is not made private by this erratum; the limit stays stated in item 1 and §12.5 and pinned in AC-141-E3-1 | nothing |
| OD-E3-2 | Should the first start on the new build run the pages' relabel by itself? | No for slice G: say it in the release note (item 5), and keep the relabel the operator's command. A page that is every mark until then fails closed | **No. Operator decided 2026-12-25.** No automatic relabel on first start; the release note names `delphi handling relabel` | nothing |

Both answers are written here from the coordinating session's relay of the operator's decision. They settle the two questions; they are not an approval of this section.

### 12.7 Review

**Review (red-team, openai, ask t_0321, 2026-12-24, at head `eb2c195bc`): verdict "changes".** One P0, five P1, one P2; the seat was given this file's diff only and no code. Changed in answer (revision 1a):
- P0, an index row keeps its old marks and public path until a sync: revision 1a had the index record the label rules its rows were written under, sync and relabel before any read, and return no row until both finish. **Revision 2 took that answer out; the finding is open again (below).**
- P1, the predicate was a second rule beside the label: item 3 now has one function for a claim's library marks and `rests_on_private` true exactly when it gives the mark, with one read for label and facts line; AC-141-E3-2 covers every source of the mark and adds a text test.
- P1, AC-141-E3-4 checked lists and not what is sent: it now checks the writer's prompt and the validator's input under `deny` and an excluded `allow` route, a claim present only as a contradiction, and the replay gate.
- P1, "until relabel" and old sidecars: item 4 says relabelled or rebuilt; AC-141-E3-5 adds the contradiction-only sidecar, an unreadable record, the body's bytes and the no-material case; §12.5 states that relabel trusts the sidecar's list.
- P1, the claim a private record lists without the backlink, and whether `topics` can lose an entry: the heading and item 1 now state the limit, AC-141-E3-1 pins it, OD-E3-1 goes to the operator with the approval; item 2 says `topics` only grows and that a superseding claim carries the old claim's topics, which the code does not do today (AC-141-E3-7).
- P1, "no policy change" understated it: the erratum paragraph says it changes behaviour and only narrows, and the status line says G needs the operator's recorded approval of this section.
- P2, the estimate and the live check: 5-7 hours (4-6 after revision 2), conditional on three checks the builder makes first (two after revision 2); AC-141-E3-8 keeps the list of ids outside the repository and records counts only.

Its `rubric_conflict` note is about how REVIEW.md is loaded, not about this text; nothing was changed for it. The receipt marks the read "not eligible as a required review: rubric drift (informational until A8-W1)" (REVIEW.md differs by 5 lines between the ratified copy and main).

**Review (red-team, openai, ask t_0322, 2026-12-24, at head `a6e28e6f9`): verdict "changes".** A confirming read of revision 1a, again on this file's diff only, with no code. Of t_0321's findings it found five closed in the text (the predicate, AC-141-E3-4, "until relabel" and old sidecars, "no policy change", the estimate and live check), the backlink and `topics` finding partly closed, and the index P0 open. Changed in answer (revision 1b), one line: item 4 counted a missing, unreadable or unknown label-rules value as older. Revision 2 took that line out with the rest of the index rule.

**Revision 2 (2026-12-25, on the operator's instruction): narrowed to the claim rule, with no further read.** Taken out of the normative text: item 4's label-rules value, the sync and relabel before any read, "no row is returned" until both finish, and the matching clauses of item 5, AC-141-E3-6, slice G and §12.5. Kept: the rule and its limit, `topics` only growing, the one predicate, the page gather and `strip_private` following it, what the writer and the validator are sent, and the fingerprint and relabel notes for pages. OD-E3-1 and OD-E3-2 are answered (§12.6).

**Open issues for a follow-up erratum on index freshness. Nothing here is required by 141-E3.** Until that erratum, after the build of slice G the row of a claim this erratum makes private keeps its old marks and public path until the index is next synced.

| Issue | From | Severity as read |
| :-- | :-- | :-- |
| Rows written under older label rules. An index made before the build holds public rows for claims the rule makes private. What revision 1b required and revision 2 removed: a label-rules value in the index's `kb_meta`; a missing, unreadable or unknown value counted as older; sync and relabel before any read (a search, a hit, `kb serve`, `kb seed-export`); no row returned until both finish | t_0321 P0 | P0 |
| The value is not bound to the rows a reader consumes. A reader holding an open handle, or a writer running during the sync, can see rows from before it. Asked: every read from a snapshot whose value matches; rows, removal of the old public path and the value published in one transaction; old writers fenced; tests of an interrupted publish and a concurrent reader and writer | t_0322 P0 | P0 |
| Rows left public after a record turns private. With the index current, a record made private later leaves its claims' rows at their public path with their old marks until the next sync. Pages go stale at once; rows have no equivalent. Asked: say how such a row becomes unusable, or have the reader check the claim's current label before returning it; a test on an open, current index with no manual sync. **This already holds today, before this erratum, for private sources:** a claim's row keeps its public path and marks when its source is flagged private, until a sync. It is a limit of §2.6 item 3 as built, not one this erratum introduces. Whether every reader refreshes before reading was not read | t_0322 P0 | P0 |
| A refusal that looks like an empty library. If rows are withheld until a sync, "no row" can read as an empty library, and a read-only index or a relabel that keeps failing repeats at every read. Asked: a named error in place of an empty answer, the operation that triggers the sync named in one place, a repair that needs no index read (`delphi kb reindex`), and a test of a failure that persists and then recovers | t_0322 P1 | P1 |

**Open for this erratum, not applied.**

| Finding | Severity | State |
| :-- | :-- | :-- |
| item 2: only superseding carries `topics`. Another daemon path that writes a new claim from a known earlier one would lose them, and §12.5 says such paths were not searched. Asked: list those paths, carry the union on each before the new claim is visible, every mark when the earlier claim cannot be read, and a test of a chain of two replacements | P1 | open |
| OD-E3-1 (the backlink limit) | decision | answered no, operator decided 2026-12-25 (§12.6) |

As for t_0321, its `rubric_conflict` note concerns how REVIEW.md is loaded, and the receipt marks the read "not eligible as a required review: rubric drift (informational until A8-W1)". Two cross-family reads were made for this draft, and no third; neither read revision 2.
