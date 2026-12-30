---
name: bundle-what-you-know
description: "Turn what an organisation knows, has decided and does into one bundle to give a colleague, a partner or a new starter. Guided: drafts from its own material, and asks before a confidence goes in."
authorized_agents:
  - administrator
  - writer
required_permissions:
  - read:all
  - write:project
---
# Bundle What You Know

For someone who has never made a bundle. It is their knowledge: you draft, they decide.

## When to use
- Someone wants colleagues, partners or a successor to have what they or their organisation know.
- The same questions keep reaching the same person.
- In everyday words: hand over, pass on what I know, share our know-how, how we do things here, onboarding pack, make a bundle.
- Not for installing a bundle someone sent (`delphi bundle add <file>`).
- Not for sending research findings alone: `delphi package take <folder>` lists them, and makes a page anyone can open.

## Steps
1. **Ask three things, one at a time:** who will receive it; what they keep asking; what has been decided, and by whom. Then ask what material they can point you to. Start with three to five pages.
2. **Start the folder:** `delphi bundle start <folder> --name "<organisation>"`. Its README says where each page goes.
3. **List what Delphi holds:** `delphi bundle take <folder>`. Copy only what they pick, by its id.
4. **Draft from their material only.** One page per question: the answer first, then the reason. Turn a Word file into a page; they compare both. A decision is one line in their words. A task done the same way each time can be a skill.
5. **Ask before you write** a person's name, contact details, or anything said in confidence. Prefer an office to a name ("the director"). No answer means no.
6. **Mark what nobody checked.** Write `Not checked:` before it, with who could confirm it.
7. **Have them read every page,** one at a time, and correct it. Ask of each: is it true, is it still so, may every receiver see it? A page they have not read stays out.
8. **They make the file,** in their own terminal: `delphi bundle make <folder>`. It shows everything, the maker's name included, then asks. Never answer for them.
9. **Stop there.** Say where the file is and that anyone who has it can read it all. Never send, upload or attach it yourself.

## Output format
- **For:** <who, and what they keep asking>
- **Pages:** <page: where it came from, read by the author yes or no>
- **Left out:** <what, and why>
- **Not checked:** <claim: who could confirm it>
- **Next:** <one command, or one page to read>

## Example
A night shelter's coordinator is leaving. New staff keep asking why volunteers stop coming: one page answers it; "bids only above £10,000" goes in as a decision of the board; an illness told in private stays out.

## Pitfalls
- Copying a whole shared drive. Nobody reads it.
- Filling a gap with what others usually do.
- Taking "looks fine" for read.
