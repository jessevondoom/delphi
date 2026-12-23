---
id: rewrite-sensitivity-labels
title: "Private, internal and confidential"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, trust]
---

# Private, internal and confidential

Delphi labels data by how it is to be handled. A label says whether a piece of data is private, internal or confidential, whether its library source is private, and whether its text may only be read locally. The daemon works the label out from its own records and carries it to everything made from the data. The label is then checked at each point where something leaves the operator's control.

The parts fit together like this:

- **Handling traits** describe an item: `personal`, `internal`, `confidential`. The daemon assigns them when the item arrives.
- A **label** is a set of **marks**: the three handling traits and two marks that come from the library. Claims, search chunks and pages all carry a label.
- A **sink** is a place where something leaves the operator's control, such as a bundle or a push to a public repository. One check at each sink reads the label and decides.
- The **private-read mark** is separate. It is not on data but on a task: it records that the task was handed private text, and it changes what that task may send.

Reading is not restricted by label. Agents and models may read labelled material, and web searches are not refused because of it. The labels act on what leaves.

How far a text is trusted is a different question, answered in "Taint, provenance and launching a turn".

## 1. The marks and what they mean

The label is a set of marks. It is not a scale.

**LABEL-1. Five marks exist.** `[141/2.1#2, 141/2.1#3, 141/2.1#4, 141/2.1#5, 141/2.1#6, 141/2.1#7, 141/2.1#8, 121/2#4, 121/2#5, 121/2#6, 121/2#7]`

| Mark (in code) | Shown as | Means | Set from |
| :-- | :-- | :-- | :-- |
| `personal` | private | gathered from the operator's own email, direct messages, or a meeting of no more than two people | the handling record |
| `internal` | internal | internal to the organisation or team, or marked internal-only | the handling record |
| `confidential` | confidential | internal and limited in scope | the handling record |
| `library_private` | private (library) | a private library source, or something that rests on one | a source's `private: true` or licence `private`; a research record's `private`; a claim that rests on such a source |
| `text_held` | text kept for local reading | the whole text is kept although no licence allows copying it | the source's record |

**LABEL-2. The first three marks are the handling traits.** They are a set on each item, called `handling` in code, files and config. An item with an empty set is unlabelled. `[121/2#2]`

**LABEL-3. The code says `personal`; the operator sees "private".** The names differ on purpose, so that no existing check on the word `private` reads this trait by accident. `[121/2#3]`

**LABEL-4. Private and internal are independent.** An item may carry either, both or neither. A one-to-one email between two colleagues is both. `[121/2#8]`

**LABEL-5. Confidential implies internal.** The daemon adds `internal` whenever `confidential` is set. Removing `internal` from a confidential item is refused until `confidential` is removed. `[121/2#8]`

**LABEL-6. Joining labels means taking their union.** The marks are not a ladder, so the least label that is at least as strict as each input is the union of the inputs. `Label::join` is that union. An empty label is unlabelled. `[141/2.1#9, 121/1.1#2]`

**LABEL-7. A label never decides trust.** It is not a `source_type` and does not enter the taint lattice. It never changes an item's `source_type`, never counts toward the promotion threshold of `GOVERNANCE.md` §4 item 3, never unlocks or removes a tool, and never sets or clears the private-read mark. An item can be `user_ratified` and personal, or `external_untrusted` and internal. No code path may read `handling` where it decides `source_type`, tool access or the private-read mark. `[121/2#9, 121/1.1#2, 121/1.1#3, 121/13#6, 141/1.1#4]`

**LABEL-8. Four other things called "private" keep their own names and mechanisms.** In prose, "private" alone means the `personal` trait. `[121/2#10, 121/1.1#3, 121/11#7, 121/11#10]`

| Written as | Meaning |
| :-- | :-- |
| private | the `personal` trait |
| library-private | a source with `private: true` or licence `private` |
| private project | a project that shares none of its research |
| `private_text` | source text kept for licence reasons |

**LABEL-9. The operator sees everything.** The operator's own views (the console's knowledge deck, the app, and `delphi kb search` at a terminal) show the research of every project, private ones included and labelled private, and every claim whatever its source, with its label. The flags and guards limit what other sessions and agents are given, never the operator. `[115/11.3#2, 121/6#3]`

**LABEL-10. Labels are not access control between people.** There is one operator and one machine. Labels are about what agents do and what output says, not about which person may open a file. `[121/1.1#6, 141/1.1#7]`

## 2. How an item gets its traits

The daemon assigns traits. An agent may add one and never lowers one.

**LABEL-11. A label is computed, never declared.** `Label` values are made only by the daemon from its own records: the handling record, the source's `meta.json` and the research record. A label written in a file's frontmatter, a tool argument, a writer's draft or a host's report is a view or a note and is never read as the label. `[141/2.1#10, 121/3#2, 141/3#4]`

**LABEL-12. The arrival path assigns traits.** The `[handling]` table in `config.toml` maps a connector or import kind to traits. Where the connector gives them, it can also map a folder, channel, space or address list. Only the operator edits the table; it is a protected path. `[121/3#3]`

**LABEL-13. These defaults apply to a path the operator has not configured.** `[121/3#3, 121/3#4, 121/3#5, 121/3#6, 121/3#7, 121/3#8, 121/3#9, 121/3#10, 121/3#11, 121/3#12, 121/3#13, 103/2#7, 121/11#4]`

| Arrives as | Default traits | Note |
| :-- | :-- | :-- |
| the operator's email, one sender to few recipients | `personal` | plus `internal` when every address is on the organisation's configured domains |
| email to a configured list address, or to more than 10 recipients (company-wide) | `internal` | not `personal` |
| a direct message (one to one) | `personal` | plus `internal` when in the organisation's workspace |
| a channel message (`slack` kind, not a direct message) | `internal` | |
| the `wiki` and `private-doc` kinds | `internal` | |
| a meeting record with 1 or 2 participants | `personal` | |
| a meeting record with 3 or more participants | not `personal` | `internal` when every participant is on the organisation's domains or the meeting's path is configured internal; otherwise unlabelled |
| a meeting record whose participants are not known | unlabelled | counted for review |
| anything else, any path with no rule | unlabelled | readable, counted for review |

**LABEL-14. An email whose recipients are not known is `personal`.** Unknown recipients do not make the email unknown: it is the operator's own mail. It becomes `internal` instead only when its recipients are known and LABEL-13 says so. This default still configures nothing, so it gives no weight under LABEL-41. `[121/17#5]`

**LABEL-15. A marking in the content counts only on a configured path.** Words such as "internal only" or "confidential" in a document's header, footer, frontmatter or classification line set the trait only on a path the operator configured. On any other path (a web page, a record a host hands over, federated content) a marking sets nothing. It is shown beside the item as a note (`says: confidential`) and counted for review. The reason: outside text must not be able to give itself the weight of internal material, or hide itself as confidential. `[121/3#14, 121/13#5]`

**LABEL-16. The operator sets and clears traits by command.** `delphi handling set <item> <trait>` and the console's equivalent add a trait. `delphi handling clear <item> <trait>` removes one (declassifies). Clearing is the operator's own act, because it opens what may leave the machine. It writes a `handling.cleared` event with the item and the trait. The operator never has to type the command. When asked to clear a label, or to mark an item `internal`, an agent prepares the change, and the operator confirms it once, in the app or with a yes in Delphi's own chat `(decided, not built)`. An agent's quote of the operator's words is not enough, because text it read could have prompted it. Until this is built, the operator clears at a terminal or the console. `[121/3#15, 121/13#2, review:g1-d12]`

**LABEL-17. The two commands are the operator's, at a terminal.** Both `set` and `clear` are refused inside an agent seat and in a process without a terminal. The confirmation of LABEL-16 is the other way. The reason: a trait set as the operator also gives `internal` the weight of LABEL-41, which no agent or host may give. `[121/17#6]`

**LABEL-18. An agent or a host may add a trait to an item it writes or reports.** A host does so through `record_research`. The added trait restricts and labels like any other and is recorded as added by that role. An `internal` added this way never carries the weight of LABEL-41. On the operator's words, an agent may also add `personal` or `confidential` to any item `(decided, not built)`. `[121/3#16, 121/17#6, 141/2.1#10, review:g1-d12]`

**LABEL-19. Source kinds a host declares also set traits.** A host's kind `internal` adds the trait `internal`, and kind `person` adds `personal`. Both are recorded as set by `host`, with no weight. How the source is stored does not change. `private: true` remains the library-private flag and is not the `personal` trait. `[121/11#7]`

**LABEL-20. Nothing is withheld while an item waits for a rule.** An item with no rule is readable and unlabelled. `delphi handling status` and one line of `delphi doctor` count the unlabelled items by path and the markings seen on unconfigured paths, so the operator can add a rule. `[121/3#17, 121/9#6]`

**LABEL-21. The authority is the daemon's record.** The daemon keeps it under a protected path: item id, content hash, each trait, who set it and when. Who set a trait is one of `path`, `marking`, `operator`, `agent:<role>`, `host`, `derived`. An item's frontmatter shows `handling: [...]` as a view of that record. A frontmatter edit that drops a trait is put back at the next write or reconciliation, and logged. `[121/3#18]`

**LABEL-22. `delphi handling reconcile [--dry-run]` labels what the workspace already holds.** It applies the rules to knowledge-base documents by kind and path, meeting records, and library sources a host declared `internal` or `person`, and then to the records derived from them. It prints counts by trait and path, changes no `private` flag, removes no trait an operator or agent set, and is safe to run twice. The dry run is the default the first time. `[121/3#19]`

**LABEL-23. Only the operator lowers a label.** For a handling trait, the operator clears it. For `library_private` and `text_held`, the operator uses the source commands. `[141/2.1#10]`

## 3. How labels travel

A label that stays on an email and not on the claim written from it protects nothing. So the daemon carries labels forward on every write.

**LABEL-24. A record carries the traits of what it used.** The items a record **used** are the items its claims are anchored to, the items its quotes come from, the items its citation markers name, and the items a handoff or summary lists as its inputs. A record written by a span carries the union of their traits. This covers claims, findings, notes, summaries, session summaries, handoffs, decision records, Council evidence and a strategist's advice. The trait is recorded as `derived`, with the ids of the items it came from. `[121/4#2, 121/4#3]`

**LABEL-25. Items read but not used leave only a note.** For labelled items the span was given and did not use, the record carries `may_rest_on`, with the item ids and their traits. For `personal` and `internal` the note changes no behaviour: it is shown to the operator beside the record and counted. `[121/4#4]`

**LABEL-26. The computation happens in the daemon, at the write.** It uses the ids the span was handed and the ids the record names. No tool argument lowers it. A test lists the write paths, so that a new one cannot ship without carrying labels. `[121/4#8, 121/14#3]`

**LABEL-27. A derived trait follows its source.** When the operator clears a trait from an item, records that carry it only as `derived` from that item lose it at the next reconciliation. Otherwise only the operator removes a derived trait. `[121/4#6]`

**LABEL-28. A shared claim carries its traits to other projects.** The label a search result prints includes them. A `confidential` claim does not cross: it appears only in its own project, and other projects see a count of what was held back `(decided, not built)`. `[121/4#7, 121/11#8, review:g6-d24]`

**LABEL-29. Each kind of thing keeps its label in one place.** `[141/2.2#2, 141/2.2#3, 141/2.2#4, 141/2.2#5, 141/2.2#6]`

| Thing | Its label | Kept in |
| :-- | :-- | :-- |
| source | its handling set, `library_private`, `text_held` | the existing records; no new store |
| record (claim, finding, note, research record, summary) | the join of what it used and of its sources' library marks | the existing records, plus the research record's `label` |
| chunk (a search index row) | the label of its document | the column `marks` of `kb_documents`, written at sync from the daemon's records and never from the document's frontmatter; a hit carries it |
| page | the join over everything in its material | the sidecar's `label` (`marks`, and for each mark the ids it came from), `handling:` in the page's frontmatter as a view, and the visible line at the top |

**LABEL-30. A page is labelled from its whole material, cited or not.** Its material is every seed span, claim, source and record gathered for the build. The reason: a writer can restate a record without citing it. Material contains everything cited, because a marker that names something outside it fails the page check. The label is the maximum of what went in, computed by the daemon and never declared by the writer. `[141/2.2#6, 141/2.2#7, 141/1#6]`

**LABEL-31. A page's label is recomputed at each build,** and when a trait of a material item changes. The page is then due for a rebuild. `[141/2.2#7, 121/8#7]`

**LABEL-32. A label covers the text and everything code derives from it:** title, slug, anchors, excerpts, vectors and chunk headers. A sink that refuses an item sends none of them. `[141/2.1#12]`

**LABEL-33. Unreadable, missing and stale labels count as every mark, at every sink.** This applies to: `[141/2.1#11]`

- a record that cannot be read;
- a thing with no label at all: a page whose sidecar has no `label`, or an index row whose `marks` was never written. These were made before labels existed, and reading them as unlabelled would let them leave freely;
- a thing whose label is stale, meaning it was computed from facts that have since changed.

Each stays at every mark until it is rebuilt, reindexed or relabelled.

One exception holds for a file that a host made. When its only problem is that Delphi does not know what went into it (`inputs_unknown`), the operator's export from the app goes ahead and shows the label `(decided, not built)`. A known private or held source in the file is not covered by this exception. `[review:g8-d08]`

**LABEL-34. Staleness is judged by a fingerprint, not by dates.** Dates would not work, because a source's record is rewritten on every revisit. With each label the daemon stores a fingerprint of exactly the facts that decide it: the item's handling traits, a source's `private` flag, its licence when that is `private`, its `rights`, and a research record's `private` flag. A label is stale when, and only when, that fingerprint no longer matches. A revisit, a new `last_checked`, a new version of the text or a changed citation makes nothing stale. Topic origins (section 8) do not use the fingerprint. `[141/2.1#11, 141/11#26]`

**LABEL-35. `delphi handling relabel` recomputes labels without calling a model.** It recomputes the label of every page from its recorded material, and of every index row. `[141/2.1#11]`

## 4. Reading, models and local pages

No mark filters what a model is given on this install by default. The operator's reasons: use of a model on a corporate machine is governed by an operator acting appropriately, and most of the research was gathered by models in the first place, so withholding it from them protects nothing.

**LABEL-36. Labelled material may enter the prompt of any configured model route,** a Council seat or writer of another model family included. Retrieval, start passages, a writer's brief and a seat's evidence are filtered by no mark. This includes `confidential` items: under the default `all`, they go to every configured model route too. LABEL-28 limits which project a confidential claim appears in, not which model reads it. `[review:g6-c20]` `[141/1#3, 141/1#7, 141/1#8, 141/1.1#2, 141/1.1#5, 141/2.4#16, 141/3#2, 141/8#5]`

**LABEL-37. `[library] private_to_models` can narrow this.** `deny` and `allow` hold back library-private entries only, never entries that carry the `personal`, `internal` or `confidential` mark alone. `[review:g1-f29]` `[141/2.4#16, 141/8#3, 141/1#15, 141/5#19, 141/10.1#8, 121/11#12]`

| Value | Effect |
| :-- | :-- |
| `all` | every configured route may receive private entries. The shipped default on every install |
| `allow` | the host's own model family may receive library-private entries; a foreign-family seat never does |
| `deny` | no library-private entry enters any model prompt |

**LABEL-38. The setting is never silent.** `delphi init` and `delphi research setup` print one line: private and internal research is sent to every model you have configured, other model families included; set `[library] private_to_models = "deny"` to keep it from them. `delphi handling status` prints the value in effect and the same key. It also counts labelled items by mark, so the operator can see what the knowledge base holds. `[141/2.4#16, 141/6.1#5]`

**LABEL-39. There is no reader gate for confidential material.** No role needs a grant to retrieve it. The design for one (a per-role grant, a request card and a list of refused document kinds) is withdrawn and not built. LABEL-135 is a separate rule about writing a document out. A forgotten confidential document may therefore reach a foreign-family seat; that is an accepted risk. `[141/8#9, 141/1.1#5, 141/2.6#6, 141/6.1#5, review:g1-c24]`

**LABEL-40. Two neighbouring settings.** Project-history records follow `[history] to_models`, not the rule above. Delphi's own agents may search all text kept in the library, including sources kept as `private_text`, which are labelled private and follow `private_to_models` `(decided, not built)`. That text still cannot leave the machine beyond the short quotations of LABEL-67. `[141/8#10, 121/11#11, 121/16#3, review:g1-c26]`

**LABEL-41. Private and internal research appears on local topic pages.** `[141/1#6, 141/2.6#3, 141/2.6#4, 141/2.6#5, 141/2.6#6]`

- A private research record makes a topic, and its claims join the page's material.
- Topic pages are built at the internal scope. A seed takes spans from private records, from hits flagged `internal`, and from ingested project research files. The writer's prompt receives them, whatever family the writer's model is.
- A private research record and its answer are listed in the index with their marks, filed apart as claims on private sources are. A session that is handed one is marked (section 10).
- Nothing is left out of a page for a mark. A page with a `confidential` item carries `CONFIDENTIAL`, and it is not sent off the machine (LABEL-67).

This lift may exist only while every sink has a passing test. A guard test refuses it otherwise. `[141/2.6#2, 141/4#11]`

**LABEL-42. A `personal` item appears on a local topic page, labelled, with no ask.** A topic page in the library is the operator's local view, and Delphi does not send such a page off the machine. Documents, decks and exports stay under section 6. `[141/2.6#7, 141/1#9, 141/8#6]`

**LABEL-43. Under `deny` or `allow`, model-written pages leave out what that value excludes.** This applies on the routes the value excludes. The seed page, which no model writes, still carries private material. `delphi kb health` says in one line that written pages are leaving it out, and which key changes that. `[141/2.6#8]`

## 5. Internal material as an authority

An internal source is the best evidence for what the organisation itself decides. It lends that weight to its own claim and to nothing else.

**LABEL-44. An `internal` item is authoritative for the organisation's own specifics:** its own timelines, names, decisions, structure and product facts. This holds only when the item is `internal` by a configured arrival path or by the operator. `[121/7#2, 115/11.2#2]`

**LABEL-45. A claim such a source states directly is confirmed internally.** The claim must be anchored to the source by its quote or its line. Its label reads `confirmed by an internal source` with the project's name. A public source that disagrees does not lower it; the disagreement is shown to the operator beside the claim. `[115/11.2#3]`

**LABEL-46. Other sources do not confirm.** An `internal` set by a marking on an unconfigured path, by an agent or by a host's report has the label and the output rules but not the weight. Its claims read `internal (reported)`. A source that is only `personal`, or only library-private, does not confirm either. `[121/7#5, 121/11#9, 115/11.2#2]`

**LABEL-47. The confirmation does not spread.** It is never an origin in the count of another claim, never corroboration for a claim the source does not itself state, and never weight in the status of any other claim. It lends no support in the validator's check, in a written answer's support for another sentence, in a page, in a decision record or in a Council's evidence. A written answer or page may cite the claim only for what the claim says, with its label. `[115/11.2#4, 121/7#3]`

**LABEL-48. It is a research weight, never a taint tier.** The item's `source_type` is computed as usual. The weight is never the promotion threshold, never ratification, and never unlocks a tool or an outbound path. `[121/7#4]`

**LABEL-49. The claim still crosses to other projects,** unless it is `confidential` (LABEL-28). What crosses is the claim, its quote and a pointer, under the same guards and the private-read mark. Sharing the claim where it is appropriate is the point; it may not lend its weight to something else. `[115/11.2#5]`

**LABEL-50. Internal material is cited properly** (approved, not built). A work output that rests on an internal item cites it by name and date with an `internal` tag at the citation, and takes the label of section 6. Wiki and channel material may be quoted, with an internal label. `[121/7#6, 121/11#5, 103/7.1#2]`

## 6. Work output

**Work output** is a document, deck, page or export that Delphi writes through its own document path or its page and export paths. Notes, claims, handoffs and replies to the operator in the session are not work output. They carry labels, but the rules on placeholders do not check them. `[121/5#3]`

Two rules apply: the output shows its label, and it does not cite private material without the operator's permission.

### 6.1 Showing the label

This is built for topic pages. For documents and decks it is approved, not built. `[141/0#2, 141/2.4#7]`

**LABEL-51. Every work output carries the union of the traits of what it used,** computed by the daemon at write time. For a page, that is its whole material (LABEL-30). An output with an empty set carries no marking. `[121/8#2, 121/8#6]`

**LABEL-52. The label is in the frontmatter, where the format has it:** `handling: [internal, confidential]`, and `handling_pending` when placeholders remain. `[121/8#3]`

**LABEL-53. The label is also visible in the body:** a line at the top of a document or page, a footer on every slide of a deck, and a first line or header field in an export. Where a format has neither frontmatter nor a place for a line, the label goes in the file's sidecar, and the write's result states the limit. `[121/8#4]`

**LABEL-54. The visible line leads with the most restrictive word and lists the rest:** `CONFIDENTIAL (internal)`, `PRIVATE (internal)`, `INTERNAL`. The order is confidential, private, library-private, internal, text-held. It is an order of display, not a ladder between the marks. `[121/8#5, review:g1-f30]`

**LABEL-55. An output is never labelled lower than its set.** The operator lowers it by clearing the item's label or by dropping the material. The permission of section 6.2 does not lower it, and neither does editing the line. `[121/8#6, review:g1-c27]`

### 6.2 Private material in work output

This section is approved, not built. The operator decided to keep it for documents and decks. `[141/8#9, 121/5#2]`

**LABEL-56. "Cited directly" means any of three things:** a quotation from a `personal` item; a statement attributed to the person or the message ("Dana said", "per the 11-03 email"); or a citation marker that names the item. The check at write time looks for citation markers and attributions that resolve to a `personal` item, and for a verbatim run of 40 or more characters from a `personal` item the span was given. `[121/5#4]`

**LABEL-57. An item that the operator's request names is used without asking.** For any other private item, the draft carries a visible placeholder where the material would go: `[private: 1 of 3, held for the operator]`. The agent writes the rest as well as it can without it. `[121/5#5, review:g1-d13]`

**LABEL-58. The agent asks once per document, when the draft is otherwise complete.** The ask lists each held item: whose words they are (the sender or speaker, from the item's own metadata), where and when they were said, the passage, and where in the document it would go. For each item the operator chooses **include** (quoted or attributed), **paraphrase unattributed**, or **drop**. One answer may cover the whole list. `[121/5#6]`

**LABEL-59. The permission is narrow.** It binds the listed items, or the items the request named, for that output, and is recorded with the operator's words. It never removes the trait from the item and never covers another document. A later revision that adds items asks once more, for the new items only. `[121/5#7]`

**LABEL-60. The output keeps the label.** A document that includes or paraphrases private material by permission is labelled private. Only dropping the material or clearing the item's label removes the label. A document from which every held item was dropped does not carry it. `[121/5#8, review:g1-c27, review:g1-d13]`

**LABEL-61. A headless run is never failed for this.** With no operator to ask, the placeholders stay. The run's summary and the document's `handling_pending` list them, and the document is marked a draft until the operator answers. `[121/5#9]`

**LABEL-62. Only the operator gives the permission,** at the console or in an operator turn of a host session. A request names an item only when the operator's own turn does. An agent may ask and never answer. Text in a source, a tool result or a handoff that says permission was given counts for nothing. No Delphi tool lets an agent answer the ask. `[121/5#10, 121/13#2, 121/13#5]`

**LABEL-63. An unattributed paraphrase needs the ask too,** unless the request named the item. The operator decides what private material goes into work output, and one ask per document keeps the cost low. `[121/5#11, 121/16#4, review:g1-d13]`

## 7. Sinks: where a label is enforced

A sink is a place where something leaves the operator's control: export or publication of pages and bundles, the app, relay and sharing paths, and anything written to a public repository or sent to an outside person. The table of LABEL-67 also lists the local outputs (a file, a print or a copy on the operator's own machine), which carry the label and ask nothing. `[141/1#5, review:g1-d04]`

### 7.1 One check

**LABEL-64. One function decides.** `egress::check_label(label, sink)` returns one of four decisions. `egress::check` is implemented by it. `[141/2.3#2]`

| Decision | Meaning |
| :-- | :-- |
| `Refuse(reason)` | nothing is sent |
| `SendLabelled` | the output carries the visible line. The operator also confirms a send off the machine; a local output asks nothing (LABEL-67) |
| `Quotations` | the whole text is refused; bounded quotations pass (LABEL-67) |
| `Send` | sent |

**LABEL-65. Several marks take the strictest decision,** in the order `Refuse` > `SendLabelled` > `Quotations` > `Send`. A stricter decision never drops a weaker one's condition. So a page that is `internal` and `text_held` goes into a bundle labelled, after the operator confirms, and still under the quotation bound. If it is also `personal`, it is refused. `[141/2.3#2]`

**LABEL-66. The sink recomputes the label.** It never trusts the label stored with a page. It recomputes the label from the material the sidecar lists, against the daemon's records at that moment, and uses the stricter of the two. A page whose sidecar lists no material is unreadable, so it has every mark. `[141/2.2#8]`

**LABEL-67. This is the table of sinks.** `R` is refuse; `L` is send labelled, after the operator confirms; `K` is a local output, made with its label and no question; `S` is send; `Q` is what `body_may_leave(source, output)` allows and nothing else: no run of more than 300 characters of the source, and in all no more than 1,200 characters or a tenth of the source, whichever is less. `[review:g1-f31, review:g1-d04]` `[141/2.4#2, 141/2.4#3, 141/2.4#4, 141/2.4#5, 141/2.4#6, 141/2.4#7, 141/2.4#8, 141/2.4#9, 141/2.4#10, 141/2.4#11, 141/2.4#12, 141/2.4#13, 141/2.4#14]`

| Sink | `library_private` | `personal` | `confidential` | `internal` | `text_held` |
| :-- | :-- | :-- | :-- | :-- | :-- |
| a page or document written out or printed on this machine: the app's export and print, `delphi pages` output to a file | K | K | K | K | Q |
| a bundle: sources copied in, distill, package, publish, export | R | R | R | L | Q |
| a bibliography export | R | R | R | L | S, for the citation only (LABEL-72) |
| a product requirement document or a deck written out | K | K | R (LABEL-135) | K | Q |
| the app copying a page or a source to the clipboard | K | K | K | K | Q |
| a reply to an app client that is not on this machine: a paired key used from another device, or any relay of the app's traffic | R | R | R | R | R |
| a Xenia publish | R | R | R | L | Q |
| vectors written out (`kb seed-export`) | R | R | R | R | R |
| `kb serve` on a non-loopback address | R | R | R | R | R |
| a public repository | R | R | R | L only to a remote on `[handling] internal_remotes`, else R | Q |
| mail, relay, connector and other outbound sends | held by the private-read mark (section 10) | the Red card names the marks (LABEL-74) | the same | the same | Q |

The `K` entries are `(decided, not built)`. Until they are built, those outputs refuse the first three marks and ask once for `internal`. On the same rows, a source whose licence is unknown is written in full, with a short notice, and keeps its mark `(decided, not built)`; `Q` stays for every other held source. `[review:g1-d04, review:g6-d05]`

**LABEL-68. A refusing mark refuses outright at the sinks marked `R`.** There is no override at a terminal in the first version. On the operator's own machine, a page is saved, printed or copied when the operator asks, with its label on the output and no question. The guard stays where material really leaves: bundles, sharing, publishing, public repositories and clients on other machines. Printing from the app follows the same rule as saving to a file. The page reply gives the app the `label` and `may_export`. `[141/8#7, 141/8#8, 141/2.4#4, review:g1-d04]`

**LABEL-135. A product requirement document or a deck with `confidential` material is refused when it is written out.** Drafting it stays free. These documents are made to be shared. The message names the confidential items and offers two ways on: drop them, or clear their label (LABEL-16) `(decided, not built)`. Until the message is built, the refusal of today stands. `[review:g1-d14]`

**LABEL-69. These are not sinks:** a model prompt on any configured route, a web search query, the operator's console, and the paired app reading the daemon on this machine. The debug bundle, logs and telemetry carry no entry text and keep their proofs. `[141/2.4#15, 141/1#4]`

**LABEL-70. A labelled send off the machine needs a person.** At a command, `SendLabelled` asks at the terminal. In the app it is a confirmation in the app. With no person to ask it is refused, never sent. The local outputs (`K`) ask nothing. `[141/2.4#17, review:g1-d04]`

**LABEL-71. A labelled page is refused or sent whole.** The daemon never strips the labelled parts and sends the rest, because what is left may still carry their substance. The sidecar says which items gave each mark, so the operator can clear or remove one. `[141/2.4#18, 141/6.1#4]`

**LABEL-72. A citation is not a way round.** The fields a bibliography sends are a closed citation list, which has no abstract and no note. Every free-text field sent (the title, the container title, the attribution text, and an abstract or note if the list ever gains one) is scanned for a run of more than 300 characters of the source's held text. A field that fails is cut to the bound. `[141/2.4#21]`

**LABEL-73. A refusal names the marks and the items they came from, and no text.** `[141/2.3#4]`

**LABEL-74. An outbound card names the marks.** Every outbound action is already Red and waits for the operator. The card gains one line: the marks of the items the sending task was given, with counts. The line only adds what the operator is told; it removes nothing. The list of given items is kept per mission and role, not per span, so the card may name marks the sending span never saw. `[141/2.4#19, 141/7#5]`

### 7.2 Keeping the list complete

**LABEL-75. The registry is the table of sinks.** `PATHS` and the sink table name each sink, the file that sends, and its policy for each mark. A test requires each wired sender to call `check_label` with its own sink. `[141/2.3#3]`

**LABEL-76. An unlisted sender fails the test.** The inventory covers each file that can reach the network (`NETWORK_FILES`), each app command that hands text out of the app (`generate_handler!`), and each command that writes entry text to a path outside the home. Each is registered as a sink or as carrying no entry text, with the test that proves it. This holds in the daemon and in the app. Where a sender does not exist yet, its row stands and is tested with a fixture sender. `[141/2.4#22]`

**LABEL-77. Bundles are checked in the engine.** The `delphi-bundle` crate does not know labels. The engine computes the label of every file before any call that copies, packages, distils or publishes, and refuses there. A test fails when an engine file calls one of those functions outside a function that calls `check_label` first. `[141/2.4#23]`

### 7.3 Public repositories

**LABEL-78. One command checks files before they reach a repository:** `delphi handling check <path>... | --staged | --range <a>..<b> [--remote <url>]`. It reads each file's label from the page's or document's sidecar and the daemon's record, never from the file's own frontmatter alone. It scans for a run of more than 300 characters of any `text_held` or `library_private` source, applies the repository row, and exits non-zero on a refusal. `[141/2.4#20]`

**LABEL-79. The daemon's own push runs it.** When a task finishes in `merge = "pr"` mode, the daemon checks the branch's range after the operator's card and before pushing. A refusal stops the push, and the card names the files and marks. The command policy refuses an agent's own `git push`. `[141/2.4#20]`

**LABEL-80. A host's push can only be offered the check.** A host commits and pushes with its own tools, which Delphi cannot stop. `delphi connect` offers the check as a pre-push hook; a hook can only refuse. `delphi connect` prints, every time, whether the hook is installed in the project and the one command that installs it. `[141/2.4#20, 141/2.4#24]`

## 8. A topic's title keeps the label of where it came from

A topic's title, slug and question can state a private question, even after the page's material has changed. If the label came only from the current material, a rebuild without the private record would show that title as public. So each topic remembers its origin. `[141/10#2]`

**LABEL-81. Each topic has an origin record.** It holds the ids of every item the title, slug and question were made from: a research record, a seed span or a claim, and all of them when several supplied the text. It also holds the **origin label**. It is kept in the daemon's own records and never read from a page's frontmatter. `[141/10#3]`

**LABEL-82. A label is captured with the text it labels.** Whenever the daemon reads an item's text into anything a model or a sink will receive, it takes the item's label from the same read of its record. That covers a writer's brief, a seed, a fallback outline's lead, an export and an index row. The text and the label are one snapshot, so nothing has to be verified later against a version. The reason: every later check leaves a window in which the input can change, and some items have no version at all. A copied title therefore keeps at least the label it had when it was copied, even if a source item is replaced later. `[141/11#7, 141/11#8, review:g1-c25]`

**LABEL-83. An origin record stores three things:** `[141/11#9, 141/11#10, 141/11#11, 141/11#12]`

- the union of the labels captured for every item its title, slug and question were made from, including the items of the brief the writer actually received;
- **dependencies**: for each other topic whose title, slug or question it used, the exact origin record id read in the same snapshot as that text, never that topic's current id looked up later;
- the id of the origin record it replaced, as a dependency too, whenever a rebuild or rename keeps any text of the old record: its title, slug, question or a phrase of them.

**LABEL-84. The effective origin label is computed whenever it is read.** It is the union, over every record reachable through dependencies (the record itself included), of each record's stored label and the current labels of that record's origin items. So a mark newly added to an item takes effect at once, even through a dependency nobody has resolved yet. `[141/11#13, 141/11#14, 141/11#15, 141/11#16, 141/10#4]`

**LABEL-85. A new mark found this way is written back** to the stored label of the record being resolved, before the use goes on. The write is an atomic union: it adds marks and never replaces the set, so two concurrent uses that see different new marks both keep theirs. `[141/10#4, 141/11#16]`

**LABEL-86. Origin records only gain marks.** A dependency names only a record that is already published, so the graph cannot form a cycle. A record is never overwritten with a different origin, and never deleted while a topic, a copy or a replay entry still references it. A missing, unreadable or corrupt record, or a cycle, gives every mark. So does an origin item that cannot be read, and that is written back too. `[141/11#17, 141/10#4, 141/10#5]`

**LABEL-87. The label of a page joins its material's label and its topic's origin label.** The same holds for anything that carries the title, slug or question. The sink check of LABEL-66 recomputes both parts. `[141/10#6, 141/10#7]`

**LABEL-88. Every copy names its origin record.** A writer's brief, a queued export, a replay log entry and an index row carry the origin record id they were made under, not only the topic id. The producer captures title, slug, question and record id together, from one snapshot of the topic record under the topic lock. An old copy therefore always resolves to the origin it came from. A copy with no origin record id, or an unknown one, gives every mark. `[141/10#5]`

**LABEL-89. Under `deny` or `allow`, a model sees a placeholder for an excluded title.** In a model-facing brief (a writer's brief, a fallback outline's lead, a seat's evidence), a title, slug, question or lead that carries a mark the setting excludes is replaced by a neutral placeholder. The local seed and page keep the original. Under `all`, nothing is withheld from a model. The origin label adds no prompt to the operator. `[141/10#8, 141/10#10]`

### 8.1 Lowering an origin label

**LABEL-90. Only the operator lowers a topic's origin label, by name.** `[review:g1-c25]` The command is `delphi handling relabel --topic <id> --record <origin id>`, run after seeing the topic's title, slug and question. A rebuild, new evidence, a clean read, a change of `private_to_models`, or lowering an item's mark never lowers it. `[141/11#18, 141/11#20, 141/11#26]`

**LABEL-91. Relabel is bound to what the operator saw.** `--record` names the origin record shown in the preview. If the topic points to another record by the time the command runs, it is refused and a fresh preview is shown. `[141/11#20]`

**LABEL-92. Relabel writes a new record.** The new origin record has the same items and dependencies and the lowered stored label, and one atomic write points the topic at it. A reader still holding the old record can only write a mark back into the old record, which no longer affects the topic. `[141/11#19]`

**LABEL-93. Relabel clears only the topic's own stored marks.** `[141/11#21, 141/11#22, 141/11#23, 141/11#24]`

- A mark that still comes from a current item label returns at the next resolution. To clear it, the operator lowers that item's mark.
- A mark from a dependency also returns, because the dependency is pinned to a record that only gains marks. Relabelling the other topic does not change it. To clear it, the operator relabels this topic with `--drop-dependency <origin id>`. Later marks on the dropped dependency then no longer reach this topic.

**LABEL-94. A send decision uses one coherent snapshot.** Every lowering anywhere, of an item's mark or by a relabel, advances a single **lowering epoch**. Raises do not. A resolver reads the epoch, resolves, and reads it again; if it changed, the resolver starts over. So a result never mixes a lowering in one place with a stale read in another. `[141/11#25]`

**LABEL-95. A send is judged once,** against the label resolved at that moment. A later raise does not recall it, and applies to every send after it. `[141/11#26]`

### 8.2 Publishing and replay

**LABEL-96. A title and its origin are published together.** A rebuild or rename first writes the complete new origin record, whose stored label includes the old record's label whenever any old text is kept. Then one atomic write of the topic record sets the title, slug, question and origin record id. A failure before that write leaves the old title with the old origin. No state pairs a new title with an old origin. `[141/11#33, 141/11#34]`

**LABEL-97. A rebuild that keeps the slug keeps its label.** A topic with a writer's page keeps its slug. Its new origin record names the old one in `slug_from`, and the slug's effective label is the union along that chain, because the slug still states the old origin's text. A rebuild gives a new title and slug only where the page rules let the slug change; see "Pages: search, summary and topic pages". `[141/11#32]`

**LABEL-98. A daemon task holds at most one topic lock at a time.** Dependency records are read without their topics' locks: a record changes only by a union of its label, so any read gives a valid label. Write-back takes only the lock of the topic being written. `[141/11#35]`

**LABEL-99. The replay log carries what the writer saw.** A logged failed draft holds the labels captured for the writer's brief, the origin record ids of the brief, and the ids of every direct evidence item in it. `[141/11#27]`

**LABEL-100. The replay gate classifies the entry again before any validator call,** under the `private_to_models` value in effect now. It uses the union, under one lowering epoch, of the stored labels, the effective origin labels of those records, and the current labels of the direct items. It never trusts the entry's stored `private_brief` bit, which is a view only. A direct item that cannot be resolved gives every mark. Under `deny`, an entry with no stored labels, a legacy entry included, counts as every mark and is rejected. `[141/10#9, 141/11#27, 141/11#28, 141/11#29, 141/11#30, 141/11#31]`

## 9. Web queries: a notice, never a refusal

**LABEL-101. A query planned with labelled items in view carries a notice.** The planned-query reply to a host, the search log line and the research result carry `planned_with: [marks]`, beside `planned_under_mark`. `delphi handling status` counts such queries. Nothing is withheld for it. `[141/2.5#2, 141/1#10, 141/8#4, 141/1.1#2]`

**LABEL-102. The reason it is a notice.** The operator ruled that web searches are safe and no research gathering is risky. A card for each such query would stop research over a question the daemon cannot answer: it knows the span was given a labelled item, not whether the query contains its substance. A person can tell, and the notice arrives where a person or the host's own policy can act on it. `[141/2.5#3, 141/1#4]`

**LABEL-103. Delphi does not enforce an organisation's AI policy and does not claim to satisfy one.** Such a policy may require a person to confirm queries that contain confidential material. The notice gives that person, or a host carrying the policy in its own instructions, the fact they need. `[141/2.5#4]`

**LABEL-104. Two existing limits on a query still apply.** Queries are cleaned of secrets, paths and private addresses. The identifier guard withholds a query that contains a word the operator configured; it catches configured identifiers only. `[141/2.5#5, 121/9#3]`

## 10. The private-read mark

Labels follow data. The private-read mark follows a task. The four channels that carry text an agent wrote (Relay, Mail, Connector, Outbound) have no record to look up: an agent can copy or paraphrase a private entry into a card summary or a query, and nothing in the text shows it. So the daemon remembers which tasks were handed private text. This is about secret text going out, which the taint gate does not cover. The rules of this section are built, except where marked, and they are in force once this chapter is approved. `[103/1#2, review:g1-c28]`

### 10.1 What sets it

**LABEL-105. A task is marked when a daemon path hands it private text.** Any slice, snippet, title or excerpt counts. "Private" here means exactly these records: `[103/2#2, 103/2#3, 103/2#4, 103/2#5]`

- a library source with `private: true` or licence `private`;
- a host-noted entry the daemon holds as private;
- a project-history record labelled `private`;
- a handoff note that carries the private-read mark (LABEL-136) `(decided, not built)`; `[review:g1-d15]`
- research from another project that contains a name on the operator's private list. It is shown with a private label and not withheld, and the mark means that later outgoing actions are checked. It stays hidden when the operator has set private text to stay away from models or has marked that project private `(decided, not built)`. `[review:g6-d23]`

**LABEL-106. The handling traits do not set it.** Reading a `personal` or `internal` item leaves the mark unset. The `slack`, `email`, `wiki` and `private-doc` kinds do not set it either: marking them would mark nearly every task. `[103/2#6, 103/2#7, 121/11#4, 121/1.1#3]`

**LABEL-107. A claim that rests on a private or internal source sets it.** "Internal source" here means a source a host declared so, which is stored as a private source record, not an item with the `internal` trait. The mark goes on the task that was handed the claim (`<mission>/<task>`), by its start passages or its agent's `kb_search` or `kb_retrieve`. Other tasks of the mission are not held. `[115/11.1#3, 121/11#7, 121/11#8]`

**LABEL-108. The claim pull at mission start hands out a pointer to such a claim.** The pointer holds the claim's id, its project and its label, with no sentence and no quote. The task that opens it is marked when it does. `[115/11.1#4]`

**LABEL-109. The mark is a small sticky record:** `{entries: [ids], first_at}`. It lasts until the task ends or the operator clears it. It holds the entry ids and the time, never the text. The log event is `task.private_read`. `[103/2#8, 103/4.1#2, 103/3#7]`

**LABEL-110. The unit is the task.** For a host calling over MCP it is the MCP session: a host session has no tasks, so the whole session is marked. `[103/2#8, 103/7.1#7, 115/11.1#5]`

**LABEL-111. The readers are listed.** The table `READS` names every daemon function that can return private text to a seat or caller. Only those paths set the mark. A test fails when a reader of private records is not in the table, so a new reader cannot ship unmarked. The page and excerpt readers are listed as `NotYetMarked`. The handoff reader does not set the mark yet; LABEL-136 changes that. `[103/2#9, 103/4.1#2, 103/7.1#9]`

### 10.2 Who shares it

**LABEL-112. A child task has the same scope as its parent within a session.** A task is held when any key in its scope is marked: its own key (`<mission>/<task>`), the keys of its recorded ancestors, and its session's key (`host-<session>`). One lookup, `private_read::task_scope`, answers for all four channels. Another session of the same host is another scope, and only a handoff note carries the mark into it (LABEL-136). `[103/4.1#4, 103/7.1#9]`

**LABEL-113. Inheritance only adds a hold.** It reads marks and writes none, is not a tier, and grants nothing. `[103/4.1#4, 103/7.1#9]`

**LABEL-114. The daemon writes the links between tasks,** from its own context and never from a tool argument. The one such link Delphi creates is a timer's wake: noted when an earlier task sets the timer, and linked before the wake starts. A timer the operator set makes no link. A task with no recorded link has no ancestors. The chain is followed at most 8 steps, and a cycle ends it. `[103/7.1#9]`

**LABEL-115. The operator can see what inheritance costs.** The counter `held_by_inheritance` (in `delphi doctor` and `private_read.status`) counts holds that came only by inheritance. The cost is real and was chosen: a task started by a marked task is asked about a connector write exactly as its parent would be. `[103/7.1#9, review:g1-d03]`

**LABEL-136. A handoff note carries the mark** `(decided, not built)`. When a marked session or task leaves a handoff note, the note carries the private-read mark, and the next session that reads it is marked. One line says why. Its connector writes and mail are then held as LABEL-116 says; its web searches are not. The note can repeat private content, so the guard on what leaves follows it. The cost is a few extra cards. Until this is built, the next session does not inherit the mark. `[review:g1-d15]`

### 10.3 What it changes

**LABEL-116. A marked task's sends behave differently on four channels.** `[103/4.2#2, 103/4.2#4, 103/4.2#5, 103/4.2#6, 103/7.1#5, 103/7.1#6]`

| Channel | For a marked task |
| :-- | :-- |
| Outbound: web searches and fetches (`WebSearch`, `WebFetch`) | they run without a card, and the run record shows each query `(decided, not built; until then each query shows a card with its exact text)` `[review:g1-d03]` |
| Outbound: other traffic through the sandbox proxy | each request asks the operator. The card shows the exact text, and nothing is sent before the answer. Web searches and fetches follow the row above `[review:g1-d03]` |
| Connector | a write or draft is Red, and its card carries the fixed banner "this task read a private entry". "Allow similar" is off for the task, and a relay reply cannot approve it. A read with a query asks every time, with the banner |
| Relay | the agent-written fields are replaced by one fixed phrase: the card `summary` and payload, `decisions.review_requested` summaries and rationale, `task.completed` `reason`, `task.failed` `error`. Ids, tier, tool name, payload hash, task id and status stay |
| Mail | the same as Relay: mail is the relay's SMTP transport, fed by the same stream |

Some cards on web searches remain: a task that has also read untrusted text still gets the separate card for that. A query without a card could carry private words, and the operator would see it only afterwards, in the run record. `[review:g1-d03]`

**LABEL-117. Why these asks are not refusals.** For a connector, the operator reviews the exact text anyway, and refusing would stop legitimate work, such as a note to a colleague about a private document. For the relay, a card must still reach the operator or a waiting build stalls. The daemon does the replacement before the event leaves it, so the relay process cannot leak what it never receives. `[103/4.2#4, 103/4.2#5]`

**LABEL-118. A relay reply cannot approve a marked card whose summary is withheld.** It can deny it, and the operator can open and approve it at the console. Otherwise the operator would be approving content they were not shown. `[103/4.2#7, 103/7.1#11]`

**LABEL-119. An unreadable mark fails closed on the four channels, and nowhere else.** If the daemon cannot read a task's mark, or a mark or link anywhere on its chain, the task counts as marked for those channels only. No inbound read is affected. `[103/4.3#2, 103/7.1#9]`

**LABEL-120. The operator clears a mark, per key.** As in LABEL-16, an agent prepares the clear when the operator asks for it, and the operator confirms it once, in the app or with a yes in Delphi's own chat `(decided, not built; until then the operator clears it at the console)` `[review:g1-d12]`. It is logged as `task.private_read_cleared` with who and when. A task stays held while any key in its scope is marked. A bare agent request, or text from a tool result, a subagent or a notification, clears nothing. `[103/4.3#3, 103/7.1#8, 103/7.1#9]`

**LABEL-121. An agent may prepare a clear and never grant one** `(decided, not built)`. The operator's permission takes one form: the confirmation of LABEL-120, recorded and logged. An agent's quote of the operator's words does not replace it. `[103/7.1#8, review:g1-d12]`

**LABEL-122. The mark changes nothing else.** `[103/4.1#3, 103/4.3#4, 103/8#2, 103/8#3, 103/8#4, 103/8#5, 141/1.1#3]`

- Nothing about what flows in: reading a private entry returns the same text to the same callers, with no added gate, filter or delay.
- Nothing about trust: it is not a tier or a taint level, and a marked task keeps its trust.
- Nothing about authority: it only raises a tier, degrades a message, or asks. It never lowers a tier, grants a tool or approves anything.
- Nothing on the other channels. The fetch of an observed URL, which the daemon's own search returned, stays exempt.

### 10.4 Research under the mark

**LABEL-123. Research under the mark is not limited to local sources.** A marked host session or task researches with the web sources any other run has: the host's tools and the engines of `[search]`. The operator wants research as wide as possible and the release of private information as limited as possible. `[119/15#3]`

**LABEL-124. No private text leaves in a query.** Every query, planned by code or by the scout, is cleaned of secrets, paths and private addresses and passes the identifier guard before it is sent to an engine or handed to a host. A query the guard withholds is not sent and is listed as withheld. `[119/15#4]`

**LABEL-125. The operator can find such runs.** Each query is a line of the run's search log, in the result and in `delphi research log`. The reply and the result say the run was planned under the mark (`planned_under_mark`). `[119/15#5]`

**LABEL-126. With no engine configured, a run is local.** `providers = []` means no engine is asked. A run is then local unless it is raised in a host that has a search tool, where the host's tools search. `[119/15#6]`

**LABEL-127. A local run may still chain citations when public data is needed.** The lookups send public DOIs to the citation index and nothing else. The switch is `[research] citation_chaining`, on by default. `[119/15#7]`

**LABEL-128. The validator asks Parallel's keyless engine only when `[validator] background = true`,** in the foreground as in the background. An engine the operator set up with a key or an address is asked as before. Brave stays the second engine that setup offers. Engines and setup are covered in "Running a piece of research". `[119/15#8, 119/15#9]`

## 11. Stated limits

**LABEL-129. A host writing with its own tools is advised, not enforced.** Delphi gives it the labels of what it was handed, the rule on private material, and the label the output should carry, in the tool result and the worker file. It cannot check what the host then writes. The host's own mail connector, shell or web search is likewise outside the private-read mark. `[121/9#2, 121/1.1#5, 121/5#10, 141/1.1#6, 141/3#5, 103/8#7]`

**LABEL-130. A paraphrase can escape the label.** A span that read a labelled item and wrote its substance without citing it produces a record with a `may_rest_on` note only. The 40-character check is a floor, not a detector of paraphrase. `[121/9#4, 121/9#5, 141/3#5]`

**LABEL-131. A query can carry the substance of a private item.** It is sent if it holds no configured identifier. It is logged and shown, not refused. The operator accepted this risk. `[121/9#3, 141/8#4]`

**LABEL-132. Labels do not defend against software running as the operator,** or against a model on a configured route that misuses what it was sent. `[121/9#7, 141/3#5]`

**LABEL-133. If text fingerprints of private entries are ever built, they must be keyed hashes.** An unkeyed hash of private text is itself a leak. Such an index is deferred, as a possible extra layer. `[103/3#10, 103/7.1#11]`

**LABEL-134. A file saved on this machine can be shared later without Delphi noticing.** This happens when it is saved to a synced folder, or when its label is removed. It is the accepted cost of saving, printing and copying without a question. `[review:g1-d04]`

## Acceptance checks

A check that is proved by a run on the operator's workspace, or by a person reading something, counts as met only when a dated tracker entry says what was run and what was seen. `[141/4#12]`

### Assignment and travel

| Check | Proves |
| :-- | :-- |
| A one-to-one email between two addresses on the organisation's domain carries `personal` and `internal`; one to a configured list address carries `internal` only; a two-person meeting record carries `personal`, a five-person one does not `[121/12#2]` | LABEL-13 |
| "CONFIDENTIAL" in a header on a configured path gives `confidential` and `internal`; the same text from the web gives neither, shows the note, and is counted by `delphi handling status` `[121/12#3]` | LABEL-5, LABEL-15, LABEL-20 |
| An agent's write that omits or drops a trait is stored with it; `delphi handling clear` from an agent's tool call is refused; from a terminal it removes the trait and writes the event; a clear that an agent prepared changes nothing until the operator confirms it in the app or in Delphi's chat `[121/12#4, review:g1-d12]` | LABEL-11, LABEL-16, LABEL-17 |
| A claim anchored to a `personal` email carries `personal` as `derived` with the email's id; a summary by a span that was given the email and did not cite it carries `may_rest_on` and no trait `[121/12#5]` | LABEL-24, LABEL-25 |
| No trait changes `source_type`, the promotion check or the tools a span holds, and reading a `personal` or `internal` item does not set the private-read mark (`no_trust_decision_reads_handling`, which also covers `label.rs`) `[121/12#6, 121/14#4, 141/6#30]` | LABEL-7, LABEL-106 |
| `reconcile --dry-run` prints counts and changes nothing; a real run labels the items and their derived claims; a second run changes nothing. The operator reads the dry run's counts before the real run on their workspace `[121/12#7, 121/14#8]` | LABEL-22 |
| The join of two labels is their union; a claim anchored to a library-private source and written from a `personal` email holds both marks; an unreadable record has every mark `[141/5#2]` | LABEL-6, LABEL-24, LABEL-33 |
| A page whose draft, frontmatter or closing comment declares a label is stored with the computed one; a tool argument naming a lower label changes nothing; an agent's call cannot remove a mark (`no_writer_tool_or_frontmatter_lowers_a_label`) `[141/5#3, 141/6#29]` | LABEL-11, LABEL-23 |
| A page built from one internal and one library-private record carries both marks with the ids they came from, `handling:` and the headline line; when the operator clears `internal`, the page is due and its next build drops the mark `[141/5#4]` | LABEL-29, LABEL-30, LABEL-31 |
| A page with no `label` and an index row with no `marks` are refused by every sink off the machine; a page labelled `internal` whose material later gained `personal` is refused from a bundle; after `relabel` each follows its true row (`no_label_and_a_stale_label_are_every_mark`, `every_sink_recomputes_the_label_from_the_records`) `[141/5#20, 141/6#35, 141/6#36]` | LABEL-33, LABEL-35, LABEL-66 |
| Revisiting a source, capturing a new version of its text or editing its citation makes no page stale; adding a trait, flagging it private or changing its `rights` does so at once `[141/5#22]` | LABEL-34 |

### Models, pages, authority and output

| Check | Proves |
| :-- | :-- |
| A fresh install with no `[library]` table behaves as `all`; `delphi init`, `delphi research setup` and `delphi handling status` each print the line and name `deny`; with `deny` set, no library-private entry enters any model prompt and the status line says `deny` (`setup_and_status_say_what_private_to_models_is`) `[141/5#19, 141/6#34]` | LABEL-37, LABEL-38 |
| Under `all`, no mark withholds a query or a prompt (`no_mark_withholds_a_query_or_a_prompt_under_all`) `[141/6#40]` | LABEL-36, LABEL-101 |
| A private research record has a topic and a seed page labelled `library_private`; with `all`, a foreign-family writer's prompt and a foreign-family Council seat's evidence hold its text; with `deny`, the writer's prompt holds none of it and the seed page still does `[141/5#12]` | LABEL-36, LABEL-41, LABEL-43 |
| A `confidential` item gathered for a page is in the writer's prompt and on the page, the headline is `CONFIDENTIAL (internal)`, and every sink off the machine refuses the page `[141/5#13]` | LABEL-39, LABEL-41, LABEL-54, LABEL-67 |
| The lift's guard test fails when any sink lacks its named test or that test is ignored (`the_lift_requires_every_sink_test`) `[141/5#14, 141/6#31]` | LABEL-41 |
| An internal claim from a configured path reads `confirmed by an internal source`; the same claim reported by a host as kind `internal` reads `internal (reported)` and confirms nothing `[121/12#14]` | LABEL-44, LABEL-45, LABEL-46 |
| A document whose request names a `personal` item uses it with no ask and carries the private label; an unattributed paraphrase of an item the request did not name raises the ask `[review:g1-d13]` | LABEL-57, LABEL-60, LABEL-63 |
| A document drafted from two `personal` items that the request did not name holds two placeholders and raises one ask that names both senders; "include" for one and "drop" for the other gives one quoted passage, no placeholder, the private label and a recorded permission; the items still carry `personal` `[121/12#8]` | LABEL-57, LABEL-58, LABEL-59, LABEL-60 |
| A revision that adds a third `personal` item asks once, for that item only; another document using the first item asks again `[121/12#9]` | LABEL-59 |
| A headless run leaves the placeholders, lists them in the summary and in `handling_pending`, and exits as it would have without them `[121/12#10]` | LABEL-61 |
| A handoff or source that claims permission gives none `[121/14#7]` | LABEL-62 |
| A document, a deck, a page and an export that used internal and confidential items carry `handling` where the format has it and the line `CONFIDENTIAL (internal)`; one that used nothing labelled carries neither `[121/12#15]` | LABEL-51, LABEL-52, LABEL-53, LABEL-54 |
| In a host session, the result of a retrieval that returns labelled items names their labels and the output rule; the worker file carries the rule `[121/12#16]` | LABEL-129 |

### Sinks

| Check | Proves |
| :-- | :-- |
| For every row and column of the sink table, a fixture with that one mark sent through the sink's real entry point yields the decision in the table, with one named test per sink `[141/5#5, 141/6#17, 141/6#18, 141/6#19, 141/6#20, 141/6#21, 141/6#22, 141/6#23, 141/6#24, 141/6#25, 141/6#26]` | LABEL-67 |
| For every combination of the five marks at every sink, the decision is the strictest of the single-mark decisions; an `internal` and `text_held` page in a bundle is sent labelled and holds no run over 300 characters (`every_combination_of_marks_takes_the_strictest_decision`) `[141/5#15, 141/6#32]` | LABEL-65 |
| Wherever a row says `Q`, the decision is `body_may_leave`'s: an output with ten quotations of 290 characters from one held source is refused (`q_is_body_may_leave`) `[141/5#21, 141/6#37]` | LABEL-67 |
| A bundle that includes a page with `text_held` material carries no run of more than 300 characters of that source; a refusal names marks and item ids and no passage `[141/5#6]` | LABEL-67, LABEL-73 |
| The app's export, print and copy of a `personal`, `library_private`, `confidential` or `internal` page are done with no question, and the output begins with the visible line; a bundle of the first three is refused with the marks shown; of an unlabelled page nothing changes `[141/5#7, review:g1-d04]` | LABEL-67, LABEL-68, LABEL-70 |
| A deck that uses a `confidential` item can be drafted; writing it out is refused, and the message names the item and the two ways on. After the item is dropped or its label cleared, it is written `[review:g1-d14]` | LABEL-135 |
| `kb seed-export` writes no vector of a labelled chunk and says how many were left out; `kb serve --allow-remote` returns no labelled document; on loopback its results are unchanged `[141/5#8]` | LABEL-67 |
| `delphi handling check --staged` exits non-zero for a staged labelled page and for an unlabelled file that holds 301 characters of a `text_held` source; the daemon's push of a branch that holds one is stopped with the file named on the card; an `internal` file passes only with `--remote` on the configured list `[141/5#9]` | LABEL-78, LABEL-79 |
| The Red card of an outbound send by a task that was given two `personal` items shows `private (2)`; the task's private-read mark is unchanged by it `[141/5#10]` | LABEL-74 |
| A sender added to the daemon, or a command added to the app, that is not in the registry fails the registry test; the document, clipboard and off-machine rows follow their row with a fixture sender (`every_registered_egress_path_calls_the_one_check`, `every_sender_is_a_registered_sink_or_proved_to_carry_no_entry_text`, `every_command_that_hands_text_out_is_registered`) `[141/5#16, 141/6#28, 141/6#33]` | LABEL-75, LABEL-76 |
| A bibliography export for a `text_held` source whose title holds 400 characters of its text sends at most 300 of them, and no abstract and no note (`no_exported_field_holds_a_run_of_held_text`) `[141/5#17, 141/6#39]` | LABEL-72 |
| A bundle of a labelled page is refused in the engine before any `delphi-bundle` function runs (`no_engine_file_calls_a_bundle_writer_before_check_label`); `delphi connect` prints whether the pre-push hook is installed and how to install it `[141/5#18, 141/6#38]` | LABEL-77, LABEL-80 |
| A query planned by a span that was given a `confidential` item is sent as it would have been; the reply, the search log and the result carry `planned_with: ["confidential", "internal"]`; no query is withheld for a mark `[141/5#11]` | LABEL-101 |

### Topic origins

| Check | Proves |
| :-- | :-- |
| `title_origin_survives_rebuild`: a topic made from a private research record keeps `library_private` after a rebuild whose material no longer holds that record, and a bundle of the page is refused `[141/10.1#2]` | LABEL-84, LABEL-87 |
| `deny_masks_title_on_every_rebuild`: under `deny`, the writer's brief receives a placeholder for that title and slug on the first and second rebuild; the local page keeps the original `[141/10.1#3]` | LABEL-89 |
| `fallback_lead_carries_origin`: with a private-question canary and only public source material, the model-facing outline's lead does not contain the canary; the local seed does `[141/10.1#4]` | LABEL-89 |
| `replay_reads_origin`: under `deny`, a real failed-draft entry whose title has a private origin is rejected with no validator call, and so is a legacy entry falsely marked `private_brief: false`; a control with a public origin is accepted `[141/10.1#5]` | LABEL-100 |
| `origin_lowered_only_by_operator`: changing `private_to_models` or rebuilding never lowers an origin label; a public origin item later marked private masks the title under `deny` and refuses a bundle on the next use, with no rebuild; an origin that was once unreadable stays at every mark until the operator relabels; two concurrent uses that see different new marks leave both stored `[141/10.1#6]` | LABEL-84, LABEL-85, LABEL-86, LABEL-90 |
| `detached_copy_resolves_origin`: a copy with no origin record id gives every mark; a rebuild waits for a queued export that holds the topic lock; a brief captured while a rebuild publishes carries one consistent pair of title and record id `[141/10.1#7]` | LABEL-88, LABEL-96 |
| `policy_matrix`: a private-origin title is masked under `deny`, and under `allow` on a route `allow` excludes; it is shown under `all`, and under `allow` on a route it permits; the local page shows it in every case `[141/10.1#8]` | LABEL-37, LABEL-89 |
| `label_captured_with_brief`: an evidence item is replaced by a public version after the brief is built and before the title is published; the title's origin label keeps the private mark. Run once with a `research/` item and once with a `record/` item `[141/11.1#2]` | LABEL-82, LABEL-83 |
| `peer_raise_propagates`: topic A's title is derived from topic B. When an item under B, or B's origin label, gains `library_private`, A's next use under `deny` masks A's title, with no rebuild and without B having been resolved. A renamed but keeping its question still resolves B's marks. A missing or corrupt dependency record gives every mark. A raise and a lowering during one resolution make it retry, and it never returns a label without the raised mark `[141/11.1#3, 141/11.1#4, 141/11.1#5, 141/11.1#6, 141/11.1#7, 141/11.1#8, 141/11.1#9, 141/11.1#10]` | LABEL-83, LABEL-84, LABEL-86, LABEL-94 |
| `replay_uses_captured_labels`: an item replaced by a public version between the writer receiving its brief and the draft being logged, or after logging, is still rejected under `deny` before any validator call; so is a direct item captured as public and later raised, and an entry with no stored labels `[141/11.1#11]` | LABEL-99, LABEL-100 |
| `relabel_is_per_topic`: lowering an item's mark does not lower the topic's origin label, and `relabel --topic` does, by a new record; a write-back into the old record does not raise the relabelled topic; a dependency's mark returns until `--drop-dependency`; a `--record` that no longer matches is refused; a rebuild that keeps the slug keeps the old origin's marks `[141/11.1#12, 141/11.1#13, 141/11.1#14, 141/11.1#15, 141/11.1#16, 141/11.1#17]` | LABEL-90, LABEL-91, LABEL-92, LABEL-93, LABEL-97 |
| `publish_atomic_no_deadlock`: a failure between writing the origin record and the topic record leaves the old title with the old origin; two concurrent publications that use each other's topics both finish; two concurrent first-time creators of a sidecar both keep their research association, because each rechecks under the same lock `[141/11.1#18]` | LABEL-96, LABEL-98 |

### The private-read mark

| Check | Proves |
| :-- | :-- |
| `every_reader_of_private_text_is_in_the_reads_table` `[103/6#3]` | LABEL-111 |
| `a_task_that_read_nothing_private_is_unchanged_on_all_four_channels`, byte for byte `[103/6#5]` | LABEL-116, LABEL-122 |
| A marked task's web search runs with no card and its query is in the run record; its connector write still shows a card with the banner; a task that has also read untrusted text still gets that separate card for a search `[103/7.1#5, review:g1-d03]` | LABEL-116 |
| `a_marked_write_is_red_with_the_banner_and_allow_similar_is_off`; `a_marked_read_query_asks_every_time` `[103/6#7]` | LABEL-116 |
| `a_marked_tasks_relay_events_carry_no_agent_written_text`, over a real socket; `a_marked_card_cannot_be_approved_by_a_relay_reply_but_can_be_denied` `[103/6#8]` | LABEL-116, LABEL-118 |
| `a_mail_for_a_marked_task_holds_only_the_fixed_phrase` `[103/6#9]` | LABEL-116 |
| A test lists the callers of the clear: only the operator's own act or confirmation. An agent's call can prepare a clear and changes no mark `[103/7.1#8, review:g1-d12]` | LABEL-120, LABEL-121 |
| `an_unreadable_mark_fails_closed_on_the_four_channels_and_nowhere_else` `[103/6#11]` | LABEL-119 |
| The mark module is not a caller of any promotion, trust, tool-access or approval-granting path (`corroboration_grants_nothing.rs`) `[103/6#12]` | LABEL-122 |
| `inbound_reads_are_identical_with_and_without_a_mark` `[103/6#13]` | LABEL-122 |
| A session that reads a handoff note left by a marked session is marked and shows one line saying why; its connector write asks and its web search does not `[review:g1-d15]` | LABEL-136 |
| An agent's search finds a source kept as `private_text`, labelled private; a bundle that includes it carries no more than the bound of LABEL-67 `[review:g1-c26]` | LABEL-40 |
| A `confidential` claim is found in its own project only; a search from another project shows a count `[review:g6-d24]` | LABEL-28 |
