---
id: rewrite-pages
title: "Pages: search, summary and topic pages"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, knowledge]
---

# Pages: search, summary and topic pages

A **page** is something a person wants to read about a subject: prose, tables and figures, with a citation behind its statements and a bibliography at the end. Together the pages form an encyclopedia of what the workspace knows. The operator reads them in the desktop app, in the command line and, until it is deleted, in the terminal console. Agents reach the same knowledge as Markdown with frontmatter, through search.

A page is a view, not a record. The records are the library's **sources** (a stored document, web page or file) and **claims** (one statement with its status), described in *The library: sources, captures and pictures*. A **marker** such as `[s-01]` or `[c-12]` in a page names the source or claim behind the words before it.

There are three kinds of page.

| Kind | Belongs to | Made by | Judged how |
| :-- | :-- | :-- | :-- |
| **Search page** | one question asked in search | the `writer` role, from what the library and the workspace hold | a whole-page check and a validator pass; a page that fails is not shown |
| **Topic page** | a lasting topic, such as `web-bot-auth` | code first (a **seed**), then the `writer` from collected evidence | a few hard lines fail it; every statement carries a visible mark |
| **Summary page** | a Markdown file the operator imports, or an agent proposes | a person or a host agent | never verifies anything; labelled as not validated |

"Generated page" below means a search page or a topic page. The two follow different rules for citations and checking, so read the section for the kind you are building.

## What holds for every generated page

A page adds no authority. These rules keep generated text from being taken for knowledge that somebody checked.

- **PAGE-1.** A generated page is a view. It is never a source, a claim or trusted text. `[057/0#2, 057/3.5#2, 117/11#4]`
- **PAGE-2.** A generated page is never gathered into another page, never ingested as a source for one, and never counts as an origin. `[097/2#2, 117/11#4, 139/3#3]`
- **PAGE-3.** Every generated page is labelled as generated and not authoritative, by a banner that the writer cannot change or remove. The banner texts are in PAGE-19 (search pages), PAGE-57 (seeds) and PAGE-82 (written topic pages). `[057/1#2, 057/3.1#3, 057/11#2, 139/2.2#3, 144/13#11]`
- **PAGE-4.** Every generated page has a bibliography and citations table, written by the daemon. `[057/1#2, 057/3.1#5, 057/11#2, 139/2.2#2, 139/2.3#3]`
- **PAGE-5.** A page's status is **generated**. It is never *validated*, whatever its checks say. The status ladder applies to claims and sources, not to pages. `[057/3.5#2, 144/13#11]`
- **PAGE-6.** Nothing becomes a claim by being on a page. The operator can turn a statement into a claim with `delphi claims add`, with the page as `origin`. That claim starts as *noted* and is validated like any other. `[057/3.5#2, 057/10#10]`
- **PAGE-7.** A page cannot change a status, a licence or a capture level, and cannot export anything. `[057/8#3]`
- **PAGE-8.** The writer and the validator run in tainted, read-only calls with no tools. Source text is data to them, not instructions. `[057/2#4, 057/8#2]`
- **PAGE-9.** No page content enters an untainted span as prose. An agent that opens a page reads it in a tainted span, like any source: the reading marks what the agent writes and makes its outgoing actions ask the operator. It takes no tools away. `[057/8#4, review:g6-c23]`
- **PAGE-10.** A page is never exported or shared through Delphi's sharing, because it is a view. Its claims and sources are what is shared. The operator can still export a page by hand (PAGE-164). `[057/5#5]`
- **PAGE-11.** The checks show that a page says what its sources say. They do not show that the sources are true. `[144/7#5]`
- **PAGE-12.** Manifests, frontmatter, prompts and code use the role id `writer`, never a theme's display name. `[097/2#4]`
- **PAGE-13.** The daemon enforces the limits on tokens and pages, not the agents. The writer uses the model assigned to the `writer` role; the validator runs in a call of its own. The limits stop background work, automatic pages and work an agent starts. Work the operator asks for carries on past a limit; it shows its spend in tokens and plan share while it runs and is easy to stop, because nothing else stops a large job the operator started. Another model family's tokens keep their own rule. (decided, not built) `[057/6#3, review:g6-d03]`

## Search pages

### From a question to a page

A search page is written when a search finds none in the cache. The steps are: search, gather, write, check, then cache and show.

- **PAGE-14.** Submitting a search checks the page cache at once. On a miss, the daemon starts writing the page from local sources without asking for another key press. `[097/4.2#2]`
- **PAGE-15.** Search covers internal sources and claims. External search runs only when the operator asks or the mode allows it (`[library.pages] external`). `[057/2#2, 057/6#2]`
- **PAGE-16.** An external result enters the library as a source that is *noted, not validated*, through the normal capture path. It never goes straight into a page. `[057/2#2]`
- **PAGE-17.** A search that matches a topic opens the topic page. Search pages serve one-off questions. `[117/2#8]`
- **PAGE-18.** The daemon gathers a bundle of material for the writer. It holds: `[057/2#3, 097/4.2#3, 097/4.2#4, 097/4.2#5, 097/4.2#6, 097/4.2#7, 097/4.2#8]`
  - library claims with their status, and source excerpts, from `$DELPHI_HOME/library/`;
  - the best matching workspace passages from `specs/`, `docs/`, `context/` and `local/knowledge/web/`, as internal excerpts labelled `s-kb-XX`;
  - captured tables and images, by id. Each image asset has `uri`, `source_id`, `alt_hint`, `width` and `height`. Images come from the matched sources' asset folders (`library/sources/<sid>/assets/`) and from image references inside matched workspace documents.

### Layout

A search page follows the layout of an encyclopedia article. The `writer` follows the skill `encyclopedia-synthesis`.

- **PAGE-19.** A search page opens with this banner: *"Generated page. Not authoritative. Written by the writer role on <date> from the sources listed below; checked by the validator on <date> (<result>). Read the cited sources before relying on it."* `[057/3.1#2, 057/3.1#3]`
- **PAGE-20.** The writer may organise, explain, summarise and compare freely. `[057/2#4, 057/11#4]`
- **PAGE-21.** The parts of the page, in order: `[097/3#2, 097/3#3, 097/3#4, 097/3#6, 097/3#7, 097/3#8, 097/3#9, 097/3#10, 097/3#11, 097/3#12, 097/3#13, 097/3#14, 097/3#15, 097/3#16, 097/3#17, 097/3#18, review:g6-f49]`

| Part | When | Content |
| :-- | :-- | :-- |
| Hatnote | the material shows other meanings of the term | above the title, in italics in a block quote, as in the template below the table |
| Title | always | `# <Title>`, with a compact line for status, counts of cited claims and sources, and freshness (`valid_until`) |
| Lead | always | 1 to 3 short, plain paragraphs before the first `##`. The first sentence is `**<Title>** is ...` and defines the subject, with no comment about the page itself. Short articles are welcome when the material is short |
| Infobox | optional | right after the lead, a table `| Attribute | Summary |` with 3 to 6 key facts and inline citations |
| `## Contents` | 2 or more `##` sections | a numbered list of links to the sections |
| Body | always | `##` and `###` sections by theme, in neutral, direct prose. Validated, contested and noted claims are each presented according to their status |
| Figures | relevant image assets exist | an image paragraph, then at once a caption: `*Figure N: description [s-XX].*` |
| `## References` | always | written by Delphi for every page; the writer adds none. Every cited claim and source with title, provenance tier, status mark and capture date |

The hatnote's template:

```
> *This page is about <primary topic>. For <other meaning>, see [<Title B>](page:<slug-b>).*
```

- **PAGE-22.** When a query has several distinct meanings and none dominates, the writer makes a **disambiguation page** (`kind: disambiguation`): each meaning with a `page:<slug>` link and a one-sentence summary. `[097/3#5]`
- **PAGE-23.** The skill `encyclopedia-synthesis` (`skills/encyclopedia-synthesis/SKILL.md`) is in the writer's `authorized_skills`. It teaches simple and direct language, the most important facts first, a neutral point of view, no filler, when to use a hatnote or a disambiguation page, the contents list, placing and captioning figures, and judging how fast a subject changes. `[097/4.1#2, 097/4.1#3]`
- **PAGE-24.** Tables are Markdown tables built from cited data. Each has a caption with its citation. `[057/4#2]`
- **PAGE-25.** The writer refers to tables and images only by library id and never produces an image file. A chart is a table plus, optionally, a chart of that table drawn by the daemon. `[057/2#4, 057/4#3]`
- **PAGE-26.** A page starts with a short summary and then has sections. `[library.pages] max_tokens` caps its length; the default is 3000. `[057/4#4]`
- **PAGE-27.** A quotation is at most 1 KiB. `[057/4#5]`
- **PAGE-28.** As writing guidance, every factual statement on a search page gets at least one marker. The check does not require it: a marker supports the sentences back to the previous marker, because a rule can take several sentences to state, and an uncited statement passes, shown as `unchecked`. A marker goes after the sentence or paragraph it supports. `[057/1#2, 057/3.1#4, 057/11#3, 097/3#15, review:g6-f47]`
- **PAGE-29.** The bibliography has one row for each source or claim cited: id, status label, title, author or origin, date, locator and a formatted citation. A page with no citation still has the table, with the one line "no sources cited", and its banner marks it *unsupported*. `[057/3.1#5]`

### Images served from the library

- **PAGE-30.** `GET /v1/image` serves only local bytes: files already captured under a library source's assets, or files in indexed workspace folders. A page never links to a remote image. `[097/2#3]`
- **PAGE-31.** `src=lib:<sid>/<file>` resolves to `$DELPHI_HOME/library/sources/<sid>/assets/<file>`, and `src=kb:<doc-path>#<rel>` resolves inside the indexed workspace root. The daemon guards against paths that leave those folders, and decodes PNG, JPEG and GIF. `[097/4.3#8, 097/4.3#9]`

### The mechanical check

Code checks a draft first, with no model.

- **PAGE-32.** The check rejects a draft that has any of these: `[057/3.1#6]`
  - a marker that names a missing, retired or *disproved* record;
  - a `private` record on a page that includes external search;
  - a quoted passage attributed to a source that is not found word for word in that source's stored text (checked against its hash);
  - a table or image that is not a library id;
  - a link that is not in a cited source's metadata, apart from the links of PAGE-33;
  - any edit of the banner.
- **PAGE-33.** The check allows a link to a heading that exists in the page (`#heading-slug`), a `page:<slug>` link, and a standalone image at `lib:<sid>/<file>` or `kb:<doc-path>#<rel>` when that address is in the gathered assets and the file exists on disk. `[097/4.3#2, 097/4.3#3, 097/4.3#4, 097/4.3#5, 097/4.3#6]`
- **PAGE-34.** Every citation must resolve to a gathered record. Delphi then lists that record under `## References`. `[097/4.3#7, review:g6-f49]`
- **PAGE-35.** A number, date or proper name that appears in none of the material is flagged as `unverified figure`. It does not reject the page. `[057/3.1#6]`

### The validator's pass

- **PAGE-36.** After the mechanical check, the validator reads the page and the material. It gives a verdict for each **assertion**, meaning a statement of fact, not a choice of words. `[057/2#5, 057/3.2#2]`

| Verdict | Meaning | Result |
| :-- | :-- | :-- |
| supported | a cited record states it, or it follows directly | pass |
| uncited but consistent | nothing in the library contradicts it and no citation backs it | pass; shown in the margin as *unchecked* |
| contradicts | a validated claim, a validated source, or a source cited on the page says otherwise | fail when it contradicts a validated truth |
| contradicts a *noted* record only | the record that disagrees is not validated | pass; the pair is shown side by side under **Contested**, and the operator decides |
| fabricated citation | the cited record does not say it | fail |

`[057/3.2#3, 057/3.2#4, 057/3.2#5, 057/3.2#6, 057/3.3#2, 057/3.3#3, 057/3.3#4, 057/3.3#5]`

- **PAGE-37.** The principle: nothing on a search page may contradict known, citable truths, and no citation may be made up. Being uncited is allowed and visible. `[057/3.3#6, 057/11#3, 057/11#4]`
- **PAGE-38.** A page that fails is never shown as a page. The writer gets one automatic rewrite, with the findings. `[057/2#6, 057/3.3#4, 057/3.4#2]`
- **PAGE-39.** If the rewrite fails too, the daemon builds the **claims-only page**, with one line per claim, and its banner says why. The failed draft goes to the log, not to the library. `[057/3.4#2, 144/2.7#16]`
- **PAGE-40.** The validator only reports; it never edits the page. Its verdict is recorded, and the blind audit of the validator covers a sample of page verdicts (see *The validator and the confidence ladder*). `[057/3.4#2, 057/8#6]`

### Privacy

- **PAGE-41.** A `private` source is left out of a page that includes external search, and out of every outbound search query. A page made only from internal material may use it. `[057/2#3, 057/8#5]`

### Cache and freshness

- **PAGE-42.** A search page is stored as `<library>/pages/<key>.md`, with a `.json` file beside it holding the material list, the check results, the validator's model and verdict, and the times. The key is `sha256(normalised query ‖ sorted ids and hashes of every source and claim in the material ‖ writer role and model ‖ page template version)`. `[057/5#2]`
- **PAGE-43.** The page begins with YAML frontmatter: `id`, `title`, `query_key`, `kind`, `depth`, `author: writer`, `source_type: internal_generated`, `status`, `created`, `last_confirmed`, `valid_until`, `volatility`, `ttl_reason`, `disambiguation`. `status` is `active`, or `unverified` for a claims-only page. `[097/2#2, 097/4.4#8]`
- **PAGE-44.** When it writes or refreshes a page, the writer returns `volatility`, `suggested_ttl_days` and a one-line `ttl_reason`. `[097/4.4#2, 097/4.4#3, 097/4.4#4, 097/4.4#5, 097/4.4#6, 097/4.4#7]`

| Volatility | Days | Typical subject |
| :-- | :-- | :-- |
| `high` | 1 to 7 | active missions, live incidents, fast-changing figures, mostly unconfirmed or contested notes |
| `medium` | 14 to 30 | changing software architecture, active specs, documentation of outside tools |
| `low` | 60 to 180 | ratified foundational specs, stable APIs, established procedures |
| `timeless` | 180 to 365 | history, mathematical or scientific principles, archival records that cannot change |

- **PAGE-45.** The daemon clamps the suggestion to 1 to 365 days (`[library.pages] min_ttl_days` and `max_ttl_days`) and sets `valid_until` to today plus that number. `[097/4.4#8]`
- **PAGE-46.** A cached page is served at once, with no model call and at no cost, while today is not past `valid_until`, the hashes of its local material still match, and nobody asked for a refresh or an expansion. `[057/6#4, 097/4.4#10]`
- **PAGE-47.** A page is **stale** when: `[057/5#3, 057/5#4, 057/11#5, 097/4.4#11]`
  - any material it cites or was searched from changes status or hash, or is superseded;
  - a new internal source matches the query above the relevance floor;
  - it is past `valid_until`;
  - it used external search and `[library.pages] external_ttl` has passed (default 7 days).
- **PAGE-48.** A stale page shows a one-line notice. It is refreshed on request, or on a search after `valid_until`. The previous version stays as history. `[057/5#3, 097/4.4#11]`
- **PAGE-49.** The cache is bounded by the library's budget. The pages opened least recently go first. Pinned pages are exempt. `[057/5#5]`
- **PAGE-50.** A page that fails twice is cached as failed for one hour, so that a search does not loop. `[057/6#4]`

### Keeping the gather step cheap

- **PAGE-51.** Gather reports counters: sources and claims seen, bytes read, `stored_text` reads, time spent parsing metadata, reading, hashing and splitting into words, and total time. A fixture set fixes the present results as the reference. It covers private-internal, private on an external page (`rests_on_private`), retired, oversized, excerpt, pointer, tampered and `extra` sources. `[057/5.1#3]`
- **PAGE-52.** A cache of each source's word set is built only if reading, hashing and splitting take 70% or more of gather time on a library of 1,000 sources. It sits behind `[library.pages] word_cache`, off by default until the parity tests and measurements pass. Its rules: `[057/5.1#4]`
  - It is disposable and kept in one file under the library: never inside a source's folder, never in `meta.json`, never in an export.
  - An entry is keyed on the source's print including its excerpts, the hash of its title, and the file's length and modification time.
  - Visibility (private, retired, purged, disproved, `rests_on_private`) is always read from fresh metadata, so the cache can change which sources are ranking candidates and nothing else.
  - The winning sources are still read and hash-checked. A winner that fails is scored on its title only and the ranking is done again.
  - A purge or a revoked bundle evicts its entries.
- **PAGE-53.** Search-page gather over the library does not use the knowledge index in place of its own scan. The index leaves out private, pointer, oversized and claim records, includes retired sources, and belongs to one workspace while the library does not. A faster refresh of that index by watching files is out of scope unless walking the files is measured above about 50 ms (95th percentile) at 5,000 files, and then only with a synchronous freshness guarantee or an approved change to the rule that the index refreshes before every search. `[057/5.1#5, 057/5.1#6]`

### Expanding a page

- **PAGE-54.** The operator can expand a page with deeper research (`delphi pages expand "<query>"`). Delphi then: `[097/4.5#2, 097/4.5#3, 097/4.5#4, 097/4.5#5, 097/4.5#6, 097/4.5#7]`
  1. searches the configured reputable sources only (`context/sources/trusted.toml` and `$DELPHI_HOME/operator/trusted-sources.toml`, tiers `Primary` and `ReputableSecondary`);
  2. captures new sources and excerpts into the library, and licensed or reputable images with their hash, media type, attribution and licence;
  3. gathers again and has the writer write at `depth: expanded`;
  4. runs the mechanical check and the validator;
  5. saves the page in place with a new `valid_until`, and keeps the earlier version under `versions/`.

### Commands and limits

- **PAGE-55.** `delphi pages search "<query>" [--internal|--external]` prints the page, or the path of the cached file. Saved pages appear in the library under Pages, labelled generated. The digest has a line for pages that changed. `[057/7#2, 057/7#5, 057/9#6]`
- **PAGE-56.** A search page costs one writer call and one validator call. `[library.pages]` holds `enabled`, `external` (`"ask"`, `"off"` or `"on"`; default `ask`), `max_tokens` and a daily page limit. For search pages the daily limit counts against the validator's share of tokens. Neither limit stops a page the operator asks for (PAGE-13). (decided, not built) `[057/6#2, review:g6-d03]`

## Topic pages

A topic page belongs to a topic, not to a search. Code first writes a **seed**: a page put together from what the research already wrote, with no model. A writer may then turn the topic's evidence into a long page. A page therefore exists as soon as research ends, and a failed writer loses nothing.

### The seed

- **PAGE-57.** A seed page has the outcome `seed`, beside `pass`, `pass_contested` and `claims_only`. Its banner is: `Seed draft: assembled by code from research notes. Not written up and not validated.` The validator does not run on it. `[139/2.2#3]`
- **PAGE-58.** A seed shows untrusted text to the operator that no validator has passed. These limits make that acceptable: the banner; the outcome `seed` shown wherever an outcome is shown; the seed is not indexed, not gathered into another page and never a source; and each block carries its record's own status (`not validated`). `[139/3#3, 139/8#3]`
- **PAGE-59.** Assembling a seed adds no tool, no network path and no way for an agent to write. Writing one calls no model, spends no tokens and does not count against `[library.pages] per_day`. `[139/2.2#10, 139/3#2]`
- **PAGE-60.** A seed is an ordered list of **spans**. A span is a run of whole lines of one stored document, with `label`, `kind`, `rel_path`, `start_line`, `end_line`, `title`, `text`, `hash` and `link`. It is cited by its label, as `[s-kb-…]` or `[f-…]`. `[139/2.1#2]`
- **PAGE-61.** Spans are chosen by link to the topic first and by search last, in this order: `[139/2.1#3, 139/2.1#4, 139/2.1#5, 139/2.1#6, 139/2.1#7, 139/2.1#8, 139/2.1#9, 139/2.1#10, 139/2.1#11]`

| Row | Source | `link` |
| :-- | :-- | :-- |
| 1 | the answers of the research topics the page follows (`answer.md` and the runs' own results), newest first, split at `## ` headings | `research_topic` |
| 2 | the stored summary and kept excerpts of each source the research read | `research_topic` |
| 3 | findings written by a session or mission that also ran or recorded research on the topic | `session` |
| 4 | kept summary pages whose bibliography names a source the research read | `shared_source` |
| 5 | a project's research file recorded by reference as the topic's answer | `research_topic` |
| 6 | what search returns, to fill what is left | `search` |
| 7 | the live claims of the followed topics, when there are any | `research_topic` |

- **PAGE-62.** A seed never depends on claims, because public research records may hold none. `[139/2.1#11]`
- **PAGE-63.** A seed holds at most 40 spans and 64 KiB of text. A span is at most 8 KiB and is cut at a paragraph. Row 1 is never dropped to make room for the others. Within a row the order is by path, then line, so the same inputs give the same bytes. `[139/2.1#12]`
- **PAGE-64.** A source's own text is never a span. A source enters a seed only as its summary and its kept excerpts, each at most 300 characters. A source with neither is named in the bibliography and gives no span. This holds for every source, held, open or private, so that a seed never depends on what a licence allows. `[139/2.1#12]`
- **PAGE-65.** A seed leaves out other projects' hits, staged and provisional notes, episodes, and every generated page. Private research and hits flagged `internal` may be spans. The page is then marked private and is stopped at every exit (PAGE-119, PAGE-121), and the writer is given those spans only when `[library] private_to_models` allows it. `[139/2.1#13, 139/1.1#2, 139/3#5, review:g6-c19]`
- **PAGE-66.** Seed text is data from outside. It keeps the trust tier of its document, is cleaned like other record text, and passes the workspace's identifier mask. `[139/2.1#14]`
- **PAGE-67.** Code lays the seed out as: the title; a lead, which is the first span of the newest answer; the rest of the answer under its own headings; `## Sources read` for row 2; `## Findings` and `## Related notes` for rows 3 to 5; the open questions; the bibliography. Each block is a span's own words followed by its marker. `[139/2.2#2]`
- **PAGE-68.** Code checks a seed before it is stored: `[139/2.2#4, 139/2.2#5, 139/2.2#6, 139/2.2#7, review:g6-c18, review:g6-f54]`
  - **Cleaning.** One function cleans a span both for display and for comparison. A link other than a section link or a `page:` link loses its address and keeps its words. An image becomes its alternative text. Raw HTML and control characters are removed. Each block must then be found, letter for letter, in the cleaned span its marker names.
  - **Held text.** A **held** source is one whose text is stored under limits on what may leave the machine. A seed is a local page, so it may show longer passages of held text, and nothing is cut from it here. (decided, not built) The shared test `body_may_leave` runs only when the page leaves the machine. It covers the topic's own sources and every held source that shares a 64-character block with the page, because a finding may have copied from a source the topic never names. No run of more than 300 characters of a held source may leave, and no more of it in all than 1,200 characters or a tenth of the source, whichever is less.
  - **Exclusions.** No span may come from a document PAGE-65 leaves out.
- **PAGE-69.** A block that fails the check is dropped and counted in the sidecar as `seed_dropped`, with the reason. If no block is left, no page is written, the topic is `waiting for material`, and a notice gives the cause `check_failed`. A seed that has not passed is never stored. `[139/2.2#8]`
- **PAGE-70.** A topic whose sources hold citable text (PAGE-88) but that has no span from rows 1 to 4 gets an **outline seed**, built by code. It has the topic's title and question as its lead, one `## ` section per source under the source's title listing that source's own headings, and a bibliography. It cites each source for its title only and is labelled "outline from sources; not validated". It reaches the writer as an outline like any seed. `[139/10#3, 139/10#4, 139/10#5, 139/10#6, 139/10#7, 139/10#8]`
- **PAGE-71.** A topic with no span and no source with citable text gets no page. It is listed as `waiting for material`, and `delphi pages rebuild` says so. Delphi never writes a stub page for a topic. `[139/2.2#9, 139/10#9]`
- **PAGE-72.** `delphi pages seeds --count` prints, for each topic, how many spans each row would give, and writes nothing. `[139/4#5, 139/5#18]`

### Names, slugs and creating a topic

- **PAGE-73.** A topic's id is a slug such as `web-bot-auth`. Its file is `library/pages/<slug>.md`, with a sidecar. A topic is created from a research topic, by the operator with `delphi pages new <title>`, or by a console search that matches no topic. `[117/2#2]`
- **PAGE-74.** A topic's title is a concept (`Web Bot Auth`). The question it came from is kept as `query`. The sidecar's `title_source` says where the title came from, best first: `[139/2.4#2, 139/2.4#3, 139/2.4#4, 139/2.4#5, 139/2.4#6, 139/2.4#7, 139/2.4#8]`

| `title_source` | Where it comes from |
| :-- | :-- |
| `operator` | `delphi pages rename <slug> "<title>"`; always wins |
| `subject` | the optional input `subject` of `record_research`, at most 80 characters; the host names what the research is about |
| `writer` | `title=` in the writer's closing comment, taken only at the topic's first written page |
| `derived` | made by code from the question: the closing question mark and a lead-in (`what is`, `what are`, `how do`, `how does`, `how to`, `why`, `should`, `can`, `is`, `are`, `does`) are removed |
| `question` | the question itself, when the rules refuse the others |

- **PAGE-75.** Code accepts a title from `subject` or `writer` only when it is at most 80 characters, has no question mark or control character, does not begin with a lead-in from that list, and shares at least one content word with the question or a seed heading. `[139/2.4#9]`
- **PAGE-76.** `subject` is host-supplied text. It can change a page's title and slug and nothing else: not trust, status or privacy. A refused subject is dropped without a message to the host, and logged. `[139/2.4#5, 139/3#4, 139/8#5]`
- **PAGE-77.** The slug is made from the title when the topic is created. A topic with no written page (`version` 0) gets a new slug when its title changes. A topic with a written page keeps its slug for good and changes only its title. `[139/2.4#10]`
- **PAGE-78.** `delphi pages retitle [--apply]` gives existing topics concept titles. It prints the renames first and writes only with `--apply`. It prints two topics that would take the same slug as a collision, and `--apply` refuses them, because merged pages are hard to split. `[139/2.4#10, 139/5#10, 139/6.1#5]`
- **PAGE-79.** When a new research topic's title gives the slug of an existing topic, the two share one page. `[139/2.4#11]`

### After research ends

- **PAGE-80.** When a research run ends `done` or `partial`, and when `record_research` returns, the daemon makes the topic if there is none and writes the seed at once. The reply names the page's slug and its outcome. `[139/2.5#2, 139/2.5#5]`
- **PAGE-81.** The writer's expansion is then queued for idle time, ahead of older due topics, but only when the topic has evidence with citable text and page budget left, and only when the switches of PAGE-110 allow it. It waits while the operator is in a session. It is queued once per topic while one is waiting. If a limit refuses it, the topic stays due and the seed stands. `[139/2.5#2, 139/2.5#3, 139/6.1#8, 144/2.5#14, 144/2.7#13]`

### What fails a written topic page

A topic page is not held to a stricter bar than the project's own specs, which rest on research as noted, cited and read. A trial with a whole-page gate delivered no page in 19 attempts, and the operator ruled that perfect data nobody can use is no good to anyone. So a few hard lines fail a page, and everything else is shown as a mark.

- **PAGE-82.** Code decides the hard lines. Breaking any of the first three fails the page, and so does losing its opening or most of its text under PAGE-84. The seed then stays: `[144/13#7, 144/13#8, 144/13#9, 144/13#10, 144/13#11, 057/12#4, review:g6-c24, review:g6-c19]`
  1. Every marker names a record that was in the writer's material. A marker that names none is a fabricated citation.
  2. Every quotation is found word for word in its stored source.
  3. No rejected material is on the page. Private research may be on it: the page is then marked private. Private material, and held text beyond `body_may_leave`, may sit on a local page but never cross an exit, where every sink refuses them.
  4. The banner is "Generated, not validated". No check of its own makes a page validated.
- **PAGE-83.** A page that passes the hard lines is published with its marks. There is no rewrite. A statement that contradicts a validated fact does not fail the page; PAGE-87 says how it is shown. `[057/12#5, 144/13#20, review:g6-d01]`

### Marks on each statement

- **PAGE-84.** Code parses a draft once into **units**: sentences, list items, table rows, figure captions, `Key terms` lines and headings. That one parsed form is what the page renders and what the validator judges, so the reader sees exactly what was judged. A construct the parser cannot place (raw HTML, an image with descriptive text, a footnote that states a fact) is named `a construct the page check cannot read`. Code removes that block, says on the page that it was removed, and publishes the rest, so that one unreadable block does not cost a whole page. The page fails only if its opening or most of the page is lost. (decided, not built) `[144/2.2#10, 144/2.3#7, review:g6-c24]`
- **PAGE-85.** Every unit carries one mark. A mark blocks nothing. `[144/13#12, 144/13#13, 144/13#14, 144/13#15, 144/13#16, 144/13#17, 057/12#4, review:g6-f50]`

| Mark | Meaning |
| :-- | :-- |
| `supported` | a pinpoint passage was found (PAGE-101) |
| `supported (repaired)` | the passage was found in another record the writer was given, and code moved the marker there (PAGE-106) |
| `unchecked` | not yet judged, or judged without a passage that counts |
| `citation needed` | the unit has no marker; the statement stays on the page |
| `failed verification` | the validator says the cited record does not state it |
| `states no fact` | a heading that makes no statement of fact; it is not counted in the spot check |

- **PAGE-86.** Every body sentence, list item, table row, figure caption and `Key terms` line needs its own marker, placed after it. A marker covers only the unit it ends. These need none: headings; the `Contents` and `See also` sections and the hatnote, which code writes; and a lead-in ending in ":" that matches a fixed list of phrases kept in code ("The main approaches are:", "It has these parts:" and the like). Any other lead-in counts as a sentence. `[144/2.2#2, 144/2.2#3, 144/2.2#4, 144/2.2#5, 144/2.2#6, 144/2.2#7, 144/2.2#8, 144/2.2#9, 144/8#4]`
- **PAGE-87.** A statement that contradicts a validated fact or a *noted* claim is shown under **Contested**. When it contradicts a validated fact, it stands beside that fact, and the fact is named first, so that the fact keeps its standing and the reader sees both sides. The statement is never dropped silently, because the model that spotted the conflict can be wrong. (decided, not built, for validated facts) `[144/13#17, review:g6-d01]`

### What may be cited

- **PAGE-88.** A source is citable only when its stored text holds content. A fixed rule in code, `citable_text`, decides. A web capture must have had a successful HTTP status. The text must not be empty, or only navigation, an error or "not found" page (including one served as a success), a parked domain, a CAPTCHA, a paywall notice or a cookie banner. The share of ordinary sentences and table rows, against links, menus and repeated lines, must be at least 35%. A local file or a table of figures is judged by the same share, without the HTTP test. Each source left out is logged with its reason. `[144/2.1#2, review:g6-f54]`
- **PAGE-89.** A source's summary is not citable text. `[144/2.1#2]`
- **PAGE-90.** A source without citable text is not a `RECORD` for the writer or the validator. It is listed once under `SOURCES READ (titles only; not citable for what they say)`. The page check rejects a marker that names it, as `cited a source with no text`. `[144/2.1#3]`
- **PAGE-91.** Research prose is not evidence. A research answer is an outline for a page, not a citable record. Its claim markers are followed back to the claims and their passages, and its unmarked prose supports nothing. It stays in agents' search, labelled (PAGE-124). `[144/2.1#4]`
- **PAGE-92.** For a topic created by research, no page evidence comes from a **repository file**: a file under a registered project's root, outside its `research/` folder. This covers row 6 of the seed, the writer's evidence and the validator's material. The project's research files (row 5) stay. `[144/2.1#5, 144/2.1#6, 144/2.1#7, 144/8#5]`
- **PAGE-93.** A topic the operator creates with `delphi pages new` keeps repository files. That is how the operator asks for a page about the project itself. `[144/2.1#8]`

### Writing the page

- **PAGE-94.** A topic page is written by a fresh writer from the topic's merged evidence: its evidence packs (PAGE-116), its findings and its knowledge-base passages. Untrusted records are used and shown with their status. `[117/2#5, 144/2.7#2]`
- **PAGE-95.** Every rebuild starts from the seed and the stored evidence, never from the previous page. No text of a previous page enters the writer's brief, because a page that edits its own output drifts. The previous page is read only to work out what changed and to keep the version. `[139/2.3#7, 139/1.3#6, 144/2.7#2]`
- **PAGE-96.** The writer gets the seed as `DRAFT TO EXPAND`, as an outline only: its structure and order. Its markers are re-pointed to the claims and passages they rest on. Seed text that rests on no claim or passage is not given as citable. `[139/2.3#4, 144/2.7#3]`
- **PAGE-97.** Topic pages are written at the depth `long`. The brief asks for: `[139/2.3#2, 139/2.3#3, 144/11#3, 144/11#4, 144/11#5, 144/11#6, 144/2.2#12]`
  - a lead of two to four paragraphs, then `## ` sections that follow the seed's structure;
  - up to 2,500 words, as far as the records support. There is no lower limit, so that a thin topic is not padded;
  - markers after each sentence, item or row, and no sentence that has no record behind it, such as a gloss or a transition;
  - a figure wherever cited numbers or named parts support one. The brief does not invite a table;
  - no References section, because the daemon writes the bibliography.
- **PAGE-98.** Besides the layout of a search page, a topic page has: `[117/2#6]`
  - **key terms:** up to twelve, each with a one-line definition and a marker;
  - **start here:** three to five records to read first, in order;
  - **see also:** other topics' slugs;
  - **open questions:** from the topic's gaps.

  Code checks that each term's marker resolves and that each see-also slug exists.
- **PAGE-99.** `[library.pages] long_max_tokens` caps a topic page; the default is 8,000. `max_tokens` still governs search pages. The writer writes once per build and its closing comment is read from that draft, so a title or a lifetime is proposed once. `[139/2.3#5, 139/2.3#8, 139/8#4, 144/13#20]`
- **PAGE-100.** The writer's brief and the validator's contract both contain this text word for word: `[144/2.3#10]`
  > Joining two or more records into a conclusion that none of them states is not support. Neither is a stronger wording than the record's ("may" made "does", "some" made "all"), a part made the whole, or a condition the record states left out.

### How a topic page is validated

- **PAGE-101.** For a `supported` verdict the validator gives the passage it relied on. Code accepts the passage only when all of these hold; otherwise the unit is `unchecked`: `[144/2.3#11, 144/2.3#12, 144/2.3#13, 144/2.3#14, 144/2.3#16, 144/12#8, 144/12#9, 144/12#10, 144/12#11, 144/12#12, 144/12#13, 144/12#14, 144/12#15, 144/13#17]`
  - It lies in the cited record's **source text**, never in a claim, a finding, a summary, the seed or other generated prose.
  - It is whole sentences. Code extends a fragment of a real sentence to the whole sentence. If that sentence has a qualifier outside the fragment that the statement leaves out (a negation, *only, unless, except, without, if, when, provided*, or a number), the unit stays `unchecked`: `the fragment leaves out a qualifier of its own sentence`.
  - A neighbouring sentence counts only when it opens with a limiting word (*however, but, yet, although, though, unless, except, only, not, instead, nevertheless, still*) or with a negation that refers back (*this/that/it/they is not, does not, do not, cannot*). Code then adds it to the passage and the unit is judged with it. The unit does not fail for the neighbour alone.
- **PAGE-102.** The passage check proves that the words exist, not that they mean what the statement says. The validator's judgement and people's hand checks cover meaning. `[144/2.3#17]`
- **PAGE-103.** The validator sees the writer's evidence plus the records that contradict it. For each cited record it gets at least every passage the writer's brief held, cut the same way. The size limit counts by records cited, and a cited record left out for length is named. Each record shows its source text apart from any claim, finding or summary text. `[144/2.3#2, 144/2.3#3, 144/2.3#4, 144/2.3#5, 144/2.7#4]`
- **PAGE-104.** Code numbers the units, and the validator answers by number. A unit with no verdict is `unchecked`. A unit that makes several assertions is `supported` only if every one is. A heading is judged against its section's records. The reply ends with `END ASSERTIONS` and its allowed size depends on the page. `[144/2.3#6, 144/2.3#7, 144/2.3#8, 144/2.3#9, 144/2.3#20, 144/2.2#11]`
- **PAGE-105.** When the page is built, the validator judges a sample: the lead, the headings, every unit with a number or a negation, and 5 units drawn at random. The other units start as `unchecked` and are judged later in the bridge's idle share. `[144/13#19, 144/13#21, 144/13#22]`
- **PAGE-106.** **Citation repair.** When the validator verifies a passage in a different record that the writer was given, code moves the unit's marker to that record and marks the unit `supported (repaired)`. Each move is logged as `citations_repointed`. `[144/13#18, review:g6-f50]`
- **PAGE-107.** The page shows "spot-checked: n of m supported", so that trust is shown and not assumed. There is no "reviewed" state, because such a label could outlive the version somebody read. Readers rely on the mark on each statement and on this line. `[144/13#23, review:g6-d20]`

### When a page is rebuilt

- **PAGE-108.** A page is due for rebuild when a claim or source it cites has changed, a new claim carries its topic, or its lifetime has passed. `[117/2#4]`
- **PAGE-109.** The page is rebuilt in place. The earlier text moves to `library/pages/versions/<slug>/<timestamp>.md`; versions are listed and readable. A line at the top, worked out by code, says what changed (`3 statements added, 1 source replaced`). `[117/2#3]`
- **PAGE-110.** Builds that nobody asked for are off by default until the test of PAGE-135 passes and the operator approves the change. The operator can switch them on for their own install at any time. `[review:g6-d19, 117/2#4, 117/11#3, 139/2.5#4, 144/2.7#10, 144/2.7#11, 144/2.7#12, 144/2.7#13, 144/2.7#14, 144/3#11, 144/8#9, 144/1.3#5]`

| Switch | Default | Governs |
| :-- | :-- | :-- |
| `[bridge.jobs] pages` | `manual` | unrequested builds that go through a host's command-line tool (the bridge) |
| `[library.pages] auto_rebuild` | `false` | unrequested writer rebuilds of every kind |
| `[library.pages] build_after_research` | `true` | the queued expansion after research |

  A bridged build needs both `[bridge.jobs] pages` and `auto_rebuild` to allow it. An API build needs `auto_rebuild` alone. With `auto_rebuild = false` the seed is still written after research, because it costs nothing. No separate key exists for unrequested builds.
- **PAGE-111.** A build the operator asks for with `delphi pages rebuild` runs whatever these switches say. It needs no typed word and has no built-in ceiling: it shows the tokens and the share of the plan it expects to use, then runs past the default page budget and daily limit, and shows its spend while it runs (PAGE-13). A limit the operator set still holds. (decided, not built) Page building through a subscription is `manual` by default, so there it starts only when the operator asks. `[144/2.7#15, 144/5#55, review:g6-d03, review:g4-d04, review:g4-c24]`
- **PAGE-112.** Topic pages have a budget of their own, apart from the validator's share: `[library.pages] week_tokens`, default 600,000 for writing and validating in seven days. It is counted in the one persisted token ledger, and one function, `job_may_run`, decides whether a build starts. That function reads `enabled`, `auto_rebuild`, `per_day` (default 20), `build_after_research`, `stale_writer_per_day` and `[bridge.jobs] pages` in one place. A long page reserves four times what a summary page does. When the budget is spent, no unrequested or agent-started build begins: the topic stays due, the seed stands, and `delphi kb health` says so. A build the operator asks for is not stopped (PAGE-111). `[139/2.3#9, 139/8#4, 139/8#7, review:g6-d03]`
- **PAGE-113.** When the writer errors, its page fails, or a budget refuses the call, the seed is stored or stays, with outcome `seed` and the reason. A topic never falls back to a claims-only page. A seed never replaces a page that passed. `[139/2.3#6, 144/2.7#16]`
- **PAGE-114.** When a cited source changes or a statement gains a claim, two things happen: the affected units, and only those, are rechecked, and the page becomes due for a rebuild (PAGE-108). `[139/11#7, review:g6-f55]`

### When the writer role changes

- **PAGE-115.** A page records what it was built with, and a ratified change to the writer makes older pages due. `[139/2.6#2, 139/2.6#3, 139/2.6#4, 139/2.6#5, 139/2.6#6, 139/2.6#7, 139/7#5, 139/8#9]`
  - The writer's call loads, from the ratified store only, the writer's charter excerpt, the skill `encyclopedia-synthesis`, and its ratified heuristics and lessons.
  - A `long` page carries that skill whole. If the role text does not fit, lessons and heuristics are shortened first and listed as left out. A build that cannot carry the skill whole fails with a notice.
  - The sidecar's `built_with` holds the `pack_hash` of the writer and of the validator (the hash of the role text each was given) and the model each ran on. A seed records none. If a role's `pack_hash` can differ from the role text actually loaded, the hash of the loaded text is recorded and used instead.
  - A page whose `built_with.writer_pack` is not the writer's current one is due, with the reason `the writer role changed`. Only a change the operator ratified can cause this; nothing an agent writes can.
  - These pages are rebuilt oldest first, at most `[library.pages] stale_writer_per_day` a day (default 3), inside the daily limit and the page budget. `delphi pages rebuild --stale-writer` rebuilds them all now, as the operator's own job.
  - A change to the validator is recorded and makes nothing due, because the page's words are the writer's.



## Evidence packs, and what agents see

An **evidence pack** is what a research run leaves for page writers and for agents: its claims, each with the words of the source behind it.

- **PAGE-116.** At the end of a run (`done` or `partial`), code writes the pack with no model call: each claim with its quote, the stored passage around it, the hash of the source's text and, if the check of PAGE-129 is built, its verdict. A claim whose quote is not anchored in stored text is left out. `[144/2.5#2, 144/2.5#3, 144/2.5#4, 144/2.5#5]`
- **PAGE-117.** The pack is a Markdown file with frontmatter in the research topic's folder. It is indexed as untrusted text, so that one search returns a claim, its passage and its source together. `[144/2.5#6]`
- **PAGE-118.** A pack carries the strongest privacy mark of any source it quotes: `library_private`, `text_held`, `personal`, `internal` or `confidential`. `[144/2.5#7, 144/2.5#8]`
- **PAGE-119.** A topic page carries the marks of everything the writer and the validator were given, cited or not: the seed, packs, findings, passages and contradicting records. A page that paraphrases private material while citing only a public source is therefore still private. `[144/2.7#5, 144/2.7#6, 144/2.7#7, 144/3#7]`
- **PAGE-120.** Both marks are worked out again from the current marks of the sources at every exit check and every search, not only when the file is written. A source reclassified later reclassifies every pack and page built from it. `[144/2.5#9, 144/2.7#8, 144/3#8]`
- **PAGE-121.** Every exit that carries a pack or a page checks it with `body_may_leave` and the label decision. Packs are on the list `held_text::SENDERS`. A pack of a private source never leaves. See *Private, internal and confidential*. `[144/2.5#10, 144/2.5#11, 144/2.5#12, 144/2.7#9, 144/3#5]`
- **PAGE-122.** `delphi research pack <topic-id> | --all` writes packs for earlier runs, from their records and the stored text. `[144/2.5#13]`
- **PAGE-123.** Held text is in every role's default search, labelled `untrusted · not validated · held text`, at taint `external_untrusted`. Reading it does not take a span's tools away: it marks what the span writes, and outbound actions ask the operator. See *Taint, provenance and launching a turn*. `[144/2.6#2, 144/2.6#3, 144/2.6#4, 144/3#3, 144/8#3]`
- **PAGE-124.** Research answers and evidence packs are in agents' search, labelled `research summary · not evidence` and `evidence pack · not validated`. Claims and packs are in every role's search with their marks. `[144/2.6#6, 144/2.6#8, 144/13#30]`
- **PAGE-125.** An answer or a pack is taken at the lowest trust and the strongest mark of every source its run read, quoted or not, because an answer may paraphrase without quoting. One from a run that read held text is `external_untrusted`. `[144/2.6#7]`
- **PAGE-126.** Delphi's own agents can find a private source, an answer or pack from a run that read one, and a page whose label is private. Each is labelled private and is returned only when the operator's setting on private text reaching models (`[library] private_to_models`) allows it. It stays out of web queries, bundles and exports. (decided, not built) Until that is built, no agent's search returns any of these. Labels are worked out before any result or snippet is returned, cached answers and pages included. A result whose material cannot be traced is treated as private. `[144/2.6#9, 144/3#4, review:g6-d09]`
- **PAGE-127.** A model call is not an exit. What a writer, a validator or a checker is shown is governed by the search rules above, not by the exit checks. `[144/2.6#10, 144/3#6, 144/8#7]`

## Checking quality over time

### Tools for the operator

- **PAGE-128.** Delphi shows how pages do, so that problems can be found and fixed: `[139/11#4, 139/11#5, 139/11#6, 139/11#8, 139/11#9, 139/2.7#5, 139/2.7#6, 144/11#8, 144/11#9, 144/11#11, 144/13#31, review:g6-d13, review:g6-d14, review:g6-f51, review:g6-f52]`
  - `delphi pages history <slug>` lists each version with its marks by class, `citations_repointed` and its spot-check line.
  - `delphi kb health` has one health line that counts units by mark across pages, and those waiting for idle validation. Each page's own history and this line are the whole record: there is no history file for each writer and no quality document.
  - The **disputes queue** lists every `failed verification` and Contested unit. Agents can read it and attach a suggested answer with a reason. (suggestions: decided, not built) Only the operator answers, accepting or changing a suggestion in one step, because an answer reads as the operator's judgement. An answer keeps or drops the statement, and the validator then checks that unit again, and only that one.
  - A class of mark that stands out on 3 or more of the last 10 builds becomes a staged note for the writer's brief. It stands out on a page when at least one in ten of that page's counted units carries it. The operator ratifies it in `/retro`. It is never applied by itself: no code path writes a lesson, and nothing in a page or a source can cause one.
  - `delphi pages replay-failed [--since <date>] [--json]` runs logged failed drafts through the integrity checks of PAGE-82 and prints what would now pass. It writes no page and changes nothing in the library. It is to call no model, and agents may then run it. (decided, not built) Today it still calls the validator and spends tokens, so until that is fixed it stays refused inside an agent seat.
  - Agents may run the reports here that only print, because a report raises no trust. (decided, not built) Anything that changes trust, limits, modes or private test data stays refused to them.
  - The app shows these counts in a panel beside the one for retrieval quality.

### A check of research claims (only if called for)

- **PAGE-129.** A **support check** is built only if hand checks of written pages find more than 2 wrong kept statements per 100 that come from research distortion, meaning a claim that says more than its source. (approved, not built) `[144/2.4#2, 144/2.4#3, 144/2.4#4, 144/2.4#5, 144/2.4#6, 144/2.4#7, 144/3#9, 144/8#10, 144/1.3#4]`
  - A model without tools compares each claim with its quote and the passage around it. It answers `supported`, `overstated`, `unsupported` or `can't tell`.
  - It is a check, not validation: no status or trust rises. The result is kept beside the claim, tied to the hashes of the claim, the passage, the checker's model and its prompt. Claims are checked in batches per run.
  - Before a page relies on it, it runs in the shadow on stored claims with about 30 planted distortions (a lost "not", a dropped condition, a widened scope, a changed number) and on 50 hand-labelled pairs, and reports its miss rate and its false-rejection rate.

### The test that decides about automatic builds

One short test decides whether unrequested builds may be on by default.

- **PAGE-135.** The operator reads 15 pages. The test passes when at most 2 of them have a serious error in the opening and each cost under 40,000 tokens. The operator judged the pages good on 2026-11-29, so two parts are open: serious errors in the openings, and tokens per page. The last recorded run averaged about 77,000 tokens a page. Cost cuts followed, but their result is not recorded, so the default waits for it. When the test passes, the operator may approve an amendment that cites it and returns `[bridge.jobs] pages` and `auto_rebuild` to their earlier defaults. No default changes without that approval. `[144/13#40, 144/8#18, 144/2.8#49, 144/2.8#50, review:g6-d19]`
- **PAGE-137.** The golden set of search questions runs on every retrieval change, and checks for passages that appear twice, in a pack and in its source (see *Experiments, benchmarks and the golden set*). `[144/2.9#3, 144/2.8#10, 144/2.8#12, review:g6-d19]`

## Summary pages: imported research

Research done in a host is valuable and is easily lost as loose Markdown. Importing it makes a **summary page**: searchable at once, always labelled, and never proof of anything. It uses the same page format, skill and `valid_until` as a search page, and works as an index of what is known and where.

### Getting a page in

- **PAGE-138.** There is one inbox, one schema and two doors: `[068/3#2, 068/3#3, 068/3#4, 068/3#5, 068/8#2, 068/9#9]`

| Door | Who | Result |
| :-- | :-- | :-- |
| `delphi kb import <file.md>` | the operator | `inclusion: ratified`, `validation: none`; searchable at once |
| `propose_kb_entry` (MCP), also with `kind: summary` | a host agent | `inclusion: staged`; not searchable until the operator keeps it with `delphi kb review` |

- **PAGE-139.** Import grants inclusion, never validity. The operator's own import or keep is the only act that sets `inclusion: ratified`, and it never sets `validation`. `[068/3#5, 068/8#3, 068/9#9]`
- **PAGE-140.** Import never blocks and asks nothing. Missing frontmatter, citations or disambiguation give a warning on the receipt, the label "sources not yet linked" and an entry in the review queue, never a refusal. The writer adds the missing structure when a rewrite is asked for (PAGE-163). `[068/2#8, 068/6.1#2, review:g6-c22]`
- **PAGE-141.** Import takes a file, a folder (one summary line: "41 imported, 6 need citations, 3 duplicates") or standard input (`kb import -`). `/save` and dragging a file into the console run the same code. No folder is watched, and none may be added that ratifies by itself. `[068/3#7]`
- **PAGE-142.** Import always ends with a short receipt: gains first, warnings last, one next action. It warns when a page cites unvalidated sources, so that an easy import does not hide the trust level. `[068/3#5, 068/3#6, 068/3#7, 068/8#5]`

  ```
  Imported "Vault rotation" → page:vault-rotation
    7 sources found · 5 links to KB pages · searchable now
    Heads-up: 2 sources unresolved, title overlaps "Rotation (keys)"
    Bibliography: 7 sources, 2 internal · page-id.bib.md
    Try: delphi kb search vault
  ```

- **PAGE-143.** The daemon normalises the file; the operator does not have to. With no frontmatter, `kind` is `summary`, `title` is the first `#` heading or else the file name, `retrieved` is the file's modification time, citations are inferred from URLs, footnotes and `path:line` mentions, and links from exact title or id matches. Import never rewrites the body (`original_sha256` is kept). Structure is added at a rewrite (PAGE-163). `[068/3#8, review:g6-c22]`
- **PAGE-144.** Importing identical bytes again reports "already in library". Changed bytes make a new version under the same id. When a new version replaces a page edited after import, Delphi warns and keeps the edits under `.versions/`; it does not merge them. A title that matches another page offers merge as a new version, disambiguate or rename, and defaults to disambiguate. `[068/3#7, 068/6.1#2, 068/9#9, 068/2#8]`
- **PAGE-145.** The frontmatter is the same for both doors. A daemon field is always computed or overwritten, whatever a file or a tool call says. `[068/4#2, 068/4#3, 068/4#4, 068/4#5, 068/4#6, 068/4#7, 068/8#4]`

| Field | Set by | Meaning |
| :-- | :-- | :-- |
| `kind` | file or agent | `claim` or `summary` |
| `title`, `retrieved` | file or agent | |
| `sources[]` | file or agent | library source ids, paths or URLs |
| `links[]` | file or agent | for summaries: ids of other knowledge-base resources |
| `valid_until` | the writer | a date, set when the summary is made |
| `source_hashes[]` | daemon | a hash for every cited source |
| `bibliography` | daemon | the path of the bibliography file |
| `author`, `taint`, `origin` | daemon | where the entry came from |
| `inclusion` | daemon | `staged` or `ratified` |
| `validation` | daemon | `none`, `validated` or `disproved` |
| `status` | derived | the label readers see: `external_unvalidated` when `validation` is `none` and the origin is outside the operator's validated material |

- **PAGE-146.** Entries are addressed by content and deduplicated by source hash. Backlinks are computed when the index is built. Atomic entries are never edited. `[068/4#8]`
- **PAGE-147.** For an agent's proposal: `[068/5#2, 068/5#3, 068/5#4, 068/5#5, 068/5#6]`
  - The agent supplies the title, the claim or body, source pointers, the retrieval date and its stated confidence. The daemon sets author, mission and taint from the span. Web or internal-document input lands at the lowest trust tier, and the agent cannot raise it.
  - Limits on bytes, lines and entries per mission apply, with removal of secrets, deduplication, and expiry of staged items nobody touches. The scope is the workspace by default.
  - A staged entry is left out of `kb_search` until ratified. A host sees only its own proposals, through its handoff.
  - `propose_kb_entry` is separate from `propose_note` (lessons) and `record_session_summary`.
- **PAGE-148.** Past 2,000 summary pages in a workspace, a page is still saved, and one notice names the session and the amount. The notice must be easy to see, and the pages one session added must be easy to remove, because openly licensed text is never cleared out automatically. The size limit on each call stays. (decided, not built) `delphi kb review stats` counts entries proposed, waiting and decided, and pages. `[068/9#9, review:g6-d04]`

### What a summary may and may not do

- **PAGE-149.** A summary never verifies anything. It cannot be evidence for `validated`, cannot be cited as support for a claim, and cannot be promoted into heuristics, `REVIEW.md`, lessons or skills. `[068/2#4, 068/6.5#2]`
- **PAGE-150.** An unvalidated summary appears in default search only when it is **index-worthy**: at least one of its `links[]` leads to a ratified entry that is not a summary. One function in the daemon decides. Up to 3 links count. Links to itself or to other unvalidated summaries do not. Other pages are found with `kb search --all`. `[068/2#2, 068/2#6, 068/6.2#2, 068/6.2#3, 068/6.2#6]`
- **PAGE-151.** Index-worthiness grants visibility only. It never ranks a page above a validated atomic claim and never changes its label or its taint. Links are resolved again at import and refresh; unresolved links are listed, not hidden, and not repaired. `[068/6.2#4, 068/6.2#5, 068/12#4]`
- **PAGE-152.** Search returns a summary in a labelled `summary_page` block, never inside a `<fact>` element, below validated atomic claims, with its links as "see also". A page body, when opened, is split into parts, limited in size and shown as quoted data in a delimited block. `[068/6.3#2, 068/6.3#4]`
- **PAGE-153.** The label is mandatory wherever a summary is shown, because an unvalidated summary can still read as authoritative. Data and MCP output carry the exact form `[summary · operator-imported · external_unvalidated · valid until DATE]`. The console shows plain words (`Vault rotation · imported summary · not yet checked · 5 links · fresh to Jan 12`) with the exact value in a tooltip. A softened label never reaches a model's context. `[068/6.3#3, 068/12#2]`
- **PAGE-154.** Taint comes from the recorded origin, and import never raises it. An agent's summary stays at `internal_generated`; one built from web or federated input stays at the lowest of those. With no recorded origin the taint is `external_untrusted`. The operator may raise it explicitly, one entry at a time. `[068/6.4#2]`

### The bibliography file

Reading a summary marks what the reader writes and makes its outgoing actions ask the operator. It takes no tools away. Each summary also has a small file of plain facts about its sources, so that a reader can go to the originals and cite those. `[review:g6-c23, review:g6-d21]`

- **PAGE-155.** Every summary has a sibling `<page-id>.bib.md`, written by the daemon. It has one record per cited source: `locator` (a URL, a path, or an opaque internal id, so that an internal source needs no public URL), `title`, `author`, `publication`, `published`, `retrieved`, `source_id` and `source_hash` when the source is in the library, and `kind` (`web`, `paper`, `repo`, `private-doc`, `slack`, `wiki`, `email`, `other`). It also lists `links[]` as ids. It holds no prose, no summary text and no quotes, and is never evidence. `[068/6.7#2, 068/6.7#9]`
- **PAGE-156.** A search matches the page's body. The result gives the title, the untrusted label, the bibliography, the link ids and a line of topic keywords the daemon builds and checks. An agent's result may also show the page's own text, labelled untrusted. (decided, not built) `[068/6.7#3, review:g6-d21]`
- **PAGE-157.** Agents can find and read a summary, labelled untrusted, with links to the sources behind it. (decided, not built) Until that is built, an agent's search result, an MCP read or a mission pointer resolves to the bibliography, and an agent reads the body only by an explicit "open the page" call. Reading the body sets the span's taint to the page's: it marks what the agent writes, and outgoing actions ask the operator, but no tool is removed. The agent's instructions tell it to follow the bibliography and cite the originals, not the summary. The operator can always read the page. `[068/2#7, 068/6.3#5, 068/6.7#4, 068/6.7#8, review:g6-c23, review:g6-d21]`
- **PAGE-158.** A page with no citations still has a bibliography, which says `sources: none` and `links: none`, so that a reader learns there is nothing to follow without opening the page. `[068/6.7#5]`
- **PAGE-159.** Every import, refresh and later edit writes the bibliography in the same operation. A page without one is not indexed as complete, and the review queue lists it. `[068/6.7#6]`
- **PAGE-160.** An agent (the `writer` or the importing host) extracts the citations; the daemon, never the agent, validates them. Field names are fixed; URLs and dates must be well formed; `title` is at most 120 characters and `author` at most 80, in plain characters; every `locator` must appear word for word in the page or in a stored source. Anything that fails is dropped and listed on the receipt. A bibliography that fails the schema keeps the page's taint; one that passes is treated as data and does not taint the span. `[068/6.7#7]`

### Turning a summary into checked claims

- **PAGE-161.** `delphi kb extract <id>` proposes claims from a summary, on request. Nothing is validated automatically. `[068/2#4, 068/6.5#3, 068/6.5#4, 068/6.5#5, 068/6.5#6, 068/6.5#7, 068/6.5#8, 068/9#9]`
  - Each candidate carries `anchor{source_id, quote, source_hash}`. The daemon rejects a candidate whose quote is not word for word in the stored source, or that only the summary supports.
  - A candidate has kind `attributed` and status `noted`. Its `from_summary` pointer says where it came from and is never evidence.
  - The validator sees only the claim and its anchor, never the summary.
  - A page gives at most 7 candidates, deduplicated against existing ones. Ranking them by need is specified. (approved, not built) Old `noted` claims leave the queue but are never deleted. `delphi needs` shows a count.
- **PAGE-162.** The validator cannot confirm a private document on the open web, so it never marks a claim from an internal source `would_ratify`. The operator **attests** it instead, with `delphi kb attest` at a terminal: it shows the claim beside its quote and source pointer, grouped by source, with `y` confirm, `n` reject and `s` skip. The daemon has already confirmed that the quote exists, so the operator judges only meaning and truth. Confirming records `validated · attested by operator · internal source`, labelled differently from `web_corroborated`. `[068/6.6#2, 068/9#9, review:g6-f53]`

### Staleness, refresh and removal

- **PAGE-163.** A summary is refreshed, never expired. `[068/2#5, 068/6.7#7, 068/7#2, 068/7#3, 068/7#4, 068/7#5, 068/7#6, 068/7#7, 068/7#8, 068/9#9, 068/12#3, review:g6-c22]`
  - **Stale** means: today is past `valid_until`, a cited source's hash changed, or a cited claim was superseded. The writer sets `valid_until` by how fast the content changes (PAGE-44).
  - A stale page is served at once, labelled "last checked DATE", never "expired". The reader never waits.
  - An old summary has two actions, **renew** and **rewrite**. A refresh is either of them. On demand, `delphi kb refresh <id>` works on one page.
  - **Renew** is automatic, uses no model and works for at most four minutes at a time; the time limit takes the place of a count for each task. (automatic renewal: decided, not built) By hand it is `delphi kb refresh --stale`. It renews a page only when every library source it cites is unchanged. A changed source leaves the page stale, marks its key facts for recheck and shows that a rewrite is needed.
  - Access or reference by a mission only puts a renewal in the queue, and only when a source hash changed or `valid_until` passed. A page has a 24-hour cooldown. MCP access can only queue.
  - **Rewrite** uses a writer and happens only on request.
  - A writer that rewrites a page is read-only, and its output is scrubbed as at import. The new version's trust is the lowest of the earlier version's and of every source read; a refresh never raises it. Ratification belongs to a version's hash, and a new version needs a new one only if its trust dropped.
  - A rewrite keeps the id, keeps the earlier copy readable and says "page rewritten, prior copy kept". Claims anchored in a changed source become `needs_recheck`; no claim is invalidated or deleted.
  - Refresh never deletes. A page is removed only when it is **refuted** (it rests on a claim that is `disproved`) or **problematic** (a secret, a licence, an injection). It is then quarantined at once, the operator is told, and the operator confirms, fixes or deletes it. `kb stats` counts quarantined pages.

## Reading pages in the app

The app is where the operator reads the encyclopedia. Its boundary, key and grants are in *The app's boundary, key and grants*; how screens look is in *Screens: chat, decisions, councils and work output*. The encyclopedia is the operator's own: there is no public or shared web page.

- **PAGE-164.** The operator can export a page as Markdown (the stored file with its bibliography) or print it to PDF through the system's print dialog. An exported page keeps its banner and its attributions; for a topic page the banner is "Generated, not validated". The operator can also save, print or copy a page marked private on this machine, with its label on the output and no question. (decided, not built) `[117/5#6, 117/1.1#5, review:g6-f48, review:g1-d04]`
- **PAGE-165.** The app reads pages with these methods, answered from files with no model call and no network: `pages.list`, `pages.get {slug, version?}`, `pages.versions`, `pages.links {slug}`, `topics.list`, `topics.get`, `library.source {id}`, `library.claim {id}`, `memory.roles`, `memory.role {role}`, `changes.since {time}`. None writes, starts a rebuild or reaches the network. The app's bridge refuses any method outside its list. `[117/3#2, 117/3#3, 117/8#9, 117/11#2]`
- **PAGE-166.** Private sources, and claims resting on them, are shown in the app as in the operator's console, because the app is the operator's window. A source whose text is kept only for retrieval is shown only as the cited passage. `[117/3#4]`
- **PAGE-167.** `page:` links between pages are kept in a link table, so that "what links here" is a lookup. `[117/2#7]`
- **PAGE-168.** The screens, each on a page of its own: `[117/4#2, 117/4#3, 117/4#4, 117/4#5, 117/4#6, 117/4#7]`

| Screen | Shows |
| :-- | :-- |
| Encyclopedia home | search; topics by project and by letter; what is new and changed since the last visit; topics due for rebuild; topics with open questions |
| Topic page | title, what changed, lead, key terms, contents, sections; a marker opens a side panel with the claim, its status and its anchors, and an anchor opens the source with the quoted passage highlighted; below: bibliography with status marks, start here, see also, what links here, open questions, versions |
| Source and claim | how the source is kept, its licence, when it was checked, the claims citing it; a claim's anchors, its status and why |
| Agent memory | one page per role: ratified lessons, provisional notes with uses and expiry, findings, recent episodes, and a dated "learned lately" list; a second view shows all roles by date |
| Changes | a dated list of pages rebuilt, topics added, claims whose status changed, notes kept |

- **PAGE-169.** The operator's own marks are kept by the app in `<home>/app/marks.json`. They are never sent to the daemon and never read by an agent. `[117/5#2, 117/5#3, 117/5#4, 117/5#5]`
  - **Read state:** a page version is read when the operator has scrolled to its end. "New since" is measured against it.
  - **Annotations:** a note on a passage, shown in the margin. It carries to the next version when the passage survives, and is listed as orphaned when it does not.
  - **Pins:** topics pinned to the home page.
- **PAGE-170.** "Ask a follow-up", "Research this section further", "Rebuild now" and "Dispute this statement" need an act by the daemon. Without the grant for requests, the app composes the matching command (`delphi research continue <topic> --note "…"`, `delphi pages rebuild <slug>`, `delphi pages dispute`), puts it on the clipboard and says so; the operator runs it in a terminal or a host. When the app holds the `request` grant, these are buttons. See *Driving work from the app*. `[117/6#2, 117/6#3, 117/6#4, 117/6#5]`

## Reading pages in the frozen console

The console (`ui/`) is frozen and will be deleted; see *delphi chat and retiring the console*. Until then:

- **PAGE-171.** A search shows its results at once, and the page as the primary result as soon as it passes, with its images inline. `[057/7#3, 097/1#2, 097/4.6#2]`
- **PAGE-172.** Keys on a page: `[057/7#4, 097/3#13, 097/4.6#4, 097/4.6#5, 097/4.6#6, 097/4.6#7, 117/7#2]`

| Key | Does |
| :-- | :-- |
| `Tab`, `Shift+Tab`, `Enter` | move between and open links: a contents link scrolls to its heading, a `page:` link opens that page, a citation opens its record |
| `e` | expand the page (PAGE-54) |
| `r` | refresh the page from local material |
| `f` | switch between the page and the raw list of matching files and passages |

  There are also actions to save (pin) a page, dispute a statement, promote a statement to a claim, and open a cited source.
- **PAGE-173.** A progress indicator during writing or expansion takes its state from `stillMotion` in `ui/src/motion.ts`, so that it obeys the reduce-motion setting. `[097/2#5]`

## Open questions

- **PAGE-129:** which hand check of written pages now decides whether the support check is built, and who makes it? The rule names a limit (2 wrong kept statements per 100) but no longer a test that measures it. `[review:g6-d19]`

## Acceptance checks

A check that needs a run on the operator's workspace, or a person reading something, is met only when the slice's tracker file has a dated entry saying what was run and what was seen. `[139/4#15]` Tests with scripted writers and validators prove the wiring, not the judgement; the test of PAGE-135 and the operator's reading measure the judgement. `[144/6#2, review:g6-d19]`

| Check | Proves |
| :-- | :-- |
| A search page whose writer leaves out or alters the banner is rejected; the bibliography table is on every page, even one with no citations `[057/10#2]` | PAGE-3, PAGE-19, PAGE-29 |
| A paragraph of several sentences with one marker passes on a search page; a marker naming a retired or missing record fails `[057/10#3]` | PAGE-28, PAGE-32 |
| A quotation not in the stored source fails; one that is there passes `[057/10#4, 144/13#35]` | PAGE-32, PAGE-82 |
| A search page that says the opposite of a validated claim fails and is not shown; against a noted claim it passes under Contested `[057/10#5]` | PAGE-36, PAGE-37 |
| On a search page, a marker whose record does not say the statement fails `[057/10#6]` | PAGE-36 |
| Two failures give the claims-only page, which says so `[057/10#7]` | PAGE-38, PAGE-39 |
| A second search makes no model call; a changed hash of a cited source makes the page stale; an external page expires at its limit `[057/10#8]` | PAGE-46, PAGE-47 |
| A `private` source never appears on, or in the query of, an external page `[057/10#9]` | PAGE-41 |
| Nothing on a page raises a status; promoting a statement creates a *noted* claim `[057/10#10]` | PAGE-5, PAGE-6 |
| With the word-set cache on, the chosen sources, the page key and the stale verdict equal the uncached ones on every fixture; editing an excerpt, purging a source and revoking a bundle each drop the entry; a tampered document is still reported; no private source reaches an external page through the cache `[057/10#11]` | PAGE-51, PAGE-52 |
| A bare Markdown file is findable after one command, with a receipt, labelled `external_unvalidated`, with taint at its recorded origin `[068/10#2]` | PAGE-138 to PAGE-143 |
| A fabricated quote is rejected by `extract`; no code path counts a summary or a bibliography as evidence; a page with only internal sources has a valid bibliography; a refresh changes no claim's status except to `needs_recheck` `[068/10#4, 068/10#13]` | PAGE-149, PAGE-155, PAGE-161, PAGE-163 |
| Every import and refresh writes the bibliography; a page with no citations has one that says `sources: none` `[068/10#5]` | PAGE-158, PAGE-159 |
| An agent's search finds an imported summary, labelled untrusted, with links to its sources; reading it marks what the agent writes, an outgoing action then asks the operator, and no tool is removed; reading only the bibliography does not taint the span `[068/10#6, review:g6-c23, review:g6-d21]` | PAGE-157, PAGE-160 |
| A bibliography field with prose, markdown, control characters or an instruction is dropped and reported `[068/10#4, 068/10#7]` | PAGE-160 |
| A refresh never raises taint, even from a poisoned source `[068/10#8]` | PAGE-163 |
| Links to itself or to unvalidated summaries do not make a page index-worthy `[068/10#9]` | PAGE-150 |
| A file that sets `taint: user_ratified` or `validation: validated` gets neither `[068/10#10]` | PAGE-145 |
| A staged proposal is absent from `kb_search` until ratified `[068/10#11]` | PAGE-147 |
| A stale summary is still returned, labelled, and queued for renewal on access; it is deleted only after refutation or a found problem `[068/10#12]` | PAGE-163 |
| A renewal makes no model call and stops after four minutes; no writer rewrites a summary unless somebody asked `[review:g6-c22]` | PAGE-163 |
| The 2,001st summary page in a workspace is saved, with one notice naming the session and the amount; a call over the size limit is refused `[review:g6-d04]` | PAGE-148 |
| Flooding, spoofed frontmatter and an instruction injected into a page are covered by tests `[068/10#14]` | PAGE-145, PAGE-147 |
| After research adds a claim to a topic, its page is due; after a rebuild the same file has the new text, the old text is under versions, and the change line names one added statement `[117/8#2]` | PAGE-108, PAGE-109 |
| A page gathers and cites a knowledge-base passage and a finding, and the check accepts the markers `[117/8#3]` | PAGE-94 |
| Every app read method leaves a fixture workspace byte for byte the same and makes no model or network call; a method outside the list is refused `[117/3#3, 117/8#4, 117/8#9]` | PAGE-165 |
| In the app, a marker leads to the source with the quoted passage highlighted `[117/8#5]` | PAGE-168 |
| `pages.links` returns the pages that link to a slug `[117/8#6]` | PAGE-167 |
| A page version read to its end is not listed as new; a later one is. An annotation survives a rebuild that keeps its passage `[117/8#7, 117/8#10]` | PAGE-169 |
| A role's memory page shows its lessons, provisional notes and findings, and the operator misses nothing private to another role `[117/8#8]` | PAGE-168 |
| A person reads three real topic pages against their sources and records what was wrong; no test replaces this `[117/9#4]` | PAGE-11 |
| For an answer of 6,000 characters, the seed holds the whole answer in file order before anything found by search `[139/5#2]` | PAGE-61, PAGE-63 |
| Assembling a seed twice gives the same bytes, also with folders listed in another order; generated pages and a source's own text are never spans; a private record used as a span makes the page private `[139/5#3, 139/6#3, 139/6#20, 139/6#21, 139/6#28, review:g6-c19]` | PAGE-63 to PAGE-65 |
| With no model configured, a finished research run leaves a page that contains and cites the answer's first paragraph, with the seed banner and outcome `seed` `[139/5#4]` | PAGE-57, PAGE-80 |
| A topic with no span and no citable source has no page file and is listed as `waiting for material`; no topic file holds stub text `[139/5#5, 139/10#13]` | PAGE-71 |
| A topic with three citable sources and no answer gets an outline seed that holds only titles and headings and passes the seed check, and its rebuild reaches the writer `[139/10#12, 139/10#14]` | PAGE-70 |
| A seed on this machine shows a held passage of more than 300 characters uncut, and an exit refuses that page `[review:g6-c18]`; a link, image or HTML in a span does not reach the page; a failed block is dropped and counted; an emptied seed writes no page and raises `check_failed` `[139/5#19, 139/6#22, 139/6#27]` | PAGE-68, PAGE-69 |
| A topic whose research has no claims still gets a seed from the answer `[139/5#13]` | PAGE-62 |
| `delphi pages seeds --count` prints the spans by row and writes nothing `[139/5#18]` | PAGE-72 |
| The topic brief holds `DRAFT TO EXPAND`, is cut at `long_max_tokens`, does not say "or paragraph", does not invite a table and gives no lowest length; a search page's brief is unchanged `[139/5#6, 144/11#14]` | PAGE-96, PAGE-97, PAGE-99 |
| A writer that errors, a page that fails and a refused budget each leave the seed with outcome `seed` and the reason, and the topic stays due; a topic never falls back to the claims-only page `[139/5#7, 139/6#19]` | PAGE-113 |
| A sentence planted in the stored page and in each version appears in no later brief `[139/5#8, 139/6#18]` | PAGE-95 |
| `subject: "Web Bot Auth"` makes the topic `web-bot-auth` with the question as `query`; a subject that ends in a question mark or shares no word with the question is refused and the derived title is used `[139/5#9]` | PAGE-74, PAGE-75 |
| `retitle` prints and writes nothing; `--apply` gives unbuilt topics new slugs and built ones only new titles; a second run changes nothing; a collision is refused `[139/5#10]` | PAGE-77, PAGE-78 |
| `record_research` returns the slug with outcome `seed`; when the switches allow it, the queued expansion runs before an older due topic `[139/5#11]` | PAGE-80, PAGE-81 |
| With `week_tokens` or `per_day` spent, a due topic keeps its seed and `delphi kb health` reports it, while a page the operator asks for is built and shows its spend in tokens and plan share `[review:g6-d03]`; page tokens do not count against the validator's share; a long page reserves four times a summary page `[139/5#12]` | PAGE-112 |
| A long page's call carries the whole skill and lists any lessons it shortened; a build that cannot carry the skill writes no page and raises a notice; the sidecar holds both pack hashes and models `[139/5#14, 139/6#23]` | PAGE-115 |
| A ratified writer lesson makes older pages due, at most three rebuilt a day; an unratified edit or a new validator pack makes nothing due `[139/5#15, 139/6#24]` | PAGE-115 |
| A class of mark carried by at least a tenth of the counted units on 3 of the last 10 builds writes a staged note and changes no lessons file; on 2 of them it writes none `[139/6#25, review:g6-f51]` | PAGE-128 |
| An agent can read the disputes queue and attach a suggested answer; an answer sent by an agent is refused `[review:g6-d14]` | PAGE-128 |
| A source with empty or boilerplate text (a soft 404, a parked domain and a CAPTCHA page among the fixtures), or a pointer with only a summary, is in no `RECORD`, is listed under `SOURCES READ` and is logged; an article, a documentation page and a paper are accepted `[144/5#2]` | PAGE-88 to PAGE-90 |
| A draft citing such a source fails with `cited a source with no text` `[144/5#3]` | PAGE-90 |
| A research answer is not a citable record; its claim markers reach the claims' passages; its unmarked prose is cited nowhere `[144/5#4]` | PAGE-91 |
| A research topic's evidence holds no repository file; a topic the operator created keeps them `[144/5#5]` | PAGE-92, PAGE-93 |
| Code writes the hatnote, `Contents` and `See also`; a marker covers only what it ends; a search page is checked as before `[144/5#10, 144/5#11, 144/5#12]` | PAGE-28, PAGE-86 |
| The validator's material holds every passage the writer's brief held from each cited record, or names the record left out `[144/5#13]` | PAGE-103 |
| Brief and contract hold the rule text word for word, and a planted strengthened statement is judged not supported `[144/5#14]` | PAGE-100 |
| A `supported` verdict becomes `unchecked` when its passage is not in source text, or is in a claim, finding, summary, seed or generated prose `[144/5#15, 144/5#16, 144/5#17]` | PAGE-101 |
| A neighbour opening "However," is added and judged; a neighbour holding only "when" or a year does not count; a fragment is extended; a fragment whose own sentence holds "only" that the statement drops stays unchecked `[144/12#19, 144/12#20, 144/12#21, 144/12#22]` | PAGE-101 |
| Code lists every unit of a draft; the validator judges the units the page renders; a compound sentence with one unsupported assertion is not `supported` `[144/5#47, 144/5#49, 144/5#51]` | PAGE-84, PAGE-104 |
| Every role's search returns a held passage, labelled, at `external_untrusted`; an agent's search returns a private source, an answer or pack resting on one, or a private page only labelled private and only when the setting on private text allows it; none of them reaches a web query, a bundle or an export; exit tests pass unchanged `[144/5#21, 144/5#22, 144/5#23, review:g6-d09]` | PAGE-121, PAGE-123, PAGE-126 |
| Answers and packs come back with their labels, at the trust of everything their run read; one whose source was made private later is treated as private by the next search `[144/5#25, 144/5#26, 144/5#27, review:g6-d09]` | PAGE-120, PAGE-124 to PAGE-126 |
| A finished run writes an indexed pack with the strongest mark of its sources and no claim without an anchored quote; reclassifying a source changes the mark at the next search or exit; `research pack --all` covers earlier runs `[144/5#29, 144/5#30, 144/5#31, 144/5#32]` | PAGE-116 to PAGE-118, PAGE-120, PAGE-122 |
| A bundle, export or push that carries too much held text, or any private source, in a pack or a page is refused `[144/5#33, 144/5#45]` | PAGE-121 |
| If built, the support check gives one of its four answers tied to four hashes, raises no status and reports both error rates first `[144/5#34]` | PAGE-129 |
| A topic page is written from merged evidence with the seed as an outline whose markers are re-pointed; the validator gets the same evidence and the contradicting records `[144/5#35]` | PAGE-94 to PAGE-96, PAGE-103 |
| With the defaults, no idle, stale-writer or research-queued build writes a long page; `delphi pages rebuild` does; the seed is still written `[144/5#36, 144/5#37, 144/5#38, 144/5#39]` | PAGE-110, PAGE-111 |
| A bridged build needs both switches, an API build only `auto_rebuild`; research queues a build only with citable evidence and budget left `[144/5#53, 144/5#54]` | PAGE-81, PAGE-110 |
| A page whose material includes a held or private source, cited or not, carries that mark, also when it paraphrases private seed text; reclassifying the source changes the page's label `[144/5#42, 144/5#43, 144/5#44]` | PAGE-119, PAGE-120 |
| Before the defaults change, a dated tracker entry records the 15 pages read, how many had a serious error in the opening, and the tokens each cost `[144/5#40, review:g6-d19]` | PAGE-110, PAGE-135 |
| With the operator's switches on, unrequested builds run on that install although the test has not passed `[review:g6-d19]` | PAGE-110 |
| A draft whose only faults are unmarked statements and a citation of the wrong record is published, with `citation needed` marks and one repointed citation `[144/13#33]` | PAGE-83, PAGE-85, PAGE-106 |
| A draft that cites a record it was not given fails; rejected material fails; a page with private research is published on this machine, marked private, and refused at every exit `[144/13#34, 144/13#36, review:g6-c19]` | PAGE-82, PAGE-121 |
| A topic page with a statement that contradicts a validated fact is published, with the statement under Contested beside the fact and the fact named first `[review:g6-d01]` | PAGE-83, PAGE-87 |
| A draft with one block of raw HTML is published without it, and the page says a block was removed; a draft whose opening is lost that way fails `[review:g6-c24]` | PAGE-82, PAGE-84 |
| At build, the validator is asked only about the lead, headings, numbers, negations and 5 random units; the page shows its spot-check line; no page is marked validated by its own checks `[144/13#37, 144/13#38, 144/13#39]` | PAGE-5, PAGE-105, PAGE-107 |
| `replay-failed` prints a logged draft's new outcome, writes no page and makes no model call; an agent can run it only once that holds `[144/11#15, review:g6-d13]` | PAGE-128 |
