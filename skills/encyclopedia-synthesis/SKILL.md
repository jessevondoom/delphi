---
name: encyclopedia-synthesis
description: "Write an encyclopedia-style page about a subject from sources and claims already in the library: a lead that stands alone, sections, a citation on every sentence. Use when a topic needs a reference page."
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
      description: "Claims, source excerpts and images from the library, each with its id"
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
- A question should be answered by a page built from the library's claims and sources.
- An existing page is being refreshed or expanded with new records.
- In everyday words: wiki article, reference page, overview of a subject, background page.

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
4. **Infobox**: a two-column table, `| Attribute | Summary |`, three to six rows of key facts. A table needs a caption line with a citation next to it, and on any page each row carries its own citation.
5. **Contents**: `## Contents` as a numbered list of anchor links, only when there are two or more `##` sections. The slug is the heading in lowercase with spaces as hyphens:
   ```markdown
   1. [Section](#section-slug)
   ```
6. **Sections**: `##` and `###` headings. Put a figure where it helps:
   ```markdown
   ![what it shows](<path of the image>)
   *Figure 1: what to notice [s-<source-id>].*
   ```
   Use only images the records hold, and cite the source each belongs to. Every number in a chart must appear in a record you cite.
7. **Citations**: `[c-id]` for a claim and `[s-id]` for a source, using only ids you were given. Every sentence, list item and table row carries its own, after it, and a sentence no record states is left out.

## Disambiguation page
When the records split evenly across unrelated meanings and none dominates, write a disambiguation page instead: a one-sentence lead (`**Query** may refer to:`), then a bulleted list, one line per meaning, each linking with a cited one-line description:
```markdown
* [Meaning](page:slug) - short summary [s-id].
```

## Done when
`delphi check <page>` reports nothing left to fix, or what it still reports is shown to the reader as unsupported, and the first paragraph answers the question on its own.

## Pitfalls
- Padding a thin subject. Two paragraphs that answer the question beat six of filler.
- Smoothing over two sources that disagree.
