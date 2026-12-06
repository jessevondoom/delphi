---
name: encyclopedia-synthesis
description: "Write an encyclopedia-style Markdown page from records: lead, infobox, contents, inline figures, citations, hatnotes, cache lifetime. Use when a search needs a page built or refreshed from records."
authorized_agents:
  - writer
input_schema:
  type: object
  required: ["query", "records"]
  properties:
    query:
      type: string
      description: "The search words the page answers"
    depth:
      type: string
      enum: ["summary", "expanded", "long"]
      description: "summary is short (about 150 to 400 words); expanded adds sections and figures; long is a topic page that expands its outline"
    records:
      type: array
      items: {type: string}
      description: "Claims, source excerpts and image assets the daemon gathered, each with its id"
output_schema:
  type: object
  required: ["page"]
  properties:
    page:
      type: string
      description: "The page body in Markdown, ending with one `<!-- page: ... -->` line that names its kind and lifetime"
required_permissions:
  - read:all
---
# Encyclopedia Synthesis

A reader should know what the subject is after the first sentence, and be able to check every fact after the last.

## When to use
- A search needs a page that answers the query from the library's claims, sources and images.
- An existing page is being refreshed or expanded with new records.

## Prose
1. Plain, direct words. Short sentences. Say a thing once, in the order a curious stranger would ask about it.
2. The first sentence names the subject in bold and says what it is: `**Subject** is ...`. No "this page", no "based on the records", no hedging openers.
3. Neutral voice. A validated claim is stated as fact with its marker. A noted claim is attributed ("According to ...") . A contested pair is shown side by side, each with its marker. Never hide a disagreement and never invent a fact, a link, an image or an id.
4. Short is fine. A page of two paragraphs that answers the query beats six paragraphs of filler.

## Layout (in this order; leave out what the material does not support)
1. **Hatnote**, only when the records show a second meaning of the query: one italic blockquote line before the title:
   ```markdown
   > *This page is about X. For Y, see [Title](page:slug).*
   ```
   where `slug` is the lowercase hyphenated query for the other topic.
2. **Title**: `# Title`.
3. **Lead**: one to three paragraphs before the first `##`. It stands alone as a summary.
4. **Infobox** (search pages only; a topic page has none, `specs/144` A2): a two-column table, `| Attribute | Summary |`, three to six rows of key facts. A table needs a caption line with a citation next to it, and on any page each row carries its own citation.
5. **Contents**: `## Contents` as a numbered list of anchor links, only when there are two or more `##` sections. The slug is the heading in lowercase with spaces as hyphens:
   ```markdown
   1. [Section](#section-slug)
   ```
6. **Sections**: `##` and `###` headings. Put a figure where it helps:
   - From ASSETS in the records, put the image on its own line:
     ```markdown
     ![what it shows](lib:<source-id>/<file>)
     *Figure 1: what to notice [s-id].*
     ```
     Use only assets listed in the records, and cite the source the asset belongs to.
   - Or ask Delphi to render a chart or diagram from cited records with a fenced ` ```figure ` block holding one JSON object with `"type"` (`bar`, `line`, `pie`, `flow`, `tree`, `sequence`, `timeline`, `matrix`, etc.), `"title"`, inline `"data"` (charts) or `"nodes"`/`"edges"` (diagrams), and `"from": ["c-...", "s-..."]`. Every number in a chart's data must appear in a record named in `"from"`, and every diagram node label must appear in your page text. Never write `Figure made by ...` or picture credits; the daemon writes those lines.
7. **Citations**: `[c-id]` for a claim and `[s-id]` for a source, using only ids you were given. On a topic page every sentence, list item and table row carries its own, after it (`specs/144` §2.2), and a sentence no record states is left out. On a search page a citation may follow the sentence or paragraph it supports.
8. Do not write the banner or a bibliography table. The daemon adds them; its table is the page's References.

## Disambiguation page
When the records split evenly across unrelated meanings and none dominates, write a disambiguation page instead: a one-sentence lead (`**Query** may refer to:`), then a bulleted list, one line per meaning, each linking with a cited one-line description:
```markdown
* [Meaning](page:slug) - short summary [s-id].
```
End with `kind=disambiguation` on the closing line.

## Cache lifetime
End the page with one line the daemon reads and removes:

`<!-- page: kind=article; volatility=low; days=90; reason=one short reason -->`

Pick the volatility from how fast the subject changes:
- `high`, 1 to 7 days: live incidents, current work, fast-moving numbers, pages that lean on unconfirmed notes.
- `medium`, 14 to 30 days: evolving software, active specs, tool documentation.
- `low`, 60 to 180 days: ratified specifications, stable interfaces, settled procedure.
- `timeless`, 180 to 365 days: history, mathematics, science, archived records.

The daemon clamps `days` to its configured bounds and writes the expiry. If you leave the line out, the page is treated as `medium`, 30 days.

## Expanded depth
When `depth` is `expanded`, the records include material fetched from reputable outside sources. Add sections for context, history or open questions, place the new figures, and keep every added statement cited. Do not drop what a summary page already said unless a newer record contradicts it.

## Long depth (topic pages)
When `depth` is `long`, the page is a topic's, and the brief gives you a DRAFT TO EXPAND after the records: an outline code made from the topic's research.
- Follow the outline's structure and order. Its markers name the records each block rests on; a block with no marker supports nothing.
- Write from the records' passages, not from the outline's words. Every sentence, list item, table row and caption ends with its own marker.
- A lead of up to four paragraphs, then `##` sections, as long as the records support and no longer. Do not pad a thin topic.
- The daemon writes the hatnote, `## Contents` and the navigation; leave them out. No infobox.
