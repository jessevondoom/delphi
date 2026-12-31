---
name: operator-dashboard
description: "Put what a person has to decide on web pages: a spec review of the changes to a document, one by one, and questions with their answers. Use when someone has to approve changes to a spec or a policy, or a decision can wait."
authorized_agents:
  - orchestrator
  - architect
  - writer
  - administrator
required_permissions:
  - read:all
---
# Operator dashboard

A long list of changes is hard to judge in a session. A spec review is a web page that shows the changes with a real choice first, one at a time: what each means in plain words, the old and new text, and buttons to approve, ask for a change or say "not sure", or questions with options to pick from. All others stand in one list with one button, "Approve the rest", and each can still be opened and answered by itself. The operator dashboard has three pages: **Spec reviews** lists them all and how far each is, **Decisions** shows the questions that wait on the person, and **Status** shows the live summary headline, work tables, since-last-prompt digest, deterministic snapshot facts, and expandable project log.

It needs Python 3.9 or later. Without it, show the changes and questions in the session.

## When to use
- A person has to decide on three or more changes to a document, or on changes too long to read in the session. Offer the page once, in one line; not again after a no on the same document. When they ask for it, make it at once.
- In everyday words: which websites do we trust, review these changes, let me approve the spec, let me approve this policy, show me what changed, which reviews are open, what is waiting for my decision.
- A question that can wait, or that the person passed over in the session, goes on the Decisions page (below).
- Not for one or two short changes: show them in the session.
- Not for code: the host's own review shows it better.

The page is never a condition. An answer given in the session counts as much.

## Steps
1. **Wait until the wording is settled:** no read of the text and no change to it is still under way.
2. **Write the notes,** one for each changed item (below). The command names every item that lacks one.
3. **Make the page:** `delphi spec review <document> --notes <file> --from <commit or file with the old text>`. Without `--from` the whole document counts as new. Add `--open` once the person wants the page. It prints the path. Make it again after a change to the document: answers to items whose words stayed the same are kept. With `--out <file>` the page goes where the person wants it, and its answers and the dashboard stay where they are.
4. **Wait for Submit** while a review is open: `delphi spec review --wait` in the background, where your host can do that and wakes you when a command ends. It listens on this computer only, takes answers to any spec review of the project, files them, prints them and ends. Exit code 3 means that the time was up, 60 minutes unless you give another number: start it again once the person is back in the session. Say in one line whether Submit will reach you or the answers are to be pasted.
5. **When they paste their answers instead,** save the text as pasted to a file and run `delphi spec review --answers <file>`.
6. **Say what happens next:** which items are approved, which need a change and who changes them. If a review is still open, start the wait again before you work on the answers. When the command says that the document has changed since the page was made, make the page again before you act on the answers. An answer to another window's question you pass on to that window where you can; the entry stays owed until someone takes it up.

When more than one review is open, or a question waits too, give the dashboard and not a list of links: `delphi spec review --dashboard --open`.

A worker with no shell hands its notes to the session that started it. With no browser, on a remote computer, or when the operator is connected through Remote Control (mobile or a secondary browser that cannot open host `file://` pages), run the command of step 3 with `--text` instead of `--open` or `--wait`: it prints the same items and notes, and writes nothing. Show them and ask about at most five at a time in the session, or make the page and say where it is.

## The notes
A JSON file. An item's name is the rule's id, or its heading after those above it (`Fees > Late payment`), or `Opening` for the text before the first heading.

```json
{
  "title": "The new fee rules",
  "intro": "Why these changes are made, in two sentences.",
  "read_by": "the treasurer, on Monday; nobody else",
  "items": {
    "Fees > Late payment": {
      "name": "A fee after thirty days",
      "plain": "Takes away the free second reminder. A fee of 5 is due after thirty days.",
      "code": "Today there is no fee.",
      "choices": [
        {
          "question": "How long before the fee is due?",
          "suggest": 1,
          "options": [
            {"say": "Thirty days", "means": "Matches our suppliers.", "draft": true},
            {"say": "Sixty days", "means": "Keeps the old grace period."}
          ]
        }
      ]
    }
  }
}
```

- `plain` says what the change means for the reader, a loss or a weakening included. Its first sentence stands in the list above "Approve the rest", so an item that takes something away says so there.
- `code` is for a rule or a plan: what exists today. It can be left out.
- `choice` is for wording that settles something the person has not decided, where another answer would change what is made. Give a recommendation if you have one. Wording that only carries out what they decided is no choice. About six choices to a page are as many as people answer well.
- `choices` replaces `choice` when the person can pick from options (an item has one or the other): one or more questions, each with `question`, two to four `options` (each with `say` and `means`), optional `suggest` (the option's number, from 1), and at least one option marked `"draft": true` for what the new words already hold. Mark an option `"draft": true` only when the item's new text really says it: marking one the text does not hold turns its pick into an approval of words that are not there. Code checks the required parts and that at least one option is marked; only the writer and the reader, against the new words below, can tell that the mark is truthful. The page adds a box for the person's own words. Picking marked options on every question with no own words approves all the new words of the item; any other pick or any own words asks for new words.
- `read_by` says who besides the writer has read the document, or that nobody has. It has to be there.
- Claim no test, read or approval you did not see. Do not press for a yes, and never call a change small in place of saying what it does.

## Asking on the Decisions page
What you need at once you ask in the session. What can wait, or was passed over there, you put on the Decisions page:

```json
[
  {
    "title": "The first quay",
    "question": "Which quay do we survey first?",
    "why": "The boat is ours for one day, so only one can go first.",
    "answers": [
      {"say": "The north quay", "means": "It is open all week, so nothing can stop us."},
      {"say": "The south quay", "means": "It needs a permit, which takes two days."}
    ],
    "we_suggest": 1,
    "open": "notes/quays.md"
  }
]
```

1. **Add them:** `delphi open add --ask <file>`. Two to four answers each. `we_suggest` (the number of an answer), `open` (a web address or a file inside the project's folder) and `asked` (the day) can be left out. The questions go into the project's open list, `delphi open list`, and from there on the page.
2. **Say in one line that you added some,** then wait for Submit as above. After that, say at most once a session how many wait, with the dashboard, and do not repeat them unless asked. With no browser, show them in the session, at most five at a time.
3. **An answer given in the session** counts as much: `delphi open answer <id> --hash <as open list shows it> [--pick <n>] ['<their words>']`.
4. **Read the answer.** Their own words are the answer; a pick beside them only says what they are about. Where the two differ, the words win. Say in one line how you read it before you act, and ask when you cannot tell.
5. **Look again right before you start the work:** `delphi open list`. When a newer answer comes while you work, say what is already done and go by the new one. When the question was changed, its answer has lapsed and it waits again.
6. **Close it with the result:** `delphi open close <id> --told '<result>' --given <n>`: `n` is the number after `given` in `delphi open list`, not the pick. When an answer asks something back, close the question as withdrawn and ask a better one.

What makes a good question:
- The person can choose from what stands there. "Read this file" is homework: read it yourself first and ask for the choice that is left.
- No decision in force settles it. Look with `delphi decision list`.
- It is no landing, pushing, publishing or deleting: ask for those in the session, when they are about to happen.
- An answer never stands in for words or a yes that a command asks for at a terminal, for your host's own permission question, or for the approval of a text, which is a spec review's.
- What should hold later is also saved with `delphi decision save`.

## Sites the person may want to rely on
Below the questions the Decisions page offers sites that recent work cited more than once. The counts show how much we used a site, not how good it is, and nothing is on the list until the person says what they rely on it for.

1. When they ask who we rely on, or which sites to approve, run `delphi library relied-on --offered` and give them the page it ends with. When `delphi check sources` says that sites are on offer, pass that on once, in one line. The sites wait on nobody: do not press for an answer.
2. Wait for Submit as above, once. For sites alone the wait is not started again.
3. With no browser, write one answer at a time, on the person's word only: `delphi library relied-on --rely <site> --as <own-documents|news|papers|first-look>`, `--rely <site> --for "<their words>"` or `--refuse <site>`.
4. Say in one line what is on the list now. An entry that is there is changed in `relied-on.md` itself.

## A brand
The pages can carry another name and look: `--brand <folder>` for one spec review, or `review_brand = "<folder>"` in `config.toml` for all of them. The folder holds `brand.toml`, and up to two pictures, SVG or PNG:

```toml
name = "Harbour Trust"             # needed; stands in the header where there is no logo
title = "Decisions at the harbour" # in place of "Operator dashboard"
font = "Inter"                     # typefaces the reader's computer has: font, display (headings), mono (code)

[light]
logo = "logo.svg"
go = "#0a6e5c"                     # the main colour; goink is the text on it

[dark]
logo = "logo-dark.svg"
go = "#38c9a8"
```

The other colours are `bg`, `panel`, `inset`, `line`, `ink`, `soft`, `add`, `addbg`, `del`, `delbg` and `ask`. What is left out stays as it is. A brand changes looks and names, never what is shown or asked. Make one only when the person asks for it.

## The three states
| State | Means |
| :-- | :-- |
| Pending | No answers yet |
| In progress | Some answers, or all approved but not yet submitted or pasted |
| Approval complete | Every item approved in its present words, and the answers submitted or pasted |

A finished review stays finished when its document changes: the dashboard says for which text the approval was. Make the page again, and it is "In progress" for the items whose words changed. A page put elsewhere that is no longer there is listed as "Missing"; make it again.

## Status page (`#status`)
**Hades (`administrator`)** audits the live board (`status.md`), checkpoint summaries (`summaries/`), and `docs/index.html` drift (`delphi summary site-check`), handing exact commands to the root session to apply:
- `delphi summary headline "<text>" [--from <id>]`
- `delphi summary slice (--wip | --planned) --work "<name>" --size XS|S|M|L|XL --host "<host>" --status "<update>" [--remove]`
- `delphi summary digest "<text>" [--kind finding|landed|design|decision|session-end|note] [--major]` (clears on each genuine user prompt except the last 3 `--major` items, regardless of age)
- `delphi summary checkpoint --headline "<text>" --body-file <path|-> [--major] [--host <host>]` (writes an immutable snapshot shown in the Status page's **Project log** with **Show more**)
- `delphi summary site-check [--path docs/index.html] [--write]` (verifies/patches deterministic counts only; never auto-rewrites benchmark caveats)

## Visual design review cards
When presenting visual or brand options for review, reuse `dashboard/visual_card_template.html`: side-by-side light/dark panes with hero, header lockup, 16px favicon, option tag badge, and a short rationale per card.

## Limits
- Never write, fill in or submit an answer yourself. Only what the person submitted or pasted is one.
- The states inform; nothing acts on them. An approval covers the wording of its item, and no building, merging, sending or publishing.
- Answers live in one browser until they are given. Another browser shows only those that were.
- The pages hold the document's words. Put them on no website unless the person says so. When the library is itself a git repository, pushing it takes `reviews/` along: pages, answers and all.
