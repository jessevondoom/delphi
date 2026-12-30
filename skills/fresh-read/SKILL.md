---
name: fresh-read
description: "Have someone who did not write it check facts, code, a plan or finished work against the whole source before it is relied on. Use before an important decision, before sending work out, or when asked to check or red team it."
authorized_agents:
  - orchestrator
  - validator
  - red-team
required_permissions:
  - read:all
---
# Fresh read

A writer misses what they left out. A reader who starts clean, with the whole source, finds about half of it. That is the best check known here, and it is not proof.

## When to use
- A decision, or work for other people, will rest on claims from sources.
- Code or a plan is about to go out, and only its author has read it.
- You are about to say something is done, fixed or confirmed.
- In everyday words: check my work, fact check, is this right, is this claim supported by the source, am I done, verify before saying it is finished, second opinion, red team this.
- Not for a small or reversible change, or a draft you will rewrite anyway.

## Steps
1. **Run what a program can check first:** `delphi check <file> --strict` for pointers, quotes and numbers; the tests for code. Mend what fails. Keep its notes for step 4: the reader starts without them. `delphi check sources <file>` shows what kind of source each claim rests on. Keep the fingerprint `check` prints.
2. **Start one new worker that did not write it.** Default: one worker with the whole work and all its sources; for many sources, you may split them across workers so long as every claim goes to a worker holding all of its sources (see `Facts` and `Before it goes out`). Any model will do; another family is not shown to be better. No workers here? Ask the operator to open a new session, or say that only the author has read it.
3. **Give it the work, the whole sources and one section below,** `Facts`, `Code` or `Plans`. Leave out your reasoning, your doubts and how many faults you expect. Write the claims you give it to a file, numbered, each with the sources it cites. Give the fingerprint too, and ask for `Read: <fingerprint>` as the first line of the answer. Under it goes one line for each source the reader read, `Source: <source id> <first 16 digits>`, the digits copied from what it was given, and none for a source it did not read.
4. **Check its answer.** Save its answer and run `delphi check reply <answer> --of <file> --claims <list>`. Ask again about each claim it left out. Look for any sentence it cannot find, since a page saved from a PDF can hide a true one, and drop the finding if the sentence is not there. Open the source yourself for each finding before you change anything; some will be wrong. Then go through the notes of the strict look that the reader did not settle. For each rounded figure the conclusion rests on, put the exact one in its place: does it cross a limit, turn a comparison, or go into a sum? If the conclusion changes, write the exact figure. For each doubtful one it rests on, open the source and see whether its number means that.
5. **Correct the work.** Put the lost condition back; do not only soften the wording. A second read only after real changes, never a third.
6. **Tell the operator** who read it, what was found, what you changed and what nobody could check.

## Facts
Default to one worker per source with every claim that rests on it, numbered, or one worker with all sources. A claim that cites several sources goes to one worker with all of them: the answer of a worker that had only some of them settles nothing. With a shell it reads each source with `delphi library read <source>`, part by part, so that the full read is on record; without one, say that it is not. Say to it:

> You check statements against the source they cite. Read ALL of it, first line to last, including tables, limits and appendices, before you judge. Do not rely on what you remember about it. For each statement decide whether a careful reader of the source would accept it as written:
> - holds: the source supports it, with no condition left out that would change how someone uses it
> - holds, but: right as it stands; a detail is missing that a careful writer would add and that changes nobody's use of it
> - stretched: true in part, but the scope, a condition, the strength or the version is lost, so that a reader would use it where the source does not support it; or the writer's own inference is presented as the source's finding
> - wrong: the source says otherwise, or does not say it
>
> Some, all or none may hold. Do not guess at how many. A statement that uses the writer's own shorthand, or refers to other parts of the work, is not wrong for that.
>
> Answer one line each: the number, the verdict, the exact words that settle it in quotation marks, where they stand (`[source: path#L10-L12]` or `[s-…]`), and why in one sentence.

Its weak spot is a condition the claim never mentions. For the few claims a decision hangs on, look up yourself who was studied, how many, and under what conditions.

## Code
Give it the change, what it is meant to do, and the whole project. The host's own review command is a fair reader if it starts clean. Say to it:

> Find what is wrong with this change, not what could be nicer. Look first at failure paths, races, limits, inputs from outside, and callers of what changed. Check each sentence of every named rule against the code and tests; report any approved sentence not yet built. When you find a bug, list every other place that asks the same question. For each finding give the file and line, the input or state that goes wrong, and what happens then. Run it if you can. "Nothing found" is a good answer.

Run a finding's failing case before you believe it.

## Plans
Give it the plan and the list of decisions in force (`delphi decision list`), nothing else. Ask one open question:

> What does this plan leave out, contradict or take for granted? For each, name the decision or the line of the plan it touches.

## Before it goes out
Delphi stops work that is shared, published or packed without this.
1. Run `delphi check <file>` on each text and mend what failed. A statement with no citation stops nothing here: give it one only where it rests on a source, and never make one up. For a bundle or package, take the files in its folder, after `take`: a copy is a new text.
2. Give each text whole, with its sources, to a reader who did not write it, with the section `Facts` where it makes claims. Add the line "For the reader" that `check` prints: how many statements cite nothing, and the places code did not read. Ask also:

> May each statement rest on the sources it names? Which statement needs a source and names none? Read the places code did not read yourself: is anything in them wrong? What must be added before this goes out? Put every remark first and end with one line, `Ready to send: yes`, with nothing after it, or `Ready to send: no, because …`. If anything must be added first, the answer is no. If the text names sources but makes no claim, add the line `No claims to check`.

3. File each answer with `delphi check reply <answer> --of <file> --claims <list>`; a text that cites nothing needs no list. Several readers may share the sources; every claim you listed has to be answered by one of them that had all of its sources. An answer that is neither a plain yes nor a no counts as a no until a later reply gives a plain one: ask that reader again, and file what they say. A corrected text is a new text and needs a new answer. The second is the last: if it says no, tell the operator, who decides.
4. Never type an override for the operator, and do not suggest it as the easy way. If they choose it, tell them that a reason is asked for and kept with their own records.

With another model family set up, `ask --family <other> --final <file>` runs this read and files the reply itself.

## After a push
Unless you have already done this for what you pushed:
1. Run the tests on the files as they stand: `delphi test`. If the project names no test command, run the tests it uses and say which.
2. Have someone who did not write the change read it: the host's own review command, or a new worker with the section `Code`. Ask also whether the same mistake stands elsewhere.
3. Tell the operator in one line what was done and what was not.

The push has gone out; nothing waits for this.

## Output format
- **Read by:** a worker that did not write it (or `author only — no fresh worker` / operator new session), its model, which sections, and which sources whole.
- **Findings,** worst first, each with its proof and what was done about it.
- **Not checked,** and why.

## When facts are missing
A source nobody holds cannot be read. Name the claims that rest on it; do not let them pass as checked.

## Pitfalls
- Reading your own work again and calling it a check.
- Taking "holds" for true: it means the source says so.
- Hedging every sentence after a finding. Fix the one that was wrong.
