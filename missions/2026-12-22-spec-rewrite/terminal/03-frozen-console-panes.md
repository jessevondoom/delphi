---
id: rewrite-frozen-console-panes
title: "Frozen: links, panes, search pages and rendering"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, terminal]
---

# Frozen: links, panes, search pages and rendering

**This code is due for deletion.** The full-screen console lives in `ui/` and is frozen. A change may fix a bug, or keep the console working after a daemon protocol change; it adds no command, view, key or setting. The freeze, the gate for deletion and what the deletion removes are in "delphi chat and retiring the console". New work goes to the desktop app.

This chapter holds the rules a bug fix needs. The console has three decks, or panes: knowledge, chat and decisions. The chapter covers:

- the **knowledge window**, the search page and reader on the left deck;
- **links**, and the **reader** that opens a document in place;
- the drawing underneath: pictures, colours, contrast and the renderer.

The console's layout, chat and prompt are in "Frozen: the console and narrator windows".

Some rules here describe the daemon or the command line, not the console. They are in "The knowledge API", "Kinds, trust and the index", "Opening a file in the browser", "Pictures" (the decoders and the image route) and "Tool counters and alerts". Deleting `ui/` does not by itself end those rules, because other clients can use the same routes.

Terms used below:

- **Knowledge base:** the documents of the workspace that Delphi has indexed.
- **Logical path:** the name a document has in the index, such as `specs/004-x.md`.
- **Pointer:** a logical path with a line range, such as `context/x.md#L51-L68`.
- **Kind:** a label saying where a document lives, such as `research` or `spec`.
- **Narrator:** the old read-only terminal window beside the console. It is retired.

"(approved, not built)" marks a feature that was approved and is not in the console. The freeze means it will not be added there.

## What is already gone

- **FPANE-1.** The terminal's narrator window, `delphi observe` and `/observe` are retired. The desktop app shows what they showed. This includes the old monitoring panes, the agents, council and spend views, and the narrator's own copy of the knowledge window. `[028/8#2, 034/0#1, ui-wireframe/2.7#2, ui-wireframe/2.8#2, ui-wireframe/2.9#2, ui-wireframe/2.12#2]`

## The knowledge window: principles

- **FPANE-2.** The window explores what Delphi has stored: specs, context, memory, skills, missions and lessons. It searches and reads. It has no chat prompt, no "ask" box and no conversation; the operator asks questions in the chat. `[028/1#2, 043/1.1#2]`
- **FPANE-3.** Searching, the best-match summary, filters and reading cost no model call. No model reads or rewrites the query or the results. `[028/2#3, 043/1.3#2, 043/1.1#6]`
- **FPANE-4.** Search results and counts are computed on this machine and never leave it. Only expand mode sends a query out, because that sends the operator's text to a third party. `[043/2#11, 028/2#4]`
- **FPANE-5.** The search page never searches the web and shows no `offline`, `online` or `both` text. The web is reached only through expand mode, by a deliberate `enter` on a topic. The window never sends anything out while the operator is typing. `[043/1.1#3, 043/2#3, 028/6#6]`
- **FPANE-6.** Nothing on this pane writes to the knowledge base, approves anything, or raises the trust of what it shows. The one write is a pin into the operator's own notes (FPANE-46). `[043/1.3#7, 029/6#3]`
- **FPANE-7.** Every row shows its kind and trust, and text written by a model says so in words. `[043/1.3#4]`
- **FPANE-8.** Kind colours only help scanning. The kind is always printed too, so `NO_COLOR` and 16-colour terminals lose nothing. `[043/1.3#5, 028/8#4]`
- **FPANE-9.** Results come from the shared search (keyword, vector and reranker). The window has no ranking engine of its own. Ranking is in "Search and retrieval". `[043/1.1#4, 028/4#4]`
- **FPANE-10.** The operator in the console sees every document, private agent memory included. A result whose provenance is not the usual is tagged `untrusted` or `inactive`. `ctrl+t` shows trusted documents only. The HTTP API and the scout's tool keep a narrower view (FPANE-70). `[028/0#2]`

## The search page

- **FPANE-11.** The pane has two modes, search and expand. `shift+tab` switches between them, and the footer names the other mode. `[043/2#3, 043/3.7#2]`
- **FPANE-12.** The resting page shows a title row (the orchestrator's badge and `search the archives`), one box, one line of counts by kind, and the totals of documents and passages with when they were updated. It shows nothing else. No prompt bar appears on any screen of this pane, the reader included; the footer stays. `[043/1#3, 043/2#4, 043/3.1#2, 043/8.1#2]`
- **FPANE-13.** The hint reads `type to search · ↑ earlier searches · tab filter by kind · ctrl+t trusted only`. `tab` selects a kind on the counts line; `enter` then lists that kind's documents, newest first, in the same row shape. `[043/3.1#3, 043/3.1#4, 028/4#6]`
- **FPANE-14.** The states of the page: `[028/5#3, 028/5#7, 043/3.6#2]`

| State | What the page shows |
| :-- | :-- |
| No index yet | `building the index…` with a count, then the resting page |
| Searching | The typed text stays, `searching…` replaces the count, and the last results stay dimmed until new ones arrive |
| Nothing found | `Nothing in the archives matches "<query>".` and the suggestions in FPANE-15 |

- **FPANE-15.** When nothing matches, the page makes three suggestions with real numbers. `[043/3.6#2]`
  - Use fewer words, with the count the shorter query would return.
  - Press `ctrl+t`, with how many untrusted documents would match.
  - Press `shift+tab` to expand the archive: research this topic from trusted sources. A dim line says expand needs a `[search]` provider when none is configured.

## Results

- **FPANE-16.** From top to bottom the results page shows the box, the result line, the filter row, the best-match card and the list, then `+ N more below` when the list continues. The box keeps its row at the top. The result line reads `N results · T s · 0 tokens`. `[043/3.2#2, 043/3.2#3, 043/3.2#6, 043/3.2#7]`
- **FPANE-17.** The filter row has one chip for each kind that has results, with this query's count, and an `all` chip. The active chip is filled and bold. `tab` moves to the next chip and wraps. The list and the best match are recomputed from the same results. `[043/3.2#4]`
- **FPANE-18.** The best-match card is a square block with a soft fill, labelled `BEST MATCH`. It shows: `[043/2#5, 043/3.2#5]`
  - the kind, trust and age (for `research`: the form, licence and retrieved date);
  - the title, `path › heading`, in the accent colour;
  - the summary;
  - a dim provenance line: the source host or file, the line range, and which other results it also appears in, when known;
  - the actions.
- **FPANE-19.** The best-match summary is the passage's own text, trimmed by code. It is up to three sentences of the top passage that contain the most query terms, in document order, at most 300 characters, with matched words in bold. It is never paraphrased, so it needs no label beyond the title. `[043/3.2#8]`
- **FPANE-20.** Every result in the list is two lines and a blank line, in the same columns, so the eye can run down the page. `[043/5.1#2]`

| Column | Rule | Source |
| :-- | :-- | :-- |
| marker | `❯` on the selected row, in the accent colour | `[043/5.1#5]` |
| rank | right-aligned and dim; accent on the selected row | `[043/5.1#6]` |
| title | `path › heading`, 56 columns, cut in the middle of the path with `…`, never wrapped, bold on the selected row | `[043/5.1#7]` |
| kind | in its colour, then `↗` when the file opens in the browser | `[043/5.1#8]` |
| trust | `trusted`, `listed`, or `untrusted` in the warning colour | `[043/5.1#9]` |
| edited | the document's age, such as `3 d` or `2 w`; for `research`, the retrieved date | `[043/5.1#10]` |
| snippet | one dim line, matched words in bold accent, cut with `…` | `[043/5.1#11]` |

- **FPANE-21.** The order is relevance and no score is shown; `?` shows it. The selected row is the only bold one, and there are no boxes between rows. `[043/5.2#2, 043/5.2#4]`
- **FPANE-22.** `enter` opens a row: Markdown in the reader, a `↗` row in the browser. `[043/5.2#5, 043/2#7]`
- **FPANE-23.** `m` (more like this) searches from the selected passage's own embedding and lists its nearest neighbours, so the operator can explore without knowing the right words. `esc` steps back through the trail, and a breadcrumb row shows the place. (approved, not built) `[028/4#5, 043/5.2#5, 028/6a#15]`
- **FPANE-24.** Keys on the search page and in the results: `[043/10#2]`

| Where | Keys |
| :-- | :-- |
| Search page | type; `enter` search; `↑ ↓` recall earlier searches from the box, or move through results once in the list; `tab` next kind chip; `ctrl+t` trusted only or every document; `ctrl+u` clear the box; `esc` clear the results, then the box; `shift+tab` expand mode with the query carried; `← →` switch view |
| Results | `↑ ↓` pick; `enter` open; `esc` clear. Approved, not built: `s` summarize, `m` more like this, `o` open the original, `c` copy the path, `/` back to the box |
| Expand mode | type a topic; `enter` research; `esc` cancel or go back; `shift+tab` back to search |

- **FPANE-25.** What gives way on a small screen: `[043/5.2#3, 043/9#4, 043/9#5, 028/8#3]`

| Size | Behaviour |
| :-- | :-- |
| 80 × 24 | The card's summary shows two lines and loses its provenance line; the list shows 3 results; `edited` is dropped; the filter row scrolls so the active chip is always visible; the footer drops the dots |
| under 90 columns | `edited` is dropped |
| under 80 columns | the trust column is dropped, and untrusted rows carry `!` after the kind |
| under 40 columns | the box drops its sides and becomes a ruled line; the chips become one label, `show: <kind> (tab)` |

## Expand mode: from a gap to research

How a research job runs, its limits and its records are in "Running a piece of research". These rules cover only what the console does.

- **FPANE-26.** When a search returns fewer than 3 results of kinds `research` or `docs`, the results line adds, dimmed, `thin on reference: shift+tab to research this topic`. `[043/8.2#2]`
- **FPANE-27.** `shift+tab` switches to expand mode with the current query already in the box; `enter` then runs the job. The window never starts a job by itself. There is no automatic expansion and no background crawling. `[043/8.2#2, 043/3.6#2, 043/8.4#2]`
- **FPANE-28.** Expand mode has three pages. `[043/3.7#2, 043/8.1#3]`
  - The clean page: the title, the scout's badge with `expand knowledge base: research a topic`, and the box.
  - The progress page: live counters and one line per source, `✔` done with its form and licence, `●` reading, `○` queued.
  - The results page: the banner `the archive has been expanded to include N new entries`, the new entries as `path · form · licence`, then lines for `read, not kept` and `seen, not read`. New entries can be searched at once.
- **FPANE-29.** A `research` entry is Markdown a person can read. It holds the full text where the licence allows reuse. Otherwise it holds a summary and facts, each fact with its source URL and a quote of at most one sentence. The aim is a large reference corpus that makes later searches and summaries better. `[043/8.1#4, 043/2#9]`
- **FPANE-30.** One client makes web-search calls, so timeouts, rate limits and the third-party boundary are handled in one place. It returns rows of `{title, url, snippet}`. The `[search]` section of the config names the provider, the endpoint and the key, and the key is handled like a model endpoint's key. With the section unset, web search is off. `[028/6#2, 028/6#3]`
- **FPANE-31.** What a web search returns is `external_untrusted` until it is verified. Nothing enters the index by being searched. `[028/6#5]`

## Links

- **FPANE-32.** One link model and one reader serve the knowledge window and the chat. A file opens in place, without leaving the window. Following a link never writes to the workspace. `[029/1#2, 029/2#3, 029/2#4, 029/2#5]`
- **FPANE-33.** A link is data, kept apart from how it is drawn: `Link { id, label, target, line, col, width }`. The target is one of: `[029/3#2, 029/3#3]`

| Target | Meaning |
| :-- | :-- |
| `doc { path, anchor? }` | a document in the knowledge base |
| `pointer { path, from, to }` | a passage, as search results and agents cite them |
| `external { url }` | the web; Delphi itself never fetches it |
| `file { path }` | a path in the project, shown read-only |

- **FPANE-34.** Links come from three places. `[029/3#4]`
  - Markdown links in a document or message.
  - Pointers and logical paths written as plain text, recognised by one pattern that every surface shares.
  - The `links` the API returns for a document, which resolve relative targets and mark the ones that point nowhere.
- **FPANE-35.** The Markdown renderer returns `{ lines, links }`, where each link carries its rows and columns in the output after wrapping. It marks links with zero-width OSC 8 markers that survive wrapping and are then removed, so output without links is unchanged line for line. Do not swap in a renderer that returns only a styled string: it has no link positions, so links could not be navigated. `[029/3#5, 029/8#2, 029/7#4]`
- **FPANE-36.** A plain-text pointer becomes a link once its text has finished, not while it streams, so less moves and flickers. `[029/2#8]`
- **FPANE-37.** A `doc` target carries the provenance tier the index holds for it. Untrusted documents are not offered as links. `[029/3#6]`
- **FPANE-38.** Known limits. A path split across two rows by wrapping is not found as a link. A file that is not a Markdown document, such as `claim.rs`, is not a link. A section anchor (`#4`) opens at the section but pins the whole document; only a line range such as `#L10-L20` is a passage. `[029/8#7, 029/8#8, 029/8#4]`
- **FPANE-39.** Delphi never fetches an external link. `enter` on a focused one opens its address in the system's default browser (`open` on macOS, `xdg-open` on Linux), with no further confirmation, and says so in the status row. The address shows in the status row before `enter`. Only `http(s)` and `mailto` addresses open, passed as an argument and never as shell text. `[029/2#9, 029/4#9, 043/6.2#2]`

## The reader

- **FPANE-40.** The reader shows one document as rendered Markdown. It opens at the section or line range the link names, with the range marked in the margin. The position of a line range is approximate, because source lines are scaled to rendered rows. `[029/5#3, 029/8#3]`
- **FPANE-41.** The header names the document, its collection and its provenance tier. A document that changed since it was indexed says so (`stale`), because the passage a pointer cites may have moved. `[029/5#4]`
- **FPANE-42.** Opening a link adds to a history, which `[`, `]` and `esc` walk. Closing the reader returns to where it was opened, with scroll and focus kept. `[029/5#5]`
- **FPANE-43.** Keys in the reader: `[029/4#3, 029/4#4, 029/4#5, 029/4#6, 029/4#7, 029/5#3]`

| Key | Does |
| :-- | :-- |
| `tab` / `shift+tab` | focus the next or previous link in view; it is drawn reversed and its target shows in the status line |
| `enter` | open the focused link (external links: FPANE-39 and FPANE-47) |
| `esc` or `backspace` | back through the history |
| `[` / `]` | back and forward |
| `y` | copy the focused target |
| `↑ ↓`, `pgup pgdn` | scroll |

- **FPANE-44.** The reader has no input. A plain key never types into a document, so the reader cannot change what it shows. `[029/4#10]`
- **FPANE-45.** The reader gets documents from the daemon over the socket, not over HTTP, so no server has to run. `[029/5#6, 028/6a#2]`
- **FPANE-46.** `p`, in the reader or on a focused link, pins the passage into the mission notebook. The note holds the pointer, a short sha256 and, for a line range, the quoted lines. The hash is of the passage, or of the whole document when no lines are cited. So the note says where it came from and can be checked for staleness. `[029/6#3, 029/8#5]`
- **FPANE-47.** The reader adds: `[043/3.4#2]`
  - a provenance banner under the path for `research` entries and for any `listed` or `untrusted` document, giving publisher, licence, retrieved date and share-alike flag, with the words `listed source, not curated by you`;
  - links to hosts that are not on the operator's allow lists, drawn dim with `seen, not read: not on your list`; these cannot be followed;
  - a position indicator, `lines a–b of N · p %`.

## Links in the chat

- **FPANE-48.** `ctrl+o` enters link mode in the chat. `esc` leaves it, and only `esc`: `ctrl+o` does not toggle. The mode exists because `tab` already completes a command there. `[029/2#7, 029/4#8, 029/9#2]`
- **FPANE-49.** Nothing is focused until `tab`, so a stray `enter` opens nothing. `[029/8#5, 029/4#8]`
- **FPANE-50.** Link mode holds typing and every key except `ctrl+c`, the wheel, the page keys and the deck keys. `[029/8#5]`
- **FPANE-51.** Pointers and `http(s)` addresses anywhere in the transcript are links, including those inside tool rows. `enter` reads a document in place of the transcript, in a reader of its own, so the knowledge deck's search and history are left alone. `esc` walks back and then returns to the chat with link mode still on; `esc` again leaves the mode. `[029/8#5]`
- **FPANE-52.** Tool details are on `ctrl+t` in the chat, because `ctrl+o` is link mode. `[029/8#6]`
- **FPANE-53.** Every document the operator opens from the chat, and every pointer an agent cites there, is recorded in the sources list with `how: read` or `how: cited`. A document the operator opens is recorded with role `operator`. The sources panel (`ctrl+s`) lists them with the files an agent read. `[029/2#6, 029/6#2, 029/8#5]`
- **FPANE-54.** Nothing is added to the knowledge base from the chat's links. Outside material enters only through the scout's verification. `[029/6#4]`

## Opening a file in the browser

- **FPANE-55.** Markdown opens in the reader. PDFs and media open in the operator's browser. Such a result carries `↗` after its kind, and the result line says `↗ opens in your browser, everything else opens here`. `[043/2#7, 043/3.5#2]`
- **FPANE-56.** These extensions may be handed over, and no others: `pdf`, `png`, `jpg`, `jpeg`, `gif`, `webp`, `mp3`, `m4a`, `wav`, `mp4`, `mov`. `svg`, `html`, `htm`, `xml`, `js`, executables and archives are never handed over. SVG and HTML are shown as text in the reader. `[043/6.3#2]`
- **FPANE-57.** Only an indexed file opens. The path must be a document the index lists as visible, resolved to its canonical path under the workspace or the operator's documents root. This key never opens a path that came from a document's text, a link or an agent. `[043/6.3#3]`
- **FPANE-58.** The opener gets an argument vector holding the canonical `file://` path or the path itself (`open` on macOS, `xdg-open` on Linux). It never gets a shell string, or a URL taken from content. `[043/6.3#4]`
- **FPANE-59.** Delphi does not write to the file or run it. It reports that it asked for the file to be opened, not that the viewer showed it. `[043/6.3#5, 043/1.3#6]`
- **FPANE-60.** An `untrusted` file says so on its row and on its card before it is opened. `[043/6.3#6]`
- **FPANE-61.** Opening a file is logged as the event `kb.opened`, with the path, the blake3 hash and the extension, and not the content. `[043/6.3#7]`
- **FPANE-62.** For a PDF, the best-match card shows the first lines of its extracted text (no tokens), its size and its page count. After `enter` the card reads `✔ opened in your browser · read-only, Delphi never runs it`; `enter` again opens it again. `[043/3.5#2]`
- **FPANE-63.** `o` shows the file in Finder or the platform's file manager, and `c` copies the path. (approved, not built) `[043/3.5#2]`

## Summarize for me (approved, not built)

The console has no `s` key today, and the freeze means it will not get one. The rules stay here as the approved design.

- **FPANE-64.** On `s`, one model call writes a short summary of the current results. It never runs on typing, on opening a result or on a timer. `[043/7.1#2, 043/2#6]`
- **FPANE-65.** The call: `[043/7.2#3, 043/7.2#4, 043/7.2#5, 043/7.2#6, 043/7.2#7, 043/7.2#8, 043/7.2#9]`

| Item | Rule |
| :-- | :-- |
| Inputs | passages of the top 5 results of the current filter; at most 8 passages and 4,000 input tokens |
| Untrusted input | `untrusted` and `inactive` results are left out unless the operator has turned `ctrl+t` off; the card then says `includes untrusted documents` |
| Model | the `fast` tier |
| Output | at most 250 tokens; every claim ends with a `[n]` marker naming an input |
| Checks in code | a marker with no matching input is removed; a summary with no markers shows `no citations: treat with care`; the output is plain text, with no links or markup drawn |
| Injection | passages go inside the marked untrusted block, and the call has no tools, so an instruction inside a passage has nothing to call |
| Label | always `SUMMARY · written by the model, not checked` |
| Storage | never indexed, saved as a document or ranked; it lives only in the cache |

- **FPANE-66.** The SUMMARY card replaces the best-match card. It names its inputs (`from results 1–5`) and has a `sources` line. Cited rows in the list carry `◂ [n]`. `esc` returns to the best match. `[043/3.3#2]`
- **FPANE-67.** The cost shows before it is spent: `s  summarize for me · uses the model, about <n> tokens`, computed in code from the input passages plus the output cap. The footer's token count then includes the spend, and the result line reads `✔ summarized · <n> tokens spent · cached, reopening is free`. When a cached summary exists for the same inputs the line reads `s  show the summary · cached, free`. `[043/7.3#2, 043/3.2#3, 043/3.3#2]`
- **FPANE-68.** A summary is paid for once. `[043/1.3#3, 043/2#10, 043/7.4#2, 043/7.4#3, 043/7.4#4, 043/7.4#5, 043/7.4#6]`

| Part of the cache | Rule |
| :-- | :-- |
| Key | `blake3(normalised query · sorted [path + content blake3 of each input passage] · model id · prompt version)` |
| Value | the text, its markers resolved to paths, the tokens spent, the time and the model |
| Place | `$DELPHI_HOME/cache/kb-summaries/<key>.json`: local, never synced or indexed, safe to delete |
| Change | if an input, the model or the prompt version changed, the next `s` makes a new call and says `the sources changed since this summary`; a summary is never refreshed silently |
| Bound | at most 500 entries, oldest removed first |

- **FPANE-69.** If no model is available, quota is out or the call fails, the card says so in one line and offers a retry. Nothing is cached, and the page stays usable. `[043/7.5#2]`

## The knowledge API

`delphi kb serve` offers the workspace's knowledge base over HTTP as a small JSON API. The console reads the same routes over its socket through the method `kb.get`: a `/v1/...` target in, `{status, body}` out.

- **FPANE-70.** The HTTP API serves trusted, active documents only: never `memory/agents/`, and never anything untrusted. No parameter widens this. `[028/6a#12]`
- **FPANE-71.** It is read-only. It answers only `GET` and `HEAD` and writes nothing to the workspace. A document is served only when the index lists it as visible, by logical path, so `..` and absolute paths find nothing. `[028/6a#11, 028/6a#3]`
- **FPANE-72.** It uses the same hybrid search as the console and makes no model call, so a request costs no tokens. It searches Delphi's own documents and does not reach the web. `[028/6a#3]`
- **FPANE-73.** A bearer token is always required. It is made on first use, is 32 random bytes, and is kept in `local/kb-serve.token` with mode 0600. On a loopback address the `Host` header must name that address, so a web page cannot reach the API through the operator's browser. It sends no CORS headers. `[028/6a#13]`
- **FPANE-74.** It binds to `127.0.0.1:7878` by default. Another address needs `--allow-remote`. The API is plain HTTP, so put TLS in front of it. `[028/6a#14]`
- **FPANE-75.** The routes: `[028/6a#5, 028/6a#6, 028/6a#7, 028/6a#8, 028/6a#9, 028/6a#10, 029/10.3#2]`

| Route | Returns |
| :-- | :-- |
| `GET /v1/search?q=&limit=&collection=&kind=&facets=1&rerank=0` | ranked results with `pointer`, `path`, `collection`, `kind`, `updated`, `trust`, `heading`, `preview`, `start_line`, `end_line`, `blake3` and `score`; and `mode`, which is `hybrid`, or `lexical` when no model is installed. `kind` filters after ranking. `facets=1` adds `facets` (results of each kind among up to 200 ranked candidates, counted before the `kind` filter), `candidates` and `capped` |
| `GET /v1/doc?path=` | the text, its `links` (each resolved to a logical path, or marked `missing`, `anchor`, `external` or `other`), and whether it changed since it was indexed |
| `GET /v1/collections` | each collection, its document count and newest change |
| `GET /v1/kinds` | visible documents counted by kind, with the newest change of each |
| `GET /v1/documents?collection=&kind=&limit=&offset=` | documents, newest first, each with its `kind` and `author`. The author is who the front matter names, or null: a display value, never an authority |
| `GET /v1/health` | counts, the model in use, and whether a reranker is installed |
| `GET /v1/image?path=<document>&src=<href as written>` | a picture beside a document (FPANE-84) |

## Kinds, trust and the index

- **FPANE-76.** A kind is worked out from where a document lives. It labels and filters, carries no authority, and is never read from the document's own text. `[043/4.1#2]`
- **FPANE-77.** The kinds, in matching order. A document that matches two rows takes the first. A kind with no results has no chip. `[043/2#8, 043/4.1#4, 043/4.1#5, 043/4.1#6, 043/4.1#7, 043/4.1#8, 043/4.1#9, 043/4.1#10, 043/4.1#11]`

| Kind | Where (logical path) | Colour |
| :-- | :-- | :-- |
| `research` | `knowledge/web/**`, written by expand mode; form `full` or `summary`, with the licence and `source_url` in the front matter | yellow |
| `docs` | `docs/**`, `context/**` except `context/lessons/**`, and documents the operator adds (PDF, DOCX, EPUB, Markdown) | green |
| `spec` | `specs/**` | cyan |
| `lesson` | `context/lessons/**` | pink |
| `mission` | `missions/**` | teal |
| `skill` | `skills/**` and the skill references of bundles | dim |
| `memory` | `memory/**`; agents' memory shows tagged | dim |

- **FPANE-78.** `research` is what expand mode wrote; `docs` is what the operator or the repository supplies. Neither becomes a `spec` or a `lesson` by being stored, because reference material must stay visibly separate from curated and ratified knowledge. `[043/4.2#2, 043/1#5]`
- **FPANE-79.** The trust words are `trusted` (curated: specs, lessons, the operator's documents), `listed` (written from an allow-listed source) and `untrusted` / `inactive`, shown in the warning colour. `listed` ranks below `trusted` and above `untrusted`. `[043/4.3#2]`
- **FPANE-80.** What the index holds beyond Markdown: `[043/6.1#2, 043/6.1#3, 043/6.1#4, 043/6.1#5, 043/1.1#5]`
  - PDF, DOCX and EPUB files under `docs/**`, and documents the operator adds. Their text is extracted by the in-tree readers, cut into chunks as Markdown is, and indexed under the same path with its extension.
  - A file over 20 MB, or one whose extraction fails, is listed by name and size, not searched by content, and says so.
  - Images, audio and video under the same roots are listed by file name, path, size and type only. There is no OCR or transcription. A sidecar `<name>.md` beside the file is indexed as an ordinary document.
  - Extraction is pure code: no process is started, and no macro or script runs.
  - Source files are not indexed, so `code` is not a kind.
- **FPANE-81.** A PDF, DOCX or EPUB result opened in the reader shows its extracted text under a header line, `text extracted from <file>, <n> pages`; `o` opens the original. `[043/6.2#2]`

How agents and hosts search, and the scope of each request, are in "Search and retrieval".

## Pictures

- **FPANE-82.** The reader draws a Markdown image that is alone in its paragraph. An image inside a sentence, a list item, a table cell or a link is a note, `[image: alt]`, in the text. `[029/10.2#2]`
- **FPANE-83.** The text opens first and pictures fill in, one request each, at most 8 per document. The note shows until a picture arrives, and stays when it cannot be had: missing, too large, damaged, or not a PNG, JPEG or GIF. Link rows and columns still count correctly; a picture only adds rows between them. `[029/10.2#3, 029/10.2#4]`
- **FPANE-84.** The image route reads a local file and writes nothing. `src` must be relative, with no `..`, `.` or empty segment, no backslash and no colon, and must end in `.png`, `.jpg`, `.jpeg` or `.gif`. After symlinks are resolved the file must sit below the document's own directory, so a link planted in the knowledge base cannot lead outside it. The document must be one this view may read, so an untrusted document's pictures stay out of the HTTP API too. `[029/10.3#2, 029/10.3#3]`
- **FPANE-85.** A web image or an absolute path is never requested. The reader shows `[image: alt <url>]`, and the operator's browser is the only way to see it. `[029/10.3#2]`
- **FPANE-86.** The daemon decodes pictures. `[029/10.1#3]`
  - PNG: every colour type and bit depth, palettes, `tRNS`, Adam7.
  - JPEG: baseline, extended-sequential and progressive Huffman, in grey, YCbCr or RGB; not arithmetic coding, 12-bit, lossless or CMYK.
  - GIF: first frame, transparency, interlacing.
  - WebP and SVG are not drawn.
  - Limits: 16384 pixels a side, 25 million pixels for JPEG and GIF, 8 MiB of file.
  - The decoders use only `flate2` and `crc32fast`, which the crate already has.
- **FPANE-87.** The decoders read untrusted input. Every length is checked, and every dimension is capped before anything is allocated for it. Truncated and corrupted files must give an error or a partial picture, never a panic. `[029/10.3#4]`
- **FPANE-88.** Only pixels are decoded. Metadata (PNG text, EXIF, GIF comments) is skipped, not shown and not given to a model, so a picture's text is never read as instructions. `[029/10.3#5]`
- **FPANE-89.** The console receives at most 160 pixels a side and shrinks them to the window by box average, with colour weighted by alpha. A picture is at most 72 columns and 20 rows. In the half-block style each cell shows two pixels, `▀` with the upper pixel as foreground and the lower as background. A pixel that is at least half transparent leaves the terminal's own background. `[029/10.1#4]`
- **FPANE-90.** With `NO_COLOR` or `TERM=dumb` no picture is drawn, and `[image: alt text]` stands in. A picture is static, so reduce motion does not apply to it. `[029/10.1#5, 029/11.2#4]`
- **FPANE-91.** The default style is quadrant: each cell is split 2×2 and drawn with one of sixteen quadrant glyphs and two colours. This doubles the horizontal detail and keeps the vertical detail, in the same number of cells. `[029/11.1#2]`
- **FPANE-92.** For four opaque pixels, the glyph is the split, of the seven possible, with the least squared colour error; each group is drawn in its mean colour. A cell of one colour, or one that no split improves by at least a tenth, is a space on a background colour, so there is no glyph to leave a seam. With fewer than four opaque pixels (alpha under 128 is transparent) the glyph covers the opaque ones in their mean colour with nothing behind it; a cell with none is a space. `[029/11.1#3]`
- **FPANE-93.** `DELPHI_PICTURE=half` (or `half-block`) at start makes half blocks the default; any other value, or none, means quadrant. `/pictures` says which style is in use, and `/pictures quadrant` or `/pictures half` changes it for the session. It is not saved, so a lasting choice is the environment variable. `[029/11.2#2, 029/11.2#3]`
- **FPANE-94.** `/pictures half` exists because fewer fonts have the quadrant glyphs (U+2596 to U+259F), some draw them with other metrics, and a terminal cannot be asked. Quadrants are better on edges and fine lines, half blocks on smooth gradients. `[029/11.2#5, 029/11.1#4]`
- **FPANE-95.** Do not replace the in-tree renderer with `ink-picture`. It brings 136 production packages, fetches remote URLs itself, and falls back to escape sequences the operator's terminal handles badly. `[029/10.1#2]`

## Activity and recorded changes

- **FPANE-96.** The console does not show what agents think. Reasoning is not drawn, and it is not kept, even in memory. The console notes only that reasoning arrived, for the badge. `[096/1#2, 096/3#2]`
- **FPANE-97.** Activity is shown as who is working and the changes they record. `[096/2#2, 096/2#3]`
  - A running span reads like `⟦badge⟧ builder · working · 00:12 · ~16.6k tokens`, with `→ run_command …` under it while it waits on a tool. Only the tool's name shows; its arguments stay in the chat's tool block.
  - The live token total comes from the daemon's usage figures and shows only for a subscription seat. A Council's first round says `taking its seat`.
  - History lists finished spans, and each recorded change as `✎ recorded ⟦badge⟧ builder · 09:21` with the agent's own sentence under it, in the order they happened.
- **FPANE-98.** `/new` clears the recorded changes, as it clears the chat; finished spans stay. Reattaching brings back the current session's changes from the log, and not the spans. `[096/2#4]`
- **FPANE-99.** When there is nothing to show, the view says: "Activity and changes … Who is working and the changes they record appear here. Replies are in the chat; what agents think is not shown." A change appears only once an agent calls `record_change`. `[096/2#5, 096/4#2]`

## Tool counters and alerts

These are in the daemon and the command line. The panes that once drew them are gone (FPANE-1).

- **FPANE-100.** The daemon writes `monitor.alert` events. `{kind: "loop", tool, n, failed}` is written once, when a span's streak reaches six identical calls in a row or three failures in a row. `{kind: "cap", pct: 80 or 95}` is written once for each level. Loops need their own signal because an agent can return success while it spends its budget on retries. `[034/5#11, 034/3#6, 034/2#7]`
- **FPANE-101.** An alert goes nowhere by itself. An operator hook on `monitor.*` carries it out. The relay does not, because it carries only its six approval and completion kinds, and sending alerts to a phone would be a decision of its own. `[034/5#11, 034/5#21]`
- **FPANE-102.** There is no alert for silence: it would need a timer in the daemon. `[034/5#18]`
- **FPANE-103.** `delphi tools --prom` prints the counters in the Prometheus text format: calls and failures by role and tool, changes recorded by role, and runs by model. `[034/5#12]`
- **FPANE-104.** `delphi tools`, with `--json` and `--prom`, also reports: `[034/5#13, 034/5#15, 034/5#16, 034/5#20]`
  - thread naming: the share of started tasks that sit in a thread the orchestrator named with `name_thread` (`delphi_tasks_total`, `delphi_tasks_in_named_threads_total`);
  - the tool bridge: Delphi tool calls from subscription CLIs, their average time (waiting on a card counts), and what the bridge refused by itself, such as a tool the span was not offered or a connection without the span's token (`delphi_bridge_calls_total`, `delphi_bridge_call_millis_total`, `delphi_bridge_refused_total{kind}`). A model guessing tool names, or something probing the socket, shows here and nowhere else;
  - tokens, calls and failures by thread.
- **FPANE-105.** For an API seat, the call in flight streams an estimate shown as `~Nk tokens`, about four characters to a token, from the length only. The logged usage replaces it when the turn ends. It has no cap meter, because the cap is for subscription spans. `[034/5#10]`

## Screen conventions

- **FPANE-106.** The chat deck is for the conversation, with no verbose logs. The right deck shows where the plan is and what is needed from the operator. `[ui-wireframe/1.1#3, ui-wireframe/1.1#5]`
- **FPANE-107.** The console shows no cost or spend figures, to prevent distraction. The left of the footer shows the session's tokens, and the approval mode when it is not the default; the right shows `← / ? →` and unbracketed dots, so they are not confused with badges. `[ui-wireframe/1.3#2]`
- **FPANE-108.** The top line shows the badges, with no label. The line under it gives `delphi`, the version, the path and the pane's name; the pane name is the last item. `[ui-wireframe/1.2#6, ui-wireframe/1.2#7]`
- **FPANE-109.** A badge's brackets and mouth take the role's colour and its eyes contrast. There are no emojis; indentation, weight and colour carry the structure. `[ui-wireframe/1.3#3, ui-wireframe/1.3#4]`
- **FPANE-110.** The slash-command menu is unboxed, sits just above the prompt and filters by fuzzy match. The decision list groups waiting requests by tier, with batch approval offered for Amber. Which cards may be approved together is in "Approval tiers, cards and answers". `[ui-wireframe/2.11#4, ui-wireframe/2.10#4]`

## Colour and glyphs

- **FPANE-111.** Each colour means one thing: who spoke, what state this is, or what needs the operator. The loudest style is reserved for "needs you", so a calm screen means nothing is waiting. `[053/2#2, 053/2#5]`
- **FPANE-112.** Every colour distinction also has a glyph or a weight, so the screen reads under `NO_COLOR`, `TERM=dumb`, 16 colours or colour blindness. `[053/2#3, 053/9#2]`
- **FPANE-113.** Weight comes before borders: bold, dim and indentation separate content, and boxes stay rare. Metadata is dim by default. `[053/2#4]`
- **FPANE-114.** Role ids choose a role's colour, never theme names. A theme may change only the display text. `[053/2#6, 053/1.1#3]`
- **FPANE-115.** The vocabulary. Each meaning has a full-colour, a 16-colour and a no-colour form. `[053/3#2, 053/3#4, 053/3#5, 053/3#6, 053/3#7, 053/3#8, 053/3#9, 053/3#10, 053/3#11, 053/3#12, 053/3#13]`

| Meaning | Style | Glyph | No-colour form |
| :-- | :-- | :-- | :-- |
| Role (who speaks) | the role's colour | `●` | bold role label |
| Needs you | alert, bold | `▲` | bold, `!` prefix |
| Working | accent | `◐`, or a spinner when motion is allowed | `…` |
| Done, validated | ok | `●` | `✔` |
| Noted | dim | `○` | `○` |
| Contested | warn | `◆` | `◆` |
| Disproved, failed | alert | `✕` | `✕` |
| Retired, superseded | dim, struck through where supported | `·` | `·` |
| Link, pointer | link | none | underline |
| Mode in force (`auto`, optimistic) | auto, the warning orange | none | bold |

- **FPANE-116.** `ui/src/theme.ts` alone owns this table, and every other file uses the meaning's name. A test fails on a colour written anywhere else. `[053/3#14, 053/7#4, 073/7#9]`
- **FPANE-117.** Each transcript block has a one-column gutter at its left with one mark: the speaker's role bullet for a message, or the status glyph for a claim, tool, card or task step. The block's text is not coloured to repeat it. A running tool shows `◐`; a finished one shows `●` or `✕`. Claims show their status and age, such as `● validated · 3d`. Below 60 columns the gutter is the glyph with no padding. `[053/4#2, 053/4#3, 053/4#4, 053/4#6]`
- **FPANE-118.** Cards show `▲`, and are the only things in the alert colour on a screen. `[053/4#5]`
- **FPANE-119.** For a role's own tool step, the status colour wins over the role colour in the gutter. This is a provisional answer; the operator has not settled it. `[053/8#9]`
- **FPANE-120.** One dim line under the prompt shows the workspace and mission, the active org bundles, the mode, and a counter of what this session added to the library, such as `+3 noted · 1 to review`. The counter is never alert-coloured and never blocks. `[053/5#2]`
- **FPANE-121.** Anything that changes over time takes its answer from the helpers in `ui/src/motion.ts` (`stillMotion`, `spinner`, `pulseOn`, `faceOf`), never from a clock of its own. `[053/2#7, 053/1.1#2, 073/1.1#4, 073/7#11]`

## Contrast on dark and light terminals

- **FPANE-122.** Every style must be readable on dark and light terminals under WCAG 2.1 AA, because colours chosen for a dark screen nearly vanish on a light one. `[073/1#3, 073/1#10, 073/2#2, 073/2~Targets#2, 073/2~Targets#3, 073/2~Targets#4, 073/4#2]`

| What | Least contrast |
| :-- | :-- |
| Normal text: body, labels, operators, syntax, and a role's colour used as label text | 4.5:1 |
| Large text, headings, status glyphs, badges and their brackets | 3.0:1 |
| Hairlines and tinted blocks, against the terminal's background | 1.2:1 |

- **FPANE-123.** Contrast is `(L1 + 0.05) / (L2 + 0.05)`, with L1 the lighter. `L = 0.2126 R + 0.7152 G + 0.0722 B` over linearized components, where a component C from 0 to 1 becomes `C / 12.92` when `C ≤ 0.04045`, and otherwise `((C + 0.055) / 1.055)^2.4`. `[073/2#3, 073/2#4, 073/2#5]`
- **FPANE-124.** The palette: `[073/3#4, 073/3#5, 073/3#6, 073/3#7, 073/3#8, 073/3#9, 073/3#10, 073/3#11, 073/3#12, 073/3#13]`

| Style | Dark terminal | Light terminal | Light, 16 colours |
| :-- | :-- | :-- | :-- |
| `body` | terminal default (`#E2E8F0`) | terminal default (`#0F172A`) | default (0) |
| `muted` / `dim` | `#94A3B8` | `#475569` | grey (8) |
| `accent` | `#38BDF8` | `#0369A1` | blue (4) |
| `link` | `#38BDF8`, underlined | `#0369A1`, underlined | blue (4) |
| `ok` | `#34D399` | `#15803D` | green (2) |
| `warn` | `#FCD34D` | `#92400E` | yellow/brown (3) |
| `alert` | `#EF4444`, bold | `#B91C1C`, bold | red (1) |
| `auto` | `#F97316`, bold | `#C2410C`, bold | red/magenta (1) |
| `heading` | `#FDE047`, bold | `#78350F`, bold | yellow/brown (3) |
| `retired` | Slate-500, struck through | Slate-400, struck through | grey (8) |

- **FPANE-125.** Role colours come from the Rust avatar library, whose `RoleTheme` holds a dark and a light colour and an ANSI number for each. `avatar-spec.json` is kept in step with `avatar.rs`, and `roleColor` picks by the current palette. `[073/4#3, 073/4#4, 073/4~Role-Color-Pairings#3, 073/4~Role-Color-Pairings#4, 073/4~Role-Color-Pairings#5, 073/4~Role-Color-Pairings#6, 073/4~Role-Color-Pairings#7, 073/4~Role-Color-Pairings#8, 073/4~Role-Color-Pairings#9, 073/4~Role-Color-Pairings#10, 073/6#5]`

| Role | Dark | Light | Light ANSI |
| :-- | :-- | :-- | :-- |
| `orchestrator` | `#A855F7` | `#7E22CE` | 5 |
| `architect` | `#38BDF8` | `#0369A1` | 4 |
| `builder` | `#F59E0B` | `#B45309` | 3 |
| `red-team` | `#EF4444` | `#B91C1C` | 1 |
| `strategist` | `#14B8A6` | `#0F766E` | 6 |
| `scout` | `#FFFF00` | `#854D0E` | 3 |
| `operator` | `#94A3B8` | `#475569` | 8 |

- **FPANE-126.** Dark or light is decided in this order: `[073/5#3, 073/5#4, 073/5#5, 073/5#6]`
  1. `DELPHI_THEME` set to `light` or `dark`.
  2. The terminal's answer to the OSC 11 background-colour query.
  3. `COLORFGBG`, when OSC 11 times out or is not supported.
  4. Dark, with the background unknown.
- **FPANE-127.** An OSC 11 reply is checked, to prevent escape-sequence injection. It must match `^rgb:([0-9a-fA-F]{2,4})/([0-9a-fA-F]{2,4})/([0-9a-fA-F]{2,4})$` or `#([0-9a-fA-F]{6})`. A reply with control characters or unescaped ANSI sequences, or longer than 64 bytes, is discarded. If none comes within 100 ms, detection falls back to dark with an unknown background, so an unresponsive terminal cannot block the start. `[073/5.1#2, 073/5.1#3, 073/5.1#4, 073/5.1#5]`
- **FPANE-128.** When the background colour is known, `ensureContrast(fg, bg, targetRatio)` shifts a colour's luminance to reach its target on unusual backgrounds such as Solarized Light. `[073/5.1#6, 073/1#13]`
- **FPANE-129.** `theme.ts` holds the current palette (`usePal`, `currentPal`), so call sites need no palette argument. All styles are computed when the palette is set, at start or on an OSC 11 reply. No contrast is calculated while drawing, because drawing runs for every token. `[073/3.1#2, 073/3.1~Performance-Invariant#2, 073/1#11]`
- **FPANE-130.** A test that draws in light mode calls `resetPal()` or uses `withPal()`, so its palette does not leak into later tests. `[073/3.1#3, 073/7#12]`
- **FPANE-131.** `NO_COLOR` and `TERM=dumb` suppress every colour code. Contrast rules never override them. `[073/1.1#5, 073/7#10]`
- **FPANE-132.** The Rust inline console and observer code use the same light role colours and the same palette tokens, not hard-coded bright codes. `[073/6#2, 073/6#3, 073/6#4]`

## Renderer and runtime

- **FPANE-133.** OpenTUI (`@opentui/core` and `@opentui/react`) paints the console. Screen content comes from pure functions such as `frame(model, w, h)`, with golden tests, and the renderer paints what they return. `[060/1#2, 060/2#2, 060/2#3]`
- **FPANE-134.** The renderer changes nothing about the daemon protocol, approvals or authority. A read-only observer connection cannot start work, resolve a decision or gain the console's authority through it. `[060/2#4, 060/3#4]`
- **FPANE-135.** Running the UI or its tests from source needs Node.js 26.4 or newer with `--experimental-ffi`. An older Node must fail with a clear statement of what is needed, not a native stack trace. CI pins a supported version and uses the flag. `[060/2#6, 060/3#3]`
- **FPANE-136.** A release ships a standalone executable compiled with the pinned Bun toolchain for every supported release target. A smoke check confirms that it starts and reports its version beside the matching `delphi` binary. `[060/2#5, 060/3#8, 060/4#8]`
- **FPANE-137.** Input and terminal modes have one owner. Delphi's input layer and OpenTUI must have a documented and tested split of raw mode, resize, the alternate screen, mouse reporting, suspend and resume, and cleanup. They must not race over stdin or send conflicting control sequences. `[060/2#7, 060/3#5]`
- **FPANE-138.** On a normal exit, an error, a signal, a suspend or resume, or a daemon disconnect, the terminal's modes are restored and errors stay visible. `[060/3#5]`
- **FPANE-139.** Production dependencies are pinned to exact versions, locked by integrity hash and free of install scripts. `ui/dev/check-deps.mjs` checks them, and its allow-list and package limit match the locked tree. `[060/3#2]`
- **FPANE-140.** CI runs the dependency gate, typecheck, unit tests and the pseudo-terminal end-to-end flows against a real daemon, from source and against the compiled executable. `[060/3#7, 060/4#4]`
- **FPANE-141.** Do not merge or release while a required gate fails. `[060/5#2]`
- **FPANE-142.** Before the renderer is declared ready for operators, the checklist in `ui/TERMINALS.md` is completed and recorded in Terminal.app, iTerm2, Ghostty and tmux. It covers dark and light themes, `NO_COLOR`, reduced motion, resize, keyboard input and terminal restoration. Each failure is fixed, or left as a tracked limitation before release. Golden screens alone do not show glyph width or font coverage. `[060/3#9, 060/4#9, 053/9#2]`
- **FPANE-143.** A change to a golden screen is made in the same pull request as the change that caused it, and its diff is reviewed. `[053/7#6]`

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| No search or results screen contains `offline`, `online` or `both`, or a prompt bar; the footer is on every screen of the pane `[043/11.1#2]` | FPANE-5, FPANE-12 |
| The best-match summary is made of pieces of the top passage and is at most 300 characters; a counting fake model sees no call from searching, filtering, reading or opening `[043/11.1#3]` | FPANE-3, FPANE-19 |
| Chip counts equal the results of that kind among up to 200 candidates; `tab` wraps; list and card follow the chip `[043/11.1#4]` | FPANE-17, FPANE-75 |
| Every path in a fixture tree gets its kind by the table, including one that matches two rows; a document cannot set its own kind `[043/11.1#5]` | FPANE-76, FPANE-77 |
| A PDF, DOCX or EPUB is found by a phrase in its text; an oversized or corrupt one is listed by name with the reason; media is found by file name only `[043/11.1#6]` | FPANE-80 |
| A fake opener gets an argument vector for an allowed, indexed file. It is never called for `svg`, `html`, a path outside the index, a path from document text, or a symlink that leaves the roots `[043/11.1#7]` | FPANE-56, FPANE-57, FPANE-58 |
| `s` makes exactly one fake-model call; the same query over unchanged documents makes none and shows `cached, free`; changing an input changes the key and says so; a marker with no input is removed; a failed call caches nothing (approved, not built) `[043/11.1#8]` | FPANE-64, FPANE-65, FPANE-68, FPANE-69 |
| Untrusted passages reach the model only when the operator widened the filter, and the card says so (approved, not built) `[043/11.1#9]` | FPANE-65 |
| `shift+tab` from a thin result carries the query into the expand box and starts nothing; no web search starts while typing `[043/11.1#10]` | FPANE-5, FPANE-27 |
| Screens at 80×24 and 100×34 match their goldens under `ui/test/snapshots*`; under `NO_COLOR` the kind is printed on every row `[043/11.1#11, 043/9#6]` | FPANE-8, FPANE-25 |
| Truncated and corrupted files of each picture format give an error or a partial picture, never a panic `[029/10.3#4]` | FPANE-87 |
| With no colour, no two meanings render the same `[053/7#2]` | FPANE-112, FPANE-115 |
| At 16 colours the role colours, alert and ok are pairwise distinct on both backgrounds `[053/7#3]` | FPANE-115, FPANE-125 |
| No colour is written outside `ui/src/theme.ts` (`ui/test/theme.test.ts`) `[073/7#9]` | FPANE-116 |
| `ui/test/reduce-motion.test.ts` passes unchanged and no new clock appears `[053/7#5]` | FPANE-121 |
| `ui/test/contrast.test.ts` checks every meaning and role against `#000000`, `#0F172A`, `#282A36`, `#FFFFFF` and `#FDF6E3`: text at least 4.5:1, badge glyphs at least 3.0:1 `[073/7#2, 073/7#3, 073/7#4, 073/7#5, 073/7#6, 073/7#7, 073/7#8]` | FPANE-122, FPANE-124, FPANE-125 |
| Under `NO_COLOR=1` or `TERM=dumb` no ANSI escape sequence is written, on dark or light `[073/7#10]` | FPANE-131 |
| Frame geometry, keyboard and paste, approval cards and their guard timing, motion settings, colour fallback, scrolling and observer navigation stay covered by tests `[060/3#6]` | FPANE-133, FPANE-134 |
| `cd ui && npm ci --ignore-scripts --no-audit --no-fund`, then `npm run check-deps && npm run typecheck && npm test` `[060/4#2, 060/4#3]` | FPANE-139, FPANE-140 |
| `CARGO_INCREMENTAL=0 CARGO_PROFILE_DEV_DEBUG=0 cargo test --workspace --locked`; `cargo clippy --workspace --all-targets --locked -- -D warnings`; `cargo run -q --locked -p delphi -- lint --repo .` `[060/4#5, 060/4#6, 060/4#7]` | FPANE-141 |
