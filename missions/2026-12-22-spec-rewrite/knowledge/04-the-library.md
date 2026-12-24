---
id: rewrite-the-library
title: "The library: sources, captures and pictures"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, knowledge]
---

# The library: sources, captures and pictures

The library is where Delphi keeps the material its knowledge comes from, on the operator's own machine. The scout, the validator, the page writer and the operator all use it. A team can only trust shared knowledge when a person can go back to the original, so the library keeps the original material, the small statements drawn from it, and the exact passages that connect the two.

Terms used in this chapter:

- **Source:** an original (a web page, a paper, a file), kept whole, as excerpts, or as a pointer, with its citation.
- **Capture:** one version of one source, as it was read on one occasion.
- **Pointer:** a source held as citation, hash and date only, with no text.
- **Excerpt:** a quoted passage of a source, kept with its place in the source.
- **Claim:** a short statement with a status and dates, which points into sources.
- **Anchor:** the exact place in a source that a claim points to.
- **Origin:** an independent publisher of a fact. Corroboration counts origins.
- **Held text:** the whole text of a page for which no licence was found, kept for local reading only.
- **Private source:** a source that never leaves the install.
- **Host:** the tool the operator works in, such as Claude Code. A host can hand Delphi text it has read.

The parts fit together like this. A page is captured, its text is kept in a cache or under its licence, and a short summary is written. Claims are anchored into the text. Later checks notice when the source changes, disappears or is retracted. One check decides what may leave the machine.

Neighbouring chapters hold the rest: how research runs (*Running a piece of research*), which sites may be reached (*Reaching sources: connectors, triage and failed fetches*), what makes a claim validated (*The validator and the confidence ladder*), how pages are written (*Pages: search, summary and topic pages*), and how the index ranks results (*Search and retrieval*).

## The store and its three layers

**LIB-1. One library per install.** The library is one store, `$DELPHI_HOME/library/`, with `sources/`, `claims/` and `pages/`. It is content-addressed, so the same page captured twice is stored once. `[055/2#6, 055/13#7]`

**LIB-2. Shared by scope, not by copying.** Every workspace sees the library through the knowledge base, where it is indexed, searched and ranked like other material. Nothing is copied per mission or per workspace. Each claim's scope (personal, project, team or org), together with the zone and taint rules, decides which workspaces and missions can see it. The default scope is the workspace's team. `[055/2#6, 055/5#5, 055/13#7]`

**LIB-3. Three layers.** `[055/2#3, 055/2#4, 055/2#5]`

| Layer | What it is | Who writes it | Trust |
| :-- | :-- | :-- | :-- |
| Source | the original, whole, as excerpts or as a pointer, with metadata | the daemon, from a fetch or an operator's addition; also a host's handed-over text (LIB-31) | untrusted, labelled *not validated*. Exception: a source from an added bundle reads *validated, vouched by <org>* (LIB-127) |
| Claim | a small statement with status, kind, dates, scope and anchors | capture on contact, the validator, the operator | by its status. Only the validator or the operator moves a claim to *validated* |
| Page | a generated, readable view over claims, linked to them | the daemon renders it; a model may draft the wording and a check enforces the links | never a source of truth; it shows the status of what it cites |

**LIB-4. The library cannot raise its own trust.** Sources are untrusted and tainted. Agents are given pointers, and the content opens only in a read-only, tainted span. Titles and snippets never appear as prose in an untainted span. Nothing in the library's own content can raise its trust. `[055/0#2, 055/10#2, 055/10#5]`

**LIB-5. Licence rules here are engineering policy, not legal advice.** An operator or organisation with stricter rules sets them in config, and the stricter rule wins. Whether keeping a given text is lawful is not something code decides. Where licence terms or an employer's policy bear on keeping text, that is a question for counsel, and `[library] unknown_licence` can be lowered at any time. `[055/1.1#2, 118/0#2, 142/0#2, 142/3#8, 142/7#10]`

**LIB-6. The folder of a source.** Each source has the folder `library/sources/<id>/`. `<id>` is a short, stable id made from the canonical URL or identifier, not from the content, so a source keeps its id across versions. `[055/3.2#2, 142/2.1#2]`

| File | Holds |
| :-- | :-- |
| `source.md` | the text as generated Markdown, never edited; only where text is kept |
| `raw`, `capture.json` | the bytes and the capture record (LIB-25) |
| `meta.json` | the citation and Delphi's fields (LIB-14, LIB-15) |
| `excerpts.json` | zero or more excerpts |
| `summary.md`, `summary.json` | the summary (LIB-66) |
| `assets/` | pictures and attachments, for a full capture |
| `versions/<n>/` | earlier captures in the same shape, with a change note |

`[055/3.2#2, 142/2.1#2, 142/2.6#4]`

## Capturing a source

### How much is kept

**LIB-7. Three capture levels.** `[055/3.1#3, 055/3.1#4, 055/3.1#5, 055/13#2]`

| Level | What is stored | When |
| :-- | :-- | :-- |
| full | the whole text as Markdown, its images and assets, and the hash of the original bytes | trusted sources whose licence allows it; schematics and detailed instructions; significantly unique details from a verified source; works out of copyright; the operator's own and an organisation's own specs and documentation |
| excerpts | one or more quoted passages, each with a locator, and the full citation | other material worth keeping, such as restricted licences, a great author's insight, or a source cited more than once |
| pointer | the citation, the hash and the retrieval date, with no text | very large sources, or sources cited once |

What happens to a source whose licence is unknown is set by LIB-19.

**LIB-8. A full capture is not bound by the excerpt limits.** Those limits exist for restricted material and quotation. A book, a specification or a long document has to be kept whole to be useful for browsing, validation and retrieval, so full capture has its own, much larger budget (LIB-17). `[055/3.1#6, 055/13#3]`

**LIB-9. Licence classes.** `[055/3.3#3, 055/3.3#4, 055/3.3#5, 055/3.3#6, 055/3.3#7, 055/3.3#8, 055/13#2]`

| Class | Examples | Capture | In a bundle |
| :-- | :-- | :-- | :-- |
| open, attribution | CC BY, CC0, public-domain works | full | full text and images, with `attribution_text` |
| open, share-alike | CC BY-SA (Wikipedia) | full; a page that quotes it substantially carries the same licence note | full text, with the share-alike note |
| public domain, recorded basis | Project Gutenberg, public archives | full | full text |
| own or organisation | the operator's specs, an org's documentation, proprietary definitions (`internal`) | full | yes, internal by default; publishing outside the org is the operator's confirmed judgement |
| restricted, quotation | all rights reserved, unknown | excerpts within LIB-46, or as LIB-19 sets | an unknown licence alone only warns (`source-licence`, when the bundle is `public`). Long passages of held text are refused (LIB-118) |
| private archival, flagged by the operator | schematics, instructions or unique details whose licence does not permit copying | full, for the operator's own use, flagged `private` | never: not in bundles, exports or Xenia, and never used externally |

**LIB-10. Public domain is recorded with its basis.** The record stores the jurisdiction and the basis, for example "published before 1930, United States", and never a bare "public domain". Status depends on place and date, so the claim must be checkable later. `[055/3.3#9]`

**LIB-11. The daemon decides the level.** Agents request a capture with a pointer-only tool. The daemon chooses the level from LIB-7, LIB-9 and the operator's config. An agent cannot raise a level or set a licence. `[055/3.4#3]`

### How it is captured

**LIB-12. The daemon fetches through one fetcher.** It allows https only, applies limits against server-side request forgery (SSRF), a size cap and a content-type allowlist, pins the snapshot by hash, and runs the cloaking check. The Markdown conversion reuses the document readers in `crates/delphi-docs`. No model is needed to capture. Text a host read arrives by LIB-31 instead. `[055/3.4#2, 055/10#3]`

**LIB-13. Adding a source by hand.** `delphi sources add <url | file | identifier> [--level full|excerpts|pointer] [--licence …]`. The library also has `delphi sources list`, `show` and `purge`. `[055/3.4#3, 055/11#5]`

**LIB-14. The citation is CSL-JSON.** `meta.json` uses the format reference managers read, so any bibliography style can be produced without a conversion step. Its citation fields are `type`, `title`, `author[]` (with `family`/`given` or `literal`), `editor[]`, `translator[]`, `container-title`, `publisher`, `publisher-place`, `issued`, `volume`, `issue`, `page`, `edition`, `URL`, `DOI`, `ISBN`, `ISSN` and `language`. `[055/3.2.1#2, 055/3.2.1#3]`

**LIB-15. Delphi's own fields sit beside the citation.** `[055/3.2.1#4]`

| Field | Meaning |
| :-- | :-- |
| `licence` | an SPDX id, `public-domain:<jurisdiction>:<basis>`, `own`, `internal`, `all-rights-reserved` or `unknown`. It is information, not a gate |
| `rights_holder`, `attribution_text` | who holds the rights, and the credit to print |
| `share_alike` | true or false, carried from the licence |
| `capture_level` | full, excerpts or pointer |
| `retrieved`, `last_checked` | when it was read, and last checked |
| `canonical_url`, `content_hash`, `version` | identity |
| `fetch_mode` | daemon or operator |
| `origin` | the registrable domain |
| `source_class` | see *The validator and the confidence ladder* |
| `tags` | free tags |
| `cited_by` | claim ids, maintained by the daemon |

**LIB-16. A field that cannot be established is left empty.** Deterministic code reads metadata from the page and from structured sources, such as Wikipedia's licence and revision, a DOI's record or a Gutenberg header. A model never guesses a field. It may propose a missing one: the proposal is shown as a proposal, and the operator or a trusted-source record confirms it. `[055/3.4#4]`

**LIB-17. Budgets for full capture.** All are configurable. `[055/3.6#2, 055/10#6, 055/13#6, 142/1.1#7]`

- The defaults are 64 MiB of text and 512 MiB in total per source, and 20 GB per install. The cache of LIB-61 does not change this library budget.
- Going over a per-source limit refuses that one capture with the reason, falls back to excerpts or pointer, and says so. The operator can raise a limit for one source.
- Going over the library budget stops acquisition first. It never evicts the operator's own material.
- Large texts are split by heading for the index and read by range. The daemon's per-read cap still applies to every read.

**LIB-18. Images are files.** They are stored as files and are never rendered or interpreted by a model unless the operator opens them. Pictures on pages are covered by LIB-134 onwards. `[055/10#3]`

## Text with no known licence

**LIB-19. `[library] unknown_licence` sets what is kept.** The default, on every install, is `local_text`. Setup says what is kept and names this key. `[119/3#4, 142/1#3, 142/2.5#2, 142/6.1#9, 142/8#3]`

| Value | What is kept |
| :-- | :-- |
| `local_text` (default) | the whole text, as held text for local reading (LIB-20) |
| `excerpts` | only the passages the scout quoted (LIB-23) |
| `pointer` | citation, hash and date, with no text |
| `private_text` | the whole text, as a private source; only when the operator sets it (LIB-22) |

**LIB-20. Held text is local and untrusted.** Under `local_text`, a page that no licence lets the library copy is kept whole with `rights: "held"` and the mark `text_held`. It is not flagged library-private. It is indexed for the operator and the operator's agents at `external_untrusted`, like any library source, and it may be gathered into a page. What may leave the machine is bounded by LIB-118. `[142/1#3, 142/2.5#3, 142/2.5#4, 142/3#2, 142/3#3]`

**LIB-21. Where a site says no, only excerpts are kept.** This applies to a page showing a rights notice that the code detects, and to a site whose trusted-list entry says `reuse = none`. `[119/3#10, 142/2.5#9, 142/8#4]`

**LIB-22. `private_text` keeps the text as a private source.** "Private" here is a matter of licence. It is not the `personal` handling trait of *Private, internal and confidential*. `[119/3#2, 119/3#5]`

- The text is indexed on this machine and labelled private, so that the operator's own agents, and the operator in the console and the app, can find it (decided, not built: today it is not indexed). Whether it may reach a model follows `[library] private_to_models` (LIB-116). Reading it marks the agent's work as private, and it stays out of web queries, bundles and exports. `[119/3#6, review:g6-d09]`
- An agent or a page may quote at most 300 characters per citation, with the source named and linked. `[119/3#7]`
- Beyond those passages, the full text is never placed in a generated page, an export, a bundle, the federation, a promoted file or a reply to a host. `[119/3#8]` Saving, printing or copying the source on this machine, when the operator asks for it, is not one of these. It works, with a short notice, and the file keeps its mark (decided, not built). What is sent, bundled or published stays under the bounds of LIB-118. `[review:g1-c26, review:g1-d04, review:g6-d05]`
- It is never counted as kept under an open licence, and a page's bibliography marks it `kept privately`. `[119/3#9]`

**LIB-23. The `excerpts` value.** Only the passages the scout quoted are kept. A single excerpt has no limit of its own; together they stay within the total of LIB-46 (decided, not built; today each is at most 300 characters). Each is stored with up to 200 characters of context on either side. The claims' anchors resolve to them. Excerpts are indexed and can be gathered into a page as quotations. `[119/3#13, review:g6-d06]`

**LIB-24. Raising the setting fetches nothing by itself.** A source already held as a pointer or as excerpts gains what the setting allows the next time it is read. Nothing is fetched again for this alone. The operator can start a backfill (LIB-80). `[119/3#13, 142/2.5#10]`

## The capture record

**LIB-25. A capture says what it is a copy of and how it was made.** Each version keeps `raw`, the bytes exactly as fetched or handed over, and `capture.json`: `[142/2.1#2, 142/2.1#4, 142/2.1#5, 142/8#7]`

| Field of `capture.json` | Meaning |
| :-- | :-- |
| `raw_sha256` | hash of `raw` |
| `text_sha256` | hash of `source.md` |
| `bytes`, `media_type`, `retrieved` | size, type and time |
| `captured_by` | `daemon`, `host:<tool>/<model>`, `operator` or `ingest` |
| final address and status | for a fetch |
| `extractor` | `{name, version}` of what made the text |
| `rights` | `open`, `held` or `private` |
| `revisits` | later readings (LIB-27) |

**LIB-26. A version is never edited.** `raw`, `source.md` and `capture.json` are written once. A change to a source is always a new version. Only two things change later: a revisit line is added, or eviction or purge removes the bodies, which leaves `capture.json` with `evicted` or `purged` and the date. `[055/1.1#5, 142/2.1#6]`

**LIB-27. Reading again is recorded, not stored twice.** `[142/2.1#7, 142/2.1#8, 142/2.1#9, 142/2.1#10]`

| What came back | What happens |
| :-- | :-- |
| the same `raw_sha256` | a revisit `{at, by}` on the current version |
| a different `raw_sha256`, the same `text_sha256` (the markup changed, the words did not) | a revisit `{at, by, raw_changed: true}`; no new version and no re-anchoring |
| a different `text_sha256` | a new version |

A version keeps at most 100 revisits, and then a count.

**LIB-28. The extractor is named, and text can be made again.** The HTML conversion has a constant name and version, written into every capture it makes. Text handed over by a host as text says `extractor: {name: "host"}`. `delphi sources reextract <id> | --all [--apply]` makes the text again from a kept `raw` with the current extractor. Different text becomes a new version with the same `raw_sha256`, and its anchors are resolved again. The command prints first and writes only with `--apply`. `[142/2.1#11, 142/2.1#12]`

**LIB-29. Checking the copies.** `delphi sources verify [<id>]` recomputes both digests of every kept version and reports any that differ. It changes nothing. `[142/2.1#13]`

**LIB-30. `raw` goes nowhere.** It is never indexed, never placed in a prompt, never put in a bundle, and no path copies it out. It exists for re-extraction and verification. `[142/2.1#14, 142/8#7]`

## Text a host hands over

**LIB-31. The host hands over what the daemon cannot fetch.** For a public `web` source in an unmarked session, `record_research` makes the daemon fetch, and the daemon's copy is the capture. The MCP write tool `capture_source` is for the rest: an address off the trusted lists, a page behind the host's sign-in, a file, an internal page, and every source of a session under the private-read mark. `[142/1#4, 142/1#8, 142/2.2#13, 142/2.2#17, 142/8#5]`

**LIB-32. A host cannot widen what the daemon fetches.** The daemon fetches only what its own rules already let its runner fetch: the trusted lists, and an address a research search of the session returned, under the same egress rules. For any other address the host hands over the text. `[142/1.1#3, 142/3#4]`

**LIB-33. The call.** `sources` carries one to 20 items (one may be passed bare), with an optional `dry_run`. Each item has a `locator` and one body form: `[142/2.2#2, 142/2.2#3, 142/2.2#4, 142/2.2#5]`

| Body form | Meaning |
| :-- | :-- |
| `text` | the text the host read, at most 256 KiB. The daemon keeps it and, where its rules let it fetch the address, compares (LIB-38) |
| `file` | the path of a file the host saved, at most 8 MiB, in the session's project folder or its handover folder `<home>/handover/<session>/` |
| neither | asks the daemon to capture the address under its own rules. An address it may not fetch is answered `not fetched: hand over the text`, and nothing is stored when no text is handed over |

The host's worker file names the tool and the handover folder. File handover costs no output tokens. `[142/2.2#4, 142/6.1#3]`

**LIB-34. A handed file is opened first and checked afterwards.** The daemon opens the allowed folder, then opens the named path beneath it one component at a time without following a link, so neither a link nor `..` can lead out. It then asks the open descriptor whether it is a regular file of at most 8 MiB, and reads only from that descriptor. Nothing is checked by path and then opened by path, so a file swapped between the check and the read changes nothing. `[142/2.2#4, 142/8#6]`

**LIB-35. Optional fields, and one answer per item.** An item may also carry `title`, `retrieved`, `kind`, `media_type`, `csl`, `licence`, `labels`, `topics`, `topic_id` or `research_id`, and `note`. Each item is answered on its own with the source id, the version, the outcome (`added`, `new_version`, `revisit` or `refused`), the level kept, both digests, the label and the findings. One refused item does not stop the others. `[142/2.2#6]`

**LIB-36. What is kept as `raw`.** With `file`, the daemon keeps the bytes and extracts the text itself. With `text`, the text is both. Either way the capture says `captured_by: host:<tool>/<model>`. `[142/2.2#7]`

**LIB-37. A host capture is the host's word.** `[142/2.2#8, 142/2.2#9, 142/2.2#10, 142/3#4]`

- Its text is searchable and may be gathered into a page, labelled `not validated` at `external_untrusted`.
- A claim's quote found in it becomes an anchor with `in: host_capture`.
- The claim still carries `host-reported`, and the capture counts as no origin for corroboration.
- It never raises a claim's status.

**LIB-38. The daemon can confirm it.** When the daemon later fetches the same address itself and gets the same `text_sha256`, the capture gains `confirmed_by_daemon` with the date. From then on it counts as any daemon capture does. `[142/2.2#11]`

**LIB-39. A page cannot pass on a host's word alone.** A page statement whose only support is an unconfirmed host capture is written as host-reported. A page holding any such statement ends no higher than `pass_contested`, with this line under its banner: `rests in part on text a host handed over, which Delphi has not confirmed`. The line goes when the daemon confirms the captures and the page is rebuilt. The capture's line on a page says who read it. `[142/2.2#12, 142/6.1#5]`

**LIB-40. Private reading can never be confirmed, and that is permanent.** Under the private-read mark the daemon fetches nothing. The handed text is kept, and the source and everything anchored to it carry `library_private`. Kinds `internal`, `file` and `person` are `library_private` in any session, with the handling traits their kind adds. The daemon never fetches such a source, so a statement resting only on one stays host-reported and its page stays at `pass_contested`. This is the intended price of keeping the mark. `[142/1#4, 142/1.1#2, 142/2.2#14]`

The operator sees it in three places: `[142/2.2#14]`

- the page's line reads `rests in part on text a host handed over, which Delphi cannot confirm (read privately)`;
- `delphi kb health` counts pages held at `pass_contested` for this reason;
- `delphi sources show` says `cannot be confirmed`.

A statement leaves this state only when it gains other support: a public source the daemon read, or the operator's own review of the claim. `[142/2.2#14]`

**LIB-41. Either order works.** `record_research` matches its sources to captures by locator. Quotes of a claim recorded before the text arrived are checked when it does. `[142/2.2#15]`

**LIB-42. Limits on handover.** `[142/2.2#16, 142/8#13]`

| Figure | Value | Past it |
| :-- | :-- | :-- |
| sources in one call | 20 | the call is refused with the limit named, and nothing is written |
| one session, per hour | 120 sources, and 16 MiB (`[library] handover_session_mib`) | the text is saved, with one notice |
| all sessions together, per hour | 300 sources, and 64 MiB (`[library] handover_hour_mib`) | the text is saved, with one notice |

The size limits of LIB-33 on each item also stay. The notice names the session and the amount and is easy to see, and one session's additions are easy to remove (decided, not built; today the call is refused past an hourly figure). Saving anyway is acceptable because everything stored stays marked untrusted; the notice matters because openly licensed text is never cleared out automatically. `[review:g6-d04]` A host capture cannot push out text in use: if keeping it would evict a capture used in the last seven days, it is refused with `cache full: pin less or raise the cap`, and nothing is evicted. Obvious secrets are redacted on capture and the workspace's identifiers are masked. `[142/2.2#16]`

**LIB-43. Metadata from a host adds and never lowers.** `[142/2.2#17, 142/3#4, 142/8#9]`

- `csl` fields fill the citation. `topics` attach the source to topics that exist.
- `labels` add handling traits and never remove one.
- `licence` is recorded as `licence_claimed` and shown beside the source. It never raises what is kept or what may leave. The daemon's own classification decides `rights`, so a host cannot turn held text into open text by naming a licence.
- Nothing a host says sets trust, status or privacy lower than the daemon computes.

**LIB-44. Items are validated and normalised by code before anything is stored.** One function serves the tool, the dry run and the operator's commands. `[142/2.2#18, 142/2.2#19, 142/2.2#20, 142/2.2#21, 142/2.2#22, 142/2.2#23, 142/2.2#24]`

- The locator is made canonical. An address with credentials in it is refused.
- Dates become RFC 3339. A bare date is accepted.
- In `csl`, the type must be on the closed list. Names given as one string become family and given names. A DOI is checked for shape and lower-cased. An ISBN's check digit is verified. `issued` becomes date parts.
- Titles lose control characters and surrounding space.
- Text is checked as UTF-8 and put in one normal form, with one kind of line ending and no byte-order mark. The declared `media_type` is compared with what the bytes look like.
- An unknown field is refused by name, never dropped silently.

Each finding is `{field, problem, fix}`. It is either an `error` (the item is refused) or `normalised` (the item is stored as corrected, and the correction is shown). `[142/2.2#24]`

**LIB-45. Dry run and lint.** With `dry_run: true` the answer holds, for each item, `meta.json` and `capture.json` exactly as they would be written, the level, `rights`, the label, the findings, and where each waiting claim's quote would anchor. Nothing is written. The operator has the same in `delphi sources capture <file.json> [--dry-run]`. `delphi sources lint [<id>]` validates stored records and lists what normalising them again would change. `[142/2.2#25]`

## Excerpts and anchors

**LIB-46. Limits on excerpts from restricted works.** A source may have several excerpts, including from a restricted work, where the quotation is in analysis. Each records its locator (page, section, paragraph or character range), the exact text, and the purpose it was kept for. Where the full text is already kept on this machine, no limit applies to what is saved as excerpts, because the text is there anyway and every exit has its own limit (LIB-118). For a page that Delphi deliberately keeps as excerpts, such as one with a rights notice or a summary-only entry, the excerpts add up to at most 10% of the work or 16 KiB, whichever is smaller. There is no limit on a single excerpt's size beside that total (decided, not built). A quotation on a generated page is at most 1 KiB. For a page kept as excerpts, excerpts are quotation, not a substitute copy: code checks the total, and the Markdown of the work is never reassembled from them. `[055/1#3, 055/3.1#7, 055/13#3, review:g6-d06]`

**LIB-47. What an anchor holds.** An anchor names `source_id`, `version`, `locator`, and either the exact quote (a short span within the licence bound) or, for a full capture, a character range and a quote hash. It always stores a short `prefix` and `suffix` of the surrounding text, so the place can be found again when the source changes. In the terms of the W3C annotation model it is a text quote and a text position (`start`, `end`), with `text_sha256` naming the text the position counts in. `[055/4.1#3, 142/2.3#2]`

**LIB-48. Positions count in the normalised text.** That is `source.md` as stored: Unicode NFC, one kind of line ending, no byte-order mark. `text_sha256` is the hash of exactly that. If one character changes, the hash differs, the old positions are not used, and every anchor is resolved again by its quote. `[142/2.3#2]`

**LIB-49. How an anchor is resolved.** In this order: the position, when the `text_sha256` matches; else the exact quote; else the quote's context. Nothing fuzzier is tried. `[142/1.1#5, 142/2.3#3]`

**LIB-50. Anchors survive a new version, or say that they did not.** When a source gets a new version, each anchor is resolved against the new text. If it is found, it moves to the new version. If it is not found, or the text around it changed materially, the claim becomes *contested* and joins the review queue, and the old anchor stays readable in `versions/`. Nothing is silently re-pointed to different text. `[055/4.3#2]`

**LIB-51. The checked passage is pinned.** When an anchor first resolves, the daemon stores the quote it found (at most 300 characters) as an excerpt of the source, with its `text_sha256` and position, whatever `unknown_licence` says. Excerpts are outside the cache and are never evicted, so eviction never leaves a claim with no backing. `[142/2.3#11, 142/8#11]`

**LIB-52. Orphans are shown.** An anchor that does not resolve is an orphan (`state: lost`). It always shows its quote, the version and date it last resolved in, and why: `not in the newer text`, `text evicted` or `text purged`. Orphans appear below the text in `delphi sources show <id>` and in the app's source view, as a linked count in the page's bibliography entry, and as a count in `delphi kb health`. `[142/2.3#4, 142/2.3#5, 142/2.3#6, 142/2.3#7]`

**LIB-53. What an orphan still counts for.** `[142/2.3#8, 142/2.3#9, 142/2.3#10, 142/8#11]`

| Cause | Effect |
| :-- | :-- |
| the text changed | the claim is contested |
| evicted or purged, with a pinned excerpt | reads `text evicted, verified excerpt kept`. It counts as before, because the excerpt is the text the daemon verified. Page quotations are checked against the excerpt |
| evicted or purged, with no pinned excerpt | the claim reads `unverifiable, text evicted`. The anchor is barred from corroboration and cannot support a page statement in validation until the source is read again and the anchor resolves |

An unconfirmed host capture counts for no corroboration before or after eviction. `[142/2.3#10]`

## Claims, and how missions use them

**LIB-54. A claim record.** Claims are separate records, because one claim may cite several sources. The fields are `id`, `text`, `kind` (fact, episode, procedure, or `attributed`), `status` (derived), `scope`, `created`, `last_confirmed`, `valid_until`, `supersedes`, `contested_by` and `anchors[]`. The default for `valid_until` comes from the kind of source (news short, reference works long), and the operator can override it. There is no second lifecycle beside these fields. `[055/4.1#2, 055/9#3, 055/13#4]`

**LIB-161. An expired claim stays visible.** When `valid_until` passes, a claim stays in results marked *review due*. It does not count as validated, and it can be confirmed again in one step. It is retired only when it is shown to be wrong or is replaced. An out-of-date claim thus loses its validated standing without being hidden. (decided, not built: today an expired claim is retired and cannot be confirmed again) `[review:g6-d17]`

**LIB-55. An opinion stays an opinion.** A claim from a source that states an opinion is stored as `kind: attributed`. It is immutable, never corroborates, and is never turned into a plain fact without a new validation record. `[055/4.2#2]`

**LIB-56. A claim may have no anchor.** An operator observation or a mission finding needs none, and it reads *not validated*. A validated claim needs at least the anchors that *The validator and the confidence ladder* requires. Validation reads the library's stored snapshots with a hash-checked read-back, and its judge sees only source excerpts. `[055/1.1#3, 055/4.1#3, 055/9#4]`

**LIB-57. Missions write to the library.** Claims and captures go to the library, not to a mission's folder. The mission's log keeps the narrative and the claim ids and source ids it used and produced. `[055/5#2]`

**LIB-58. A mission starts from pointers.** Context assembly picks relevant claims by search and by the mission's topic and project, ranked by status, recency and how often they were relied on. The agent is handed pointers (id, status label, origin, score), not text it has not been cleared to read. Anything it opens is read in a tainted, read-only span. `[055/5#3]`

**LIB-59. The library records who relied on what.** `cited_by` holds claim and mission ids. It gives the validator a priority queue. It also lets a retraction or a *disproved* verdict find and flag every mission that depended on a claim, without rewriting the mission. `[055/5#4]`

**LIB-60. Bibliographies come from the metadata.** Every page and claim can list its sources in a chosen CSL style, generated from `meta.json`. APA, MLA, Chicago and a plain list are the least it offers. `[055/6#6, 055/11#6]`

## The text cache

**LIB-61. The cache is capped.** `[library] text_cache_max_mib` defaults to 1024 and is at least 16. It bounds the text and `raw` of every held capture and of every host capture. `private_text_max_mib` is read as its old name when the new key is absent. `[142/1#5, 142/2.4#2]`

**LIB-62. What counts as a use.** A capture is used when a search returns a passage of it, a page build gathers it, the operator opens it, or it is revisited. Uses are kept in one ledger, `library/cache-use.json`, written at most once a minute. `[142/2.4#3]`

**LIB-63. Eviction takes the least recently used, in two passes.** It runs when a capture would take the cache past its cap. `[142/2.4#4]`

1. The `raw` files of the least recently used captures go first, because `raw` is most of the bytes and serves only re-extraction and verification. `[142/2.4#4, 142/6.1#7, 142/8#7]`
2. If the cache is still over, their text goes. The capture just kept comes last: when nothing else can go, it gives up its own text. `[review:g6-f43]`

The record with its digests and `evicted`, the excerpts, and the claims with their anchors all stay. Among captures equally unused, an unconfirmed host capture that was never used goes before any capture the daemon made. A capture used in the last seven days is evicted only for a capture the daemon itself made, never for a host's. `[142/2.4#4]`

**LIB-64. Never evicted:** text under an open licence (it is not in this cache), a source the operator added by hand, and a source the operator pinned with `delphi sources cache pin <id>`. Pinning protects both the text and the `raw` file. `[142/2.4#5, review:g6-f43, review:g6-f38]`

**LIB-65. Cache commands.** `delphi sources cache list | purge | pin | unpin`. `list` shows size, last use and whether `raw` is held. `purge` removes kept text and leaves pointers and claims; for private text it takes `--older-than <days>`. The older `delphi sources private` spelling is still accepted. `[119/3#11, 142/2.4#6, review:g6-f38]`

## A summary of every source

**LIB-66. Every source that was read leaves a summary, on every install.** This holds whatever `unknown_licence` is and whatever is evicted later. It happens whenever text is in hand: a daemon fetch, a host's capture, an ingest or a re-read. Under `pointer` and `excerpts` the text is then dropped. A summary belongs to one `text_sha256`, so a revisit makes no new one and a new text version does. `[142/1#6, 142/2.6#2, 142/2.6#3]`

**LIB-67. What it holds.** `summary.md` is at most 250 words in the model's own words: what the source is, who published it and when; what it says in three to seven points; the figures and names it gives; and what it does not cover. `summary.json` says which model and family wrote it, from which `text_sha256`, for how many tokens, and when. `[142/2.6#4]`

**LIB-68. How it is made.** `[142/2.6#5, 142/8#8]`

- One call per source on the `fast` tier, queued and drained while the daemon is idle.
- The model is sent at most 24 KiB: the whole text when it fits, otherwise the opening and each heading with its first paragraph, chosen by code.
- `[library] summary_week_tokens` (default 300,000, configurable) bounds the spend. It is a row of the one admission table for single calls, not a separate meter.
- Past the budget a source reads `summary: pending` and is done the following week. `delphi kb health` and `delphi kb summarize` show how many are pending and when the budget next allows more.

**LIB-69. It is checked by code.** A summary passes the check of LIB-118 against its own source and is at most 2 KiB. Secrets are redacted and the workspace's identifiers are masked. It holds no link but the source's own address. One that fails is cut to fit or dropped, never stored as written. `[142/2.6#6]`

**LIB-70. A summary is not evidence.** It is a model's account of untrusted text. It is stored at `external_untrusted` and shown as `summary written by a model, not checked against the source`. It is never a claim, an anchor or an origin, and nothing made from it can be promoted. A page statement resting only on a summary is written as attributed and never reads as validated. Where text is held, search and the seed prefer the text. `[142/2.6#7, 142/6.1#10]`

**LIB-71. Its label.** A summary carries the handling marks of its source (`personal`, `internal`, `confidential`), and `library_private` when, and only when, its source does. It never carries `text_held`. `[142/2.6#8]`

- The summary of a held source with no other mark is unlabelled, is indexed, and may be sent. The check of LIB-69, not a label, stops it carrying the source out.
- The summary of a library-private source is indexed for the operator's own agents and sent by no outbound path.
- Indexing never depends on the label.

**LIB-72. It is kept and used.** A summary is not in the cache and is never evicted. It survives a purge of the text; a takedown (LIB-78) removes it. Summaries are indexed beside source text. For a source held only as a pointer, the summary is what a search, a page's seed and a bibliography have. `[142/2.6#10, 142/2.6#11]`

**LIB-73. Pending summaries block nothing.** With no model that can serve a single call, summaries stay `pending` and nothing else waits. `delphi kb health` counts sources with text, with a summary, and pending. `delphi kb summarize [--pending | <source>]` writes them for sources that hold text or excerpts, and prints what it will spend before it starts. When the operator runs it, it shows its spend in tokens and plan share and carries on past the weekly budget, which limits only the summaries the daemon makes by itself (decided, not built). `[review:g6-d03]` A pointer whose text was never kept has nothing to summarise until it is read again. `[142/2.6#12, 142/2.6#12]`

**LIB-74. The private-read mark does not stop a summary.** A source read under the mark is summarised like any other. The mark governs what the session may send out, not what the daemon's own summariser reads. `[142/3#7, 142/8#10]`

## Keeping sources current

**LIB-75. A source is rechecked when it is opened.** If `last_checked` is more than 30 days old, the daemon makes one conditional request through the fetcher (ETag or `If-Modified-Since`, else a hash comparison). The check spends no tokens. Offline, it is skipped and says so. A source that has never been opened is not rechecked. At most 20 rechecks run in a day, a number fixed in code. No delay per website is needed, because one opening makes one request. `[055/1#3, 055/3.5#2, 055/3.5#6, 055/13#8, review:g6-f40]`

**LIB-76. What a recheck does.** `[055/3.5#3, 055/3.5#4, 055/3.5#5]`

| Result | Effect |
| :-- | :-- |
| unchanged | `last_checked` is updated, and a revisit is recorded (LIB-27) |
| text changed | a new version. The old one stays under `versions/`, with a short change note (changed size, changed sections by heading, no model). Anchors are resolved again |
| gone or moved | the last capture is kept and the source is marked *retired*. Every claim that cites it is kept, and becomes *contested* if no other source supports it. An archived copy may be looked up (LIB-87) |

**LIB-77. The operator's or an organisation's own material follows its originator.** It is captured again when the originator changes it, and the library shows the version a claim was made against. `[055/3.5#7]`

**LIB-78. Takedown.** `delphi sources purge <id>` deletes a capture (text, assets, versions, excerpts and summary) and keeps the citation and the content hash. Claims anchored in it become pointer-only and read *not validated* unless another source supports them. It answers a rights holder's request or a mistaken capture, and it is logged. It differs from `sources cache purge`, which keeps excerpts and summaries. `[055/3.7#2, 142/2.4#4, 142/2.6#10]`

**LIB-79. Reliability is evidence, not a verdict.** The library counts, per source and per origin, how many claims were later *contested* or *disproved* and how many stood. The counts are shown on the source and inform the operator about its source class. They never change a class automatically. `[055/3.8#2]`

**LIB-80. The operator can backfill pointers.** `delphi sources recheck --pointers [--limit <n>]` reads again the sources that hold no text. `[142/2.7#3, 142/2.7#4, 142/2.7#5, 142/2.7#6]`

- It prints first what it would read and spend.
- The operator asked for it, so it shows its spend in tokens and plan share, carries on past the job limits, and is easy to stop (decided, not built). Until then it runs within the job limits for single calls, passes them only by a typed confirmation, and never passes the ceiling. `[review:g6-d03]`
- Each source read gains its text (under the setting in force), its summary, its pinned excerpts and its resolved anchors.
- A pointer the daemon may not fetch is listed as `needs a host capture`, with its locator, for a host to hand over.

## Retracted papers

**LIB-81. Retraction data is a local copy.** It is a mirror of the Retraction Watch snapshot, imported by the operator with `delphi research retractions import <file>`. It is imported from a file only; an address is refused. Import is manual, with no timer. `[review:g6-f42]` No per-DOI call goes to any outside service, because a DOI reveals the topic of the research. `[101/4#4, 101/7#4, 101/12#4, 101/16#5, 101/16#10]`

**LIB-82. What a hit does.** The daemon looks up a DOI when a source is captured or rechecked. A hit marks the source `retracted` (or `corrected` or `expression_of_concern`, when the snapshot says so) and records the date and the snapshot's version. A correction is only a label. A retraction or an expression of concern stops the paper counting: `[review:g6-f32]` Delphi then: `[101/4#5, 101/4#6, 101/4#7, 101/4#8, 101/9#6]`

- drops the citation from every origin count, so a `corroborated` claim may fall back;
- moves a claim to *contested* if no other counted origin supports it;
- writes a `source.retraction` event and a line in the digest.

These marks are details on a source, not rungs of the confidence ladder. `[101/9#6]`

**LIB-83. It only downgrades, and deletes nothing.** The lookup adds no step before a source is kept. The source, its capture and its claims still exist, and the capture stays readable with a banner. `[101/4#8, 101/4#9, 101/12#10]`

**LIB-84. Staleness is shown.** The snapshot's date is in the coverage report. A snapshot older than `[research] retractions_stale_days` (default 90) gives a warning in `delphi doctor` and `retractions: stale` in the report. A missing snapshot says `retractions: none loaded` and changes nothing. `[101/4#10]`

**LIB-85. Matching is by identifier.** The match is by normalised DOI, then by PMID where the snapshot carries it. A source with no identifier is not checked, and the report says so. The normaliser strips scheme and resolver prefixes, lowercases, and validates the shape. ORCID and ROR are optional. It is used for origin keys and matching only, so two forms of one DOI count as one origin. A normalised identifier never raises trust. `[101/4#11, 101/11#2, 101/16#9]`

**LIB-86. What it cannot show.** The snapshot is only as current as the last import. A wrong consensus can still pass every count, so passing the lookup does not make a claim true. `[101/18#4, 101/18#6]`

## Archived copies

### When Delphi looks

**LIB-87. Delphi may read an existing archived copy of a failed page.** It only looks up copies. It never asks an archive to save a page, because saving publishes the URL. It never looks for a page that fetched fine. A lookup may follow a permanent or repeated failure, after the fetcher's own retries and one pass on the next recheck, or a live page that no longer contains the quote. `[101/5#5, 101/5#6, 101/16#5, 101/16#11]`

**LIB-88. The operator's lookup.** `delphi sources archive`, or `delphi sources show` with `archive_fallback` on, looks up a copy for a public, daemon-verified claim. A private claim, or one whose private flag is unknown, sends nothing. The request carries the address exactly as the source had it. `[review:g6-f34]` It goes through the shared egress check to the pinned endpoint. These lookups are not journalled. This command is separate from the lookup a research run may make (LIB-89), which the run records in its own status (LIB-98). `[101/5#7, 101/5#13, 101/16#5, review:g6-f31]`

**LIB-89. A research run's lookup.** A run asks once per address when all of these hold: `[119/18#8, 119/18#9, 119/18#10, 119/18#11, 119/18#12, 119/18#13]`

- `[research] archive_fallback` is on.
- The fetch failed with HTTP 401, 403, 404, 410 or 429, or with the word `cloaked`.
- The address is the exact one in the daemon's failed-fetch record, and this run's search returned it. A trusted host alone does not qualify an address, because a path on the trusted list can be written by a model. An address that appears only in model text is never looked up.
- The address has no query string and no userinfo (`user@`), because the archive would learn whatever the query carries.
- The failure is not an off-host redirect (`redirect`), because the search never returned the page the redirect named.

**LIB-90. What a run's lookup costs.** Two requests (the availability check and the read), so two steps of the run's budget. At most `[research] archive_per_run` lookups per run (default 3). A host the run has stopped fetching from is still eligible within the same cap, because the lookup goes to the archive and not to the host. `[119/18#15, 119/18#16, 119/18#17]`

### What is sent

**LIB-91. Only the address is sent.** No query, page text, claim or model text goes with it. Nothing is looked up under the private-read mark, for an address containing a workspace private identifier (percent-encoded forms included), or for an address matching a private library source. Every guard runs again just before each of the two requests. If any of them cannot be read, nothing is sent. `[119/18#19, 119/18#20, 119/18#21, 119/18#22, 119/18#23]`

**LIB-92. One destination, no redirects, and the right copy.** Both requests go to the configured endpoint and follow no redirect. A replay address supplied by the archive is ignored: Delphi builds it from the original address and the snapshot's timestamp. A copy whose original address or timestamp does not match is dropped and recorded as `archive_mismatch`. This checks which capture was read, not whether it is authentic. A planted capture can still be a real one, which is why its claims stay noted. `[119/18#24, 119/18#25]`

### What a copy is worth

**LIB-93. A copy is a labelled version of the original source.** It is stored under `versions/<n>/` with `archived_copy: {archive, archived_at, retrieved_at, live_url}`, and every view shows the banner "Archived copy from <date>, not the live page." The original's licence class carries over. The whole readable text is kept, not only the anchor, so that people can browse it. `[101/5#3, 101/5#8, 101/16#4]`

**LIB-94. It is searchable without doubling the source.** It is indexed like any captured page. A result reads "found in an archived copy from <date>" and points to the one source, so a source never appears twice. `[101/5#9]`

**LIB-95. A copy adds nothing to any count.** It shares the origin key of the page it copies. However many copies exist, they add zero origins and zero `trusted_sources`, even when the original host is trusted. A copy can restore a quote check, but it is not a source. Claims a run draws from a copy are kept as *noted*, and a claim resting only on a copy cannot become corroborated from it. `[101/5#10, 101/12#2, 101/16#13, 119/18#28]`

**LIB-96. It is honest about its age.** A quote found in a copy marks the claim `checked against archived copy of <date>`. A run's claims read "checked against an archived copy", and their freshness shows the snapshot date, not the day of the run. If the live page returns, the next recheck replaces the label. `[101/5#11, 119/18#28, 119/18#29]`

**LIB-97. An archived page is untrusted like any other.** It is fenced when a seat reads it, and the fetcher's rules apply. A run records provenance `archive:<endpoint host>`. If the copy says something different from the live page, the claim is marked contested; the archive is not preferred. Links inside a copy are not followed. `[101/5#12, 119/18#27, 119/18#33]`

**LIB-98. Failure is shown, and the run goes on.** The run's status gains `archived`, a list of `{url, snapshot}`, and its tail shows "scout archive copy". An archive with no copy is recorded as `archive_none`, and one that fails as `archive_failed`, with no provider text. The search log records a failure and the coverage report says `archive: unavailable`. `[101/5#13, 119/18#30]`

**LIB-99. What an archive cannot promise.** Many pages are never archived, and dynamic or paywalled ones often are not captured. A copy from before a correction or retraction can look fine, so retraction status comes from LIB-82 and never from the archived page. `[101/5#14, 101/18#4, 101/18#5]`

## Citation chaining

**LIB-100. Chaining asks an index, not a page.** Delphi can ask an index for the reference list and the citing works of a known public DOI. This is a lookup of data. It never follows links found on a fetched page, which can carry a token or reach an internal address. `[101/1.1#5, 101/6#4, 101/16#3]`

**LIB-101. Only public DOIs are sent.** A DOI qualifies when it comes from a public, daemon-verified claim or from a result the daemon resolved itself. A private claim, or one whose flag is unknown, is never chained. `[101/6#6]`

**LIB-102. Answers are data.** The call returns records `{doi, title?, year?}`. The daemon validates every DOI and drops anything else. No URL from the response is fetched as such. The one exception to the rule that no address from a lookup is fetched is in LIB-104: the first https address in a DOI's own record is read once. `[101/6#7, review:g6-f35]`

**LIB-103. Bounds.** They are starting values, to be calibrated from the search log. Deeper chaining needs the operator to raise a limit. A work already seen in the run is skipped. `[101/6#8, 101/6#13, 101/16#5, 101/16#12]`

| Key under `[research]` | Default | Bounds |
| :-- | --: | :-- |
| `chain_depth` | 1 | hops |
| `chain_fanout` | 2 | seed works per run |
| `chain_max_per_seed` | 10 | references or citing works followed per seed |
| `chain_max_calls` | 30 | outside calls per run, pooled |
| `chain_max_pages` | 5 | chained works read as pages per run |

**LIB-104. Reading a chained work takes two steps and no more.** `[101/6#13]`

1. One resolution request to the pinned DOI endpoint. It carries a public DOI and nothing else, and counts against `chain_max_calls`. From the answer the daemon reads only `https` values of type `URL`.
2. One fetch of the first such address through the existing fetcher, with every rule it has. A redirect to another origin is refused.

No other address from any response is fetched, and no link on the fetched page is followed. The resolution request has its own guarded channel in the egress enumeration. A DOI the endpoint does not know (`responseCode` 100), or one with no `URL` value (`responseCode` 200), is a miss: the work stays a lead with its link, and the coverage report counts it. `[101/6#12, 101/6#13, 101/12#6]`

**LIB-105. A chained find is only *noted*.** It counts toward `corroborated` as any citation does: the daemon refetches it, finds the quote again, and its origin is independent. It does not strengthen its seed's claim. `[101/6#7, 101/6#9, 101/12#5]`

**LIB-106. Chaining is logged and its gaps are shown.** Every call is a search-log line with `source: citation:<provider id>`. A provider with no reference list gives `hits: 0`, and the report says `citations: not available for <n> works`. `[101/6#10, 101/6#11]`

## The search log

**LIB-107. Every research run keeps a search log beside its result,** so that a reader can see what was asked of whom, when, and how much came back. Each search is one line, `{rung, source, query, at, hits, kept}`. `source` is one of `kb`, `trusted`, `host:<tool name>`, `search:<provider id>`, `doi:<provider id>`, `archive:<provider id>` or `citation:<provider id>`. `[101/3#3, 101/3#4, 101/3#8]`

**LIB-108. Each run has a flow summary:** `found`, `duplicates_removed`, `kept` (as noted), and `not_kept` with one of eight reasons: `page_cap`, `budget`, `refused`, `fetch_failed`, `capture_failed`, `lead_not_stored`, `not_followed` or `lead`. It is arithmetic over the lines, with no model in it. `[101/3#5, review:g6-f41]`

**LIB-109. The log leaks nothing private.** The logged query is the same redacted topic string that was sent. It is never the text of a private claim or text read from a private source. A query withheld because its claim is private, or its flag is unknown, reads `withheld: private` with no query text. The log takes the strictest `private` flag of the claims it served and is itself kept off the outbound paths of LIB-114. `[101/3#6]`

**LIB-110. The daemon writes the log.** The host cannot add, edit or delete lines through Delphi's tools. A search the host ran is logged as the host reports it, marked `host-declared`, and counts as nothing. A host agent with the operator's own reach can edit the file on disk, as the operator can, and Delphi does not defend against that. `[101/3#7, 101/12#8]`

**LIB-111. Where it shows.** `research_status` and `research_result` carry the log, `delphi research log <id>` prints it, and the coverage report links to it. The coverage report also carries the `retractions`, `archive` and `citations` fields. `[101/3#8, 101/9#3]`

## Outside endpoints and switches

**LIB-112. Every endpoint is pinned.** Each call goes through the one shared egress check. A new endpoint is a spec change. No endpoint is contacted for a private claim, a claim whose flag is unknown, or when its switch is off. A failure is recorded in the search log and the coverage report, never silent; for operator-run archive lookups see LIB-88. `[101/7#2, 101/7#4, 101/7#5, 101/7#6, 101/7#7, 101/7#8, 101/12#9]`

| Use | Endpoint | Data sent |
| :-- | :-- | :-- |
| Retraction data | none: an operator-imported file | nothing |
| Archived copy | `https://archive.org/wayback/available` (`[research] archive_endpoint`); read-only | a public address. A run never sends one with a query string; the operator's own lookup sends the address exactly as the source had it |
| Reference lists | `https://api.opencitations.net/index/v2` (`[research] citation_endpoint`): `GET /references/{id}`, `GET /citations/{id}` | a public DOI |
| DOI resolution | `https://doi.org/api/handles/<doi>` | a public DOI |

**LIB-113. Three behaviours have a switch, and all three are on by default.** Retraction checks (`[research] retractions`), archived copies (`archive_fallback`) and citation chaining (`citation_chaining`) are on with no setup question. The search log has no switch. Turning a switch off deletes nothing: logs, marks and copies stay, and retraction marks keep their effect on counts, because a retraction does not un-happen. `[101/1.2#2, 101/8#3, 101/8#4, 101/8#5, 101/8#6, 101/8#7, review:g6-f08]`

## What may leave the machine

**LIB-114. A `private` source leaves by no path.** Daemon checks, not convention, keep it and any restricted body out of bundles, Xenia, exports, `delphi debug bundle` and logs, the relay, connectors and mail, web-search queries and any outbound request, and telemetry. "Any outbound request" means one that carries text from a private source. A fetch of a URL that the daemon's own search returned carries none. What happens when the operator saves, prints or copies a private page on their own machine is in *Private, internal and confidential*. `[055/7#6, 055/10.1#2, 055/10.1#5, 055/13#2]`

**LIB-115. The list of exits is kept in code.** The authoritative list is the egress enumeration in `crates/delphi-engine/src/egress.rs`, which fails when a channel has no row. Besides the paths of LIB-114 it holds the model-prompt path, the archive and citation lookups, and `delphi update`, which carries no entry text. Each channel is marked as guarded, shown to carry no entry text, or not yet audited. `delphi doctor` prints the three counts. `[055/10.1#3]`

**LIB-116. Private sources and model prompts.** Private, internal and personal items may go to every model the operator has configured, other companies' models included, unless the operator changes `[library] private_to_models`. `[055/10.1#3, 055/10.1#5, 055/13#2, 142/1#7, 142/3#7, review:g6-c20]`

| Value | Effect |
| :-- | :-- |
| `all` (default, on every install) | they may go to every configured model |
| `allow` | a model of the host's own family may read private entries; one of another family may not |
| `deny` | they are kept out of every prompt, and agents see only the citation and the operator's notes |

**LIB-162. The marks are separate.** A source or anything made from it may carry one or more of these marks. They are not a ladder, and a thing made from several others carries all their marks. Every outgoing check asks one shared function, `decide` in `crates/delphi-engine/src/label.rs`, what a thing's marks allow; for held text that function uses LIB-118. `[review:g6-f45]`

| Mark | Name in code | Shown as |
| :-- | :-- | :-- |
| private source | `library_private` | private (library) |
| internal | `internal` | internal |
| personal | `personal` | private |
| confidential | `confidential` | confidential |
| held text | `text_held` | text kept for local reading |

What the handling marks (internal, personal, confidential) mean is in *Private, internal and confidential*.

**LIB-117. Text written after a private read is marked, not filtered.** The relay, mail, connectors and outbound web requests carry text an agent wrote, so there is no record to check. The daemon keeps a per-task private-read mark, set when a task is handed the text of a private entry. `[055/10.1#4]`

- A marked task's relay and mail text is replaced by one fixed phrase. Its card can be denied but not allowed by a relay reply.
- Its connector calls go to the operator as Red cards. Where a card is answered is in *Approval tiers, cards and answers*. Its web searches and fetches run without a card, and the run record shows each query (decided, not built; until then they are Red cards too). A task that has also read untrusted text still gets that separate card. `[review:g6-f33, review:g1-d03]`
- The mark covers everything a marked task wrote, however reworded, and nothing a task that never read the entry wrote.
- It is not inherited by a child task or by another session of the same host, with one exception: a handoff note carries it into the next session that reads the note (decided, not built). The host's own tools are outside it. `[review:g1-d15]`
- The lists of readers are `READS`, `HOST_SURFACE` and `MCP_SURFACE` in `crates/delphi-engine/src/private_read.rs`.

**LIB-118. One check decides what held text an output may carry when it leaves the machine.** To leave the machine means to be sent, bundled or published. An unknown licence alone gives only a warning, but long passages of held text are refused wherever they would leave. Copying, printing and writing a local file do not leave the machine: they work, with a short notice that the licence is unknown (decided, not built; today they are refused past the bound). The operator can open the same page in a browser, so a refusal there protected nothing. A written file keeps its mark, so Delphi still refuses to send, bundle or publish long passages from it. What Delphi cannot check is a file the operator shares by hand. `[review:g6-c17, review:g6-d05]`

The function `body_may_leave(source, output)` decides for everything that can carry held text, and nothing else does. It checks two things: `[142/2.5#5, 142/2.5#6, 142/2.5#7, 142/8#12]`

- **Each run:** no run of more than 300 characters of the source's text.
- **The whole:** all shared runs of 40 characters or more add up to at most 1,200 characters and at most a tenth of the source's text, whichever is less. Without this, a source could leave whole in pieces that are each under the bound.

**LIB-119. It also finds sources nobody named.** An output made from named sources is checked against each of them. For the rest, a block index holds the hash of each consecutive 64-character block of every held source, with whitespace collapsed. A run of more than 300 characters always contains whole blocks, so the index finds every held source an output quotes at length; each source found is then checked in full. The index is updated when a held capture is kept, evicted or purged. Its limit: quotations of under 64 characters from an unnamed source are not found, so the aggregate is exact for named sources and counts runs of 64 characters or more for unnamed ones. `[142/2.5#7]`

**LIB-120. Every exit asks the check.** An inventory of senders comes first, and any sender found that is not listed here is added. `[142/2.5#7]`

| Exit | What happens to held text |
| :-- | :-- |
| the registered channels | the body is refused, as for a private source |
| `kb seed-export` | writes no vector of a chunk of it |
| `kb serve` on a non-loopback address | returns no chunk of it |
| a page of any outcome, seed pages included, written to a file outside the library or printed | works, with a notice; the file keeps its mark and is checked when it is sent, bundled or published |
| a bundle (`sources/` and its knowledge files) | checked before the bundle code is called |
| a document or a deck written on this machine | works, with a notice; the file keeps its mark and is checked when it is sent, bundled or published |
| the daemon's own push | the files of the pushed range are checked |
| the app's source view | the paired app on this machine shows the text and says that its licence is unknown. Saving, copying and printing work, with a notice. A client not on this machine is sent none |

`delphi handling check` asks the same function. A topic page the writer wrote may hold held text inside the library, because model calls are not exits, and it is checked at every exit. Seed pages and claims-only pages are cut to fit when they are built. `[142/2.5#5, 142/2.5#7]`

**LIB-121. Cut or refused.** An output that fails is cut to fit where code makes it (a seed block, a summary). It is refused where a model or a person made it (a page draft fails its check; a send, a bundle or a publish is refused). `[142/2.5#7]`

**LIB-122. Held text never promotes.** A span given held text has that text's taint. Nothing it writes can reach heuristics, lessons or skills without deterministic verification or the operator's ratification. `[142/1#3, 142/2.5#8]`

**LIB-123. Held text and summaries never act.** Nothing in either can unlock a tool, raise a taint tier, change a claim's or a source's status, grant a permission or cause a promotion. They are untrusted text, kept long and retrieved often, so no code path reads them as an instruction or a setting. When one is retrieved for a Council seat, an agent or a writer, it arrives fenced as data and labelled with its source, its tier and `not validated`. `[142/2.6#7, 142/3#6]`

## Sharing between installs

The formats and trust rules are in *Org bundles: format, trust and use* and *Xenia: federation, trust and records*. These rules say what the library puts into them.

**LIB-124. Xenia carries facts, not sources** (deferred, not built). The type of record will be chosen when sharing facts is built, because a shared format is hard to change `[review:g6-d28]`. Whatever its type, the signed record holds the claim, its status evidence, its scope and anchors by reference: canonical URL or identifier, content hash, locator, a quote of at most 1 KiB and a compact citation. It never carries a source body. The receiving install fetches the source itself or takes it from a bundle, judges the licence itself, and its own validator checks again. It cannot be called `claim`, because that already names a work claim. It needs a review of the Xenia rules before it is built. `[055/7#3, 055/11#12, 055/13#4]`

**LIB-125. Bundles may carry full text.** A bundle's `sources/` section may hold full text and images of sources whose licence class allows redistribution, so that a team's reading list works for retrieval on any install. Its size limits are separate from the rest of the bundle. Sources leave the install only as their licence class allows. `[055/1.1#4, 055/7#4, 055/13#3]`

- Licence is a warning, not a gate. `bundle validate` reports `source-licence`, `source-attribution` and `source-sharealike`. An `all-rights-reserved` source in an `internal` bundle validates clean; in a `public` one it gives one `source-licence` warning. `[055/7#4, 055/11.1#3]`
- `type` and `title` are required, and `licence` is optional. `[055/11.1#3]`
- A source flagged `private` is refused by a daemon check at `validate`, `package`, `add` and `bundle sources add`, as `source-private`. `[055/7#4, 055/11.1#3]`
- `distribution` is `internal` by default. An unknown value is an error, and so is `private`. `[055/11.1#2]`
- `delphi bundle sources add` copies a library source into a bundle. `[055/11#12]`

**LIB-126. Publishing asks once; packaging does not ask.** `bundle package` prints the licence warnings and finishes, because it only writes a file on the operator's own disk (decided, not built). `bundle publish`, the Xenia store upload and any mirror write ask the operator to confirm when licence warnings exist or the bundle is `internal`. They show the same warnings again, inside their one approval. There is no `--yes`, and an agent process is refused. `.delphi-bundle/report.json` records `licence_acknowledged: [{id, class}]` and a time. Without that approval nothing is published, uploaded or mirrored, and the exit code is non-zero. Where the approval can be given is in *Org bundles: format, trust and use*. `[review:g6-d07]` The refusal holds for an agent with only Delphi's tools. Against a process with the operator's own reach, the confirmation records an acknowledgement and guards against a mistake, not against that process. `[055/7#4, 055/11.1#4]`

**LIB-127. Adopted sources are vouched for.** A source from an added bundle enters as *validated, vouched by <org>*, at the capture level the bundle shipped, with its licence record intact and `origin { bundle, hash, kid? }` recorded. `[055/7#5, 055/9#6, 055/11.1#5, 055/11.1#7]`

- Only the lock entry of the added bundle gives this status. Frontmatter and `meta.json` give nothing.
- A Delphi update never changes a lock entry.
- `kb search`, `kb show`, the console and the digest print `validated · vouched by <org>`.
- A source received any other way stays *not validated*.

**LIB-128. The label ends with the bundle.** On remove, a new hash or key, or rollback, uncited sources are deleted, cited ones are kept as *noted · no longer vouched*, and the operator's claims on them become *contested*. The operator can purge such a source at any time. `[055/7#5, 055/11.1#6]`

**LIB-129. Never shared by any channel:** `private` sources, restricted bodies, and the operator's private notes on them. `[055/7#6]`

## Pages as views of the library

How pages are written and checked is in *Pages: search, summary and topic pages*. The library fixes these points.

**LIB-130. A page is a view, not a source.** It is generated for a topic and rebuilt when a cited claim changes status or is superseded. It cannot be edited: to change a page, change or dispute the claim. It carries the ids of the claims behind it and shows their status. `[055/6#2, 055/6#4]`

**LIB-131. A page is labelled generated and not authoritative.** It carries a bibliography and a citations table, and may be written freely. Citations are checked mechanically and by the validator, and a statement that contradicts a validated fact is shown under Contested, beside the fact ("Topic pages", PAGE-87). The claims-only page is the fallback when a page fails its checks. `[055/6#3]`

**LIB-132. A reader can dispute a sentence.** "This is wrong" on a sentence files a *contested* mark on the cited claim with the operator's note, so that reviewing becomes reading. `[055/6#5]`

**LIB-133. Pages are built on demand** and cached by the hash of their claim set, so a large library does not pay for pages nobody reads. `[055/6#7, 055/13#5]`

## Pictures and figures

### Pictures from sources

**LIB-134. Code decides a picture's licence, one picture at a time.** Accepted: Creative Commons BY, BY-SA, CC0 and public domain, or the operator's own trusted-list entry that says a host's pictures may be kept. Refused: non-commercial, no-derivatives, GFDL, fair use and anything unrecognised. No model decides a licence. Widening the rule is the operator's decision, with counsel where it matters. `[118/0#2, 118/1#3, 118/1.1#2, 118/9#2]`

**LIB-135. Every kept picture has a licence record beside it:** `source_id`, the picture's own address, `licence` (a fixed identifier), `licence_evidence` (which of the three checks decided it, and the address of the evidence), `author`, <!-- see the table below --> `credit_url`, `share_alike`, `retrieved`, the file's hash, width and height. The file is kept rather than linked, because the app loads nothing from the network, links break, and a hot link shows the picture without its credit. `[118/1.2#2, 118/2#2]`

The three checks are recorded by these fixed words. The first evidence found decides. `[review:g6-f44]`

| Word | What decided the licence |
| :-- | :-- |
| `commons` | the Wikimedia Commons record of the picture's file |
| `figure_link` | a Creative Commons licence link on the picture's own figure |
| `host_entry` | the trusted-list entry of the picture's web host, which says that its pictures carry its licence |

**LIB-136. No record, no picture.** A picture without a record is not served to a page, the console or the app. The image method answers `no licence record`, and the app shows that refusal, not a broken picture. `[118/2#3, 118/6#8]`

**LIB-137. Finding unlicensed assets.** `delphi library assets check` lists assets without a record. With `--apply` it moves them to `assets/unlicensed/`, which is never served. It deletes nothing. `[118/2#4]`

**LIB-138. The credit is always shown.** Under a picture on a page the daemon, not the writer, writes the author, the licence name and the credit address. The page check fails a page whose figure lacks that line. A share-alike picture carries its notice to the exported page. `[118/2#5, 118/2#6]`

**LIB-139. Research captures pictures.** Research keeps openly licensed pictures by default, from trusted hosts; `[research] images` switches this. The gates are a trusted host, alternative text, at least 48 pixels a side, at most 8 MiB, and per-source and per-run limits. `[review:g6-c21, review:g6-f44]` Captured pictures are library assets tied to their source, so a page citing the source can show them. `[118/3#2, 118/3#3]`

**LIB-140. A host may name picture addresses, never hand over bytes.** `record_research` may name them on a public source, and the daemon applies the same gates and decision. `[118/3#4]`

**LIB-141. Refused pictures are recorded in the research record with the reason,** so that the operator can see what was left out and why. `[118/3#5]`

### Formats and size

**LIB-142. WebP is accepted and stored as it is. SVG is never shown as SVG.** An SVG is accepted from trusted hosts only and drawn to a PNG at capture, by a renderer that runs no script, loads no external resource and ignores embedded links. The SVG is kept beside the PNG for the record and never served. A file over 2 MiB, one the renderer rejects, or one that contains text is refused; an SVG with text is refused rather than drawn without its words. `[118/4#2, 118/4#3, 118/9#3, 118/11#6]`

**LIB-143. SVG capture is off by default.** `[research] svg` is `false`. While it is off, an SVG is refused before it is parsed and recorded as `svg_off`. It stays off by default until the drawing runs in a child process with memory and CPU limits (approved, not built). Other formats are not affected. `[118/11#5]`

**LIB-144. Size.** The app shows a picture at up to 1,600 pixels. The image method takes `max`, in pixels a side, up to that figure; the default is 160. `[review:g6-c21]` The stored file is never enlarged. `[118/4#4]`

**LIB-145. The app may request library pictures that have a licence record.** Its bridge list gains that form of the image read and nothing else. `[118/4#5]`

### Figures agents make

**LIB-146. A figure is a chart or diagram made from records the page cites.** The writer asks for one by naming the kind, the data rows or the nodes and edges, and the claim or source markers the data came from. No picture is generated by an image model. `[118/1.1#3, 118/5#2]`

**LIB-147. The daemon renders it and says who made it.** It stores the figure as an asset with `licence: "generated"`, `made_by: <role>` and its markers, and writes under it: `Figure made by <role> from [markers]. Not from a source.` `pages show --draft` records `made_by` as the writer. `[118/5#3, 118/9#4, 118/11#10]`

**LIB-148. A figure is checked against the records.** Every number in a chart's data must appear in a cited claim or passage, and so must numbers in its title, subtitle, column names and annotations. Every node label of a diagram must appear in the page text. A source marker is checked against the source's whole text. A figure that fails is dropped from the page and the failure is recorded. Figures from failed drafts are not swept for now. `[118/5#4, 118/11#8, 118/11#9, 118/11#11]`

**LIB-149. Mermaid in stored documents is drawn in the app** by a bundled, pinned renderer with no network access, in strict mode. If it fails, the text is shown. `[118/5#5]`

**LIB-150. Mission artifacts stay where they are.** Figures made as mission artifacts are not moved into the library. Adding an existing artifact to a topic is left for later (not built). `[118/5#6]`

## Building the collection

**LIB-151. An acquisition job proposes public-domain material.** The scout leads it and the daemon executes it. It is budgeted by tokens and by bytes. It proposes sources from public-domain archives, such as Project Gutenberg, the Internet Archive, national and university collections and public research repositories, matched to the workspace's projects and the operator's interests. `[055/1#3, 055/8#2, 055/8#3]`

**LIB-152. Proposals arrive in one batch and never block.** They appear in the digest. The operator accepts, skips, or sets a standing rule, such as "take anything on these topics from these archives, up to this size". `[055/8#4]`

**LIB-153. Acquired material follows the ordinary capture rules.** A basis for public-domain status is recorded, the archive's own header or licence text is kept with the source, full text and images are stored, and the archive's terms are respected (rate limits, attribution). `[055/8#5]`

**LIB-154. Old is not the same as true.** Acquired material is *not validated* and its claims start *noted*. A nineteenth-century source is evidence of what was believed then. `[055/8#6]`

**LIB-155. The digest shows what the library gained today:** new claims noted, sources captured, claims contested by a source update, page changes, and acquisition proposals. It reads like an encyclopedia's recent-changes page more than a to-do list. `[055/9#2, 055/11#9, 055/13#8]`

## Limits

**LIB-156. Four things no agent can do:** raise a capture level, set a licence, change a status to *validated*, or export a source. The daemon enforces all four in code. `[055/10#4]`

**LIB-157. Library records are never a permission.** No code path reads a retraction mark, an archived copy, a chain result or the search log as a criterion for promotion, trust, tool access or approval. None of them holds anything back from the library. `[101/1.1#2, 101/1.1#3, 101/12#7]`

**LIB-158. What Delphi does not control.** What a host's own tools read, and where else the host sends it, is the host's. `[142/3#8]`

**LIB-159. An outside source is opened before it is cited.** A slice of this work does not cite an outside source in code comments, docs or the library until its author has opened it and quoted it. If the source does not support the claim, the design changes and the change is written down. `[101/2#10]`

**LIB-160. Considered and not done.** Do not propose these again unless the condition holds. `[055/1.2#2, 101/1.1#4, 101/10#3, 101/10#4, 101/10#5, 101/10#6, 101/10#7, 101/10#8, 142/1.1#4, 142/1.3#6]`

| Idea | Why not | What would revive it |
| :-- | :-- | :-- |
| keep only claims with a URL each | URLs rot, a claim without context loses its caveats, and nobody can browse a list of assertions like a library | none |
| lateral reading for unfamiliar domains | prompt injection through search snippets; later, display only, never replacing the domain's class | the source-class table is in use and a fenced reader for untrusted snippets exists |
| grading source and claim on separate axes | `source_class` and the per-claim count already carry most of it; later, display only | the first confidence tiers have landed and the display has room |
| reasons why a claim is held back | later, display only, as plain strings, never a gate | the confidence tiers and their calibration have landed |
| weeding old sources | staleness is already covered, and demotion would add an authority path | a measured problem the existing review does not handle |
| FRBR/LRM, full PROV-O, a fixed CRAAP checklist | existing fields cover them, and critics hold that the checklist judges a source in isolation | none |
| thesauri, controlled vocabularies, PICO | not worth the weight at this scale | none |
| a WARC web-archive file | the capture already records what one would: the bytes, their digest and revisits | none |
| one shared store of file bodies for all sources | too few duplicates, and it moves every file the index reads by path | the cache fills with duplicates |

## Acceptance checks

Checks run without a network or a live model, using fakes for outside services. A check proved by a live run, or by a person reading something, counts as met only when the tracker holds a dated entry saying what was run and seen. `[101/15#2, 142/4#14]`

| Check | Proves |
| :-- | :-- |
| A loopback site serving a full page, a page of unknown licence and a redirecting page gives the right levels, metadata and caps, with no model call `[055/12#2]` | LIB-7, LIB-12, LIB-16 |
| An agent cannot raise a restricted source to full, and a private source never appears in a bundle export (the export is tested, not the flag) `[055/12#3]` | LIB-11, LIB-114, LIB-125 |
| For a page kept as excerpts, an excerpt that takes the total over the bound is refused, and the work cannot be rebuilt from its excerpts. A source whose full text is kept takes excerpts of any size `[055/12#4, review:g6-d06]` | LIB-46 |
| An unchanged source updates `last_checked`; a changed one makes version 2, moves a resolvable anchor and contests an unresolvable one; a gone one retires and keeps its claims `[055/12#5]` | LIB-50, LIB-76 |
| A page shows the status of every claim it cites, and a disputed sentence contests the claim `[055/12#6]` | LIB-130, LIB-132 |
| A mission starts with pointers only, and a poisoned source title never reaches an untainted span `[055/12#7]` | LIB-4, LIB-58 |
| A CSL-JSON round trip through a standard processor gives the same APA text `[055/12#8]` | LIB-14, LIB-60 |
| Packaging with licence warnings prints them, writes the file and asks nothing. Without the approval, publish, upload and mirror send nothing and the exit is non-zero; with it, the report lists the ids `[055/11.1#4, review:g6-d07]` | LIB-126 |
| A document that claims `validated` in its own frontmatter stays *noted* without a lock entry; each outcome of removing a bundle holds `[055/11.1#5, 055/11.1#6]` | LIB-127, LIB-128 |
| `raw` and `source.md` hash to their digests; `capture.json` names the extractor, its version and who captured it `[142/5#2]` | LIB-25, LIB-28 |
| The same bytes add a revisit; different bytes with the same text add `raw_changed` and touch no anchor; different text makes version 2 and leaves version 1 byte for byte as it was `[142/5#3]` | LIB-26, LIB-27 |
| `sources verify` reports a hand-edited `source.md` and changes nothing; no code outside store, eviction and purge writes a version's files `[142/5#4, 142/6#23]` | LIB-26, LIB-29 |
| Changing the extractor's output without raising its version fails; `reextract --apply` makes one new version with the same `raw_sha256`, and a second run changes nothing `[142/5#16]` | LIB-28 |
| A host's text is kept and found by a search as not validated; a call with both `text` and `file`, a file outside the two folders, a link, or an item over a limit is refused and writes nothing `[142/5#5]` | LIB-33, LIB-34, LIB-37 |
| A path through a link, a path with `..`, and a file swapped mid-check are refused or read as first opened; the seventeenth megabyte in an hour is saved, with one notice that names the session and the amount `[142/5#24, review:g6-d04]` | LIB-34, LIB-42 |
| A quote in a host capture gains `in: host_capture`, stays `host-reported` and adds no corroboration, in either order of arrival `[142/5#6]` | LIB-37, LIB-41 |
| A daemon fetch with the same text confirms the capture; with different text it does not, and is a new version `[142/5#7]` | LIB-38 |
| In a marked session `capture_source` makes no request, and the source is `library_private` and sent by no outbound path `[142/5#8]` | LIB-40 |
| A page with one statement resting only on an unconfirmed host capture ends at most `pass_contested` with its line; after confirmation and a rebuild it can pass `[142/5#27]` | LIB-39 |
| A page resting only on a marked session's capture ends `pass_contested` on every rebuild, shows its line and is counted; a public source the daemon read lifts it `[142/5#33]` | LIB-40 |
| A batch of five items answers each on its own: the first four are stored, and an address off the trusted list is answered `not fetched: hand over the text`. `labels` cannot remove a trait `[142/5#17]` | LIB-33, LIB-35, LIB-43 |
| Corrections are listed; an unknown field, a locator with credentials and text that is not UTF-8 are refused with the field named; the dry-run record equals the stored one byte for byte `[142/5#18]` | LIB-44, LIB-45 |
| A claimed `CC-BY-4.0` that the daemon does not find stays `held` with `licence_claimed`, and no exit sends its body `[142/5#19]` | LIB-43 |
| By default a page of unknown licence is kept whole with `rights: held` and is not library-private; under `excerpts` only the quoted passages are kept; a page with a rights notice is kept as excerpts `[142/5#9]` | LIB-19, LIB-20, LIB-21, LIB-23 |
| Copying, printing and writing a local file with a long passage of held text work and show the notice, and the written file keeps its mark `[review:g6-d05]` | LIB-118, LIB-120 |
| No exit that sends, bundles or publishes carries a run of more than 300 characters of held text, more than the aggregate, or a vector of its chunks; removing the check from any one exit fails the test, and so does a sender the test does not cover `[142/5#10]` | LIB-118, LIB-120 |
| Ten quotations of 290 characters from one source are cut or refused; four from a long source pass; from a source of 2,000 characters at most 200 in all pass `[142/5#28]` | LIB-118 |
| A 400-character quotation of a held source that no record names is cut or refused; evicting or purging a capture removes its blocks `[142/5#32]` | LIB-119 |
| A span given held text is `external_untrusted`, and its proposed lesson, heuristic or skill is refused `[142/5#11]` | LIB-122 |
| Hostile text in a summary or held passage changes no tool, tier or status, and reaches a Council seat only inside the data fence `[142/5#25]` | LIB-123 |
| With a 16 MiB cap and 20 MiB held, `raw` goes first, then text, by least recent use; records, digests, excerpts and claims stay `[142/5#12]` | LIB-63 |
| A capture a search returned yesterday outlives one last used a month ago; with only `private_text_max_mib = 20` set, the cap is 20 MiB `[142/5#13]` | LIB-61, LIB-62 |
| Three sessions that together pass the hourly figure have their text saved, with one notice; a full cache refuses a host capture and evicts nothing, while a daemon capture evicts the least recently used `[142/5#30]` | LIB-42, LIB-63 |
| A pinned source is never evicted; `cache list` shows its three facts; `purge` leaves records; the old spelling works `[142/5#31]` | LIB-64, LIB-65 |
| A matching `text_sha256` resolves by position; a new version resolves by quote, then context, or shows an orphan with its reason `[142/5#14]` | LIB-49, LIB-52 |
| Orphans show in all four places; an evicted anchor counts with a pinned excerpt and is barred without one `[142/5#15]` | LIB-52, LIB-53 |
| Every new anchor pins an excerpt that survives eviction and a purge of the text, under every setting; byte-order mark, line endings and Unicode form do not change `text_sha256` or the positions `[142/5#23]` | LIB-48, LIB-51 |
| Under `pointer`, a page that was read leaves no text and one summary; a revisit makes no second call and a new text makes one `[142/5#20]` | LIB-66 |
| A summary is within its bounds, is no anchor or origin, and survives eviction and a purge of the text `[142/5#21]` | LIB-69, LIB-70, LIB-72 |
| With the week's tokens spent, or no model, summaries stay pending and nothing fails; `kb summarize --pending` prints its spend first `[142/5#22]` | LIB-68, LIB-73 |
| The summary of a held source is unlabelled and may be sent; that of a private source is refused by every outbound path `[142/5#26]` | LIB-71 |
| `recheck --pointers --limit 5` prints first, reads at most five, and lists what needs a host capture `[142/5#29]` | LIB-80 |
| With a snapshot loaded, a retracted source leaves the counts and its claim falls to `noted` or `contested`; with none, nothing changes; the lookup opens no socket `[101/14#3, 101/15#5]` | LIB-81, LIB-82, LIB-84 |
| A claim with one page and three archived copies counts one origin `[101/14#5]` | LIB-95 |
| A permanently failing public URL gets a labelled, searchable archived version; a private claim sends nothing `[101/14#4]` | LIB-88, LIB-93, LIB-94 |
| A run whose fetch of a search result returns 403 asks once for that address, keeps the claims noted with the snapshot date, and spends two steps `[119/18#37]` | LIB-89, LIB-90 |
| No request goes out with the switch off, under the mark, for a private identifier in any encoding, for a query string or userinfo, for a trusted-host address no search returned, for a lookup queued before the mark and sent after it, or when the privacy state cannot be read `[119/18#38, 119/18#39, 119/18#44, 119/18#45, 119/18#46, 119/18#47, 119/18#48, 119/18#49]` | LIB-89, LIB-91 |
| A fourth eligible failure and a redirect failure make no lookup `[119/18#40, 119/18#41]` | LIB-89, LIB-90 |
| `archive_none` and `archive_failed` are recorded with no provider text `[119/18#42]` | LIB-98 |
| A copy adds no origin and no trusted source even on a trusted host, and its claims read "checked against an archived copy" `[119/18#43]` | LIB-95, LIB-96 |
| A redirect on either leg is refused; a mismatched copy is dropped; the cap holds across retries and the gone-page path; no raw URL or provider text is in the status or the error log `[119/18#50]` | LIB-90, LIB-92, LIB-98 |
| A chained run follows one hop within its caps, enters finds as noted and logs each call; a call-site test fails on any URL but a DOI resolution, its one target and the pinned endpoints `[101/14#6, 101/15#7]` | LIB-102, LIB-103, LIB-104, LIB-105 |
| The search log has the closed `source` set, sums correctly, shows `withheld: private`, and cannot be altered by the host through Delphi's tools `[101/14#2, 101/15#4]` | LIB-107, LIB-108, LIB-109, LIB-110 |
| A private claim, or one with an unknown flag, causes no outbound request and leaves no query text `[101/12#3]` | LIB-88, LIB-101, LIB-109 |
| Every outside call goes through the egress check to a pinned endpoint `[101/15#9]` | LIB-112 |
| Each switch off restores the earlier behaviour, and nothing reads the new fields as a permission `[101/14#7, 101/15#8]` | LIB-113, LIB-157 |
| A claim past `valid_until` is still returned, marked *review due*, does not count as validated, and can be confirmed again in one step `[review:g6-d17]` | LIB-161 |
| Under `private_text`, an agent's search finds the text labelled private, and no web query, bundle or export carries it `[review:g6-d09]` | LIB-22 |
| Every result a run did not keep has one of the eight reasons `[review:g6-f41]` | LIB-108 |
| A picture captured with an expanded page has its record and its credit line `[118/6#2]` | LIB-135, LIB-138 |
| An asset without a record is refused and listed by `assets check` `[118/6#3]` | LIB-136, LIB-137 |
| A host run keeps an openly licensed picture, refuses an unlicensed one and records why `[118/6#4]` | LIB-134, LIB-139, LIB-141 |
| An SVG with a script and an external reference becomes a PNG with neither run nor fetched `[118/6#5]` | LIB-142 |
| `max: 1200` returns 1,200 pixels on the longer side, or the original size when smaller `[118/6#6]` | LIB-144 |
| A chart holding a number found in no cited record is dropped `[118/6#7]` | LIB-148 |
| The app shows a library picture with its credit line, and shows the refusal for an asset without a record `[118/6#8]` | LIB-136, LIB-138, LIB-145 |
