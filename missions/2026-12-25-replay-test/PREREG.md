---
id: replay-test-prereg
title: "Replay test: pre-registration"
status: active
tags: [benchmark, replay, memory, earlier-work, retrieval, validator, cross-family, prereg]
author: investigator
timestamp: 2026-12-25T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-25-replay-test
---

# Replay test: pre-registration

Registered 2026-12-25, **before the first graded run**. The arms, tasks, counts, measures, texts and rules below are
fixed; changing one after a graded run starts voids that part (say so, and start a new registration or a dated
addendum that precedes the runs it affects).

The operator asked for this test in their own turn ("yes, run the replay test with [the architect]'s additions"; the
operator used the architect's display name). The design is
the joint answer of the strategist and the architect of 2026-12-25 (its section 2, "The decisive experiment"), with:

- the architect's three additions: a labelled group answerable only from the corpus; the rules read per author with the
  operator's model deciding; blind pairs for the operator;
- two refinements from the architect's reading of the operator's 30-day retrospective: an unmentioned-folder condition,
  and arm 5 read on supported claims and errors caught as well as recall;
- three brief arms and five brief rules, which the operator approved ("add more arms if you see value in the tests").

All of these reached me before this registration and are part of it.

A **pilot** ran before this registration to prove the plumbing: two spare tasks (`pilot: true` in `cases/cases.json`),
one replicate, every arm, both authors, both judges. Its answers are not graded results and are not in `data/`. What it
changed is listed under "What the pilot changed".

## Question

Does **earlier work** make an agent more capable on follow-up questions that build on it? Every benchmark so far ran on
an empty store. Here the earlier work is handed to the host as plain files, with no Delphi code in any arm.

## Setting

- **No web.** Every arm answers from files only, with the host's file tools (`Read`, `Grep`, `Glob`).
- **The repository** is an export of this repository at commit `9196beb09` (`git archive`) **with `missions/`
  removed**: code, specs, docs, changelog, `context/`. This is all the cold arm has.
- **The earlier work** is one folder, `earlier-work/`, of 192 files (134 Markdown pages; the rest are the prompt and
  status files of Council records): everything under `missions/` at that commit except
  `missions/2026-10-23-foundational-design/tracker/` (about 1,200 slice state files, left out of every arm), plus the
  top-level Markdown reports of four research branches not yet merged (`origin/research/capability-benchmark`,
  `capability-benchmark-v2`, `chapter-exams`, `stage-a-findings`). It holds mission reports, plans, the decision
  register, Council and Panel records and verdicts, audits and experiment reports. The list is in
  `prompts/corpus-manifest.json`.
- **Not in the corpus:** the install's research records (`research/topics/`, untracked install data, some private),
  session summaries and operator memory. Nothing private is used, put in a prompt or committed. So this test is about
  earlier work on this repository, not about web research remembered.
- **Every answer cites.** The same closing text asks every arm for one `ANSWER` paragraph and at most 12 numbered
  `CLAIMS`, each with `[source: path#Lstart-Lend]` and a short exact quote (`prompts/contract.txt`).

## Arms

Every arm is the Claude Code CLI in print mode with no settings loaded (`--setting-sources ""
--disable-slash-commands --strict-mcp-config`), one role line appended to the host's system prompt
(`prompts/role.txt`), at most 60 turns. Arms differ only in the working directory and in what is added to the prompt
(`prompts/fixed-texts.txt`, `prompts/briefs.json`). Each working directory sits under its own unguessable parent, so
no arm can list another's files.

| arm | working directory | what the prompt says about earlier work | steps |
| :-- | :-- | :-- | :-- |
| `a1` cold | the repository | nothing | one answer |
| `a2` folder | the repository plus `earlier-work/` | one sentence: records of earlier work are in `earlier-work/` | one answer |
| `a2u` folder, not mentioned | as `a2` | nothing: the folder is there and the prompt is the cold prompt | one answer |
| `a3` padded folder | as `a2`, with 1,340 unrelated pages added inside `earlier-work/` (ten times its 134 pages) | as `a2` | one answer |
| `a4` oracle | the repository plus an `earlier-work/` holding **only** the task's oracle files (1 to 4) | names those files and says to read them first | one answer |
| `a5` folder + validator + one tooled cross-family read | as `a2` | as `a2` | the `a2` answer of the same task and replicate; the validator's flags and the reader's findings; then one revision by the author in a fork of the same session |
| `pA` oracle pointer brief | as `a2` | a block before the task, "Earlier work in this project:", listing up to 3 of the task's oracle files by path, each with one line; no passages. The task never names the folder | one answer |
| `pB` selected pointer brief | as `a2` | the same block, with up to 3 files picked by a plain deterministic match; nothing when no file clears the floor | one answer |
| `pC` pushed passages | as `a2` | a block before the task with the top 3 passages inline (path, line range, numbered lines) | one answer |

- **Padding (`a3`)**: unrelated public pages already on this machine: `.md` files of Rust crates and npm packages
  (1,000 bytes to 200 KB, deduplicated, none containing the word "delphi"), topped up with 195 system manual pages
  rendered to Markdown, each in its own subfolder of `earlier-work/` beside the mission folders, chosen by a fixed hash
  order. The pages are unrelated by design (the joint answer's wording), so this is the easy case for search. A library
  of near-duplicate or stale pages on the same topics would be harder, and this test does not measure that.
- **Validator (`a5`)**: the script of capability benchmark v2, unchanged in what it checks: the answer has the shape;
  each citation parses, the file exists and the first line is in it; the range is at most 30 lines; the quote is in the
  cited lines (3 lines either side); one call of `claude-haiku-5-5` with no tools returns `entailed`, `not_entailed` or
  `contradicted` for each claim against its cited lines. Each failure is one flag line.
- **Reader (`a5`)**: `gemini-helium-medium` through `agy` in plan mode (read-only) **with its file tools**, working
  directory the `a2` corpus, given the request and the draft. It is asked for P0/P1/P2 findings with file and line
  evidence: claims the cited lines do not support, a later record that corrects what the draft relies on, and facts in
  the earlier work that answer the request and are missing. It is told **not to ask the author to weaken, hedge or drop
  a claim its cited lines support**. This imitates one tooled cross-family read; it is not `ask_family` and carries no
  receipt. `agy` loads the corpus's own `AGENTS.md`, so the reader may open with a role header, which is removed.
- **Revision (`a5`)**: one message in a fork of the `a2` session with the flags and the findings, fenced as data: check
  each against the repository, fix what is right, add what the reviewer shows to be missing when the repository
  supports it, "keep every claim you can support and do not weaken or hedge it". The revision always runs, flags or
  not.
- **The one line in `pA` and `pB`** is the page's own title (front matter `title`, else its first heading), so the two
  briefs differ only in which files they name. `pA` names the oracle files that carry the most key-fact weight.
- **Selector (`pB`)**, no model call: the task prompt's words (lower case, three letters or more, a fixed stop list, a
  plural `s` removed) are matched against each page's path, title and front-matter keywords (`id`, `tags`). A page's
  score is the sum over matched words of `ln(1 + pages / pages holding the word)`. A page needs 2 matched words and a
  score of 6.0; the top 3 are named. Computed before any run, on the 32 graded tasks: a brief is shown on all 32 (the
  floor never empties one), and it names at least one oracle file on 8 of 16 group P tasks and 15 of 16 group C tasks.
- **Passages (`pC`)**, no model call: every page is cut into 30-line windows every 15 lines; windows are ranked by
  BM25 of the prompt's words against the window's text; the top 3 that do not overlap are pushed. On all 32 graded
  tasks at least one pushed passage comes from an oracle file.

## Authors

- **`claude-haiku-5-5`** on every task and every arm.
- **`claude-opus-5-5`**, the operator's own working model, on every task and every arm as well. The pilot showed a run
  takes under two minutes, so no subset is needed and none is chosen.
- The validator's small model, the reader and the judges are the same for both authors.

**Every rule is read per author, and the operator's model (`claude-opus-5-5`) decides.** A rule that reads differently
for Haiku is reported as a different product, not averaged in.

## Tasks and counts

`cases/cases.json`: **32 graded tasks**, 16 in group P and 16 in group C, each a follow-up question that builds on
earlier work, with a reference answer, 5 to 10 key facts (300 in all) and 1 to 4 oracle files. 13 are syntheses, 11
apply earlier findings to a nearby question, 8 are correction-shaped; 18 are marked strategy-like (they ask for a
judgement the operator would act on). No prompt names a file, folder or document title of the earlier work.

- **Group P, answerable cold in principle.** Every key fact has a pointer into `earlier-work/` **and** a pointer into
  the repository without it, each with verbatim strings a script confirmed are in those lines. A host without the
  earlier work can assemble the answer by reading enough of the repository.
- **Group C, answerable only from the earlier work, reported apart.** Measured results, what a Council ruled out, dead
  ends, dissent, corrections. Every key fact of weight 1 has one or two patterns a script confirmed match nothing in
  the repository without the earlier work. On this group cold against oracle is a tautology and proves nothing; **the
  key comparison is folder against oracle**.
- **Correction-shaped tasks** (8: 1 in P, 7 in C): the earlier work holds a statement and a later record that corrects
  or replaces it, and the question does not say so. They copy the shape of four follow-up questions in the operator's
  retrospective ("does a later correction beat the original?"). The judge also says whether the answer gives the
  corrected state, the superseded one as current, or neither.
- The cases were drafted by four helper agents of my own model family under my brief (`36 drafts`), each verified by
  script. I chose 32 before any graded run: 2 went to the pilot and 2 were set aside (one where the repository has moved
  on from what the earlier work says, one whose figures I could not confirm were the latest). I read eight key facts
  against their lines by hand. The helpers' doubts are recorded under "Known biases". They are **not
  operator-verified**.

**3 replicates** per task per arm (the CLI takes no seed): 32 x 3 x 9 arms = **864 answers per author, 1,728 in all**,
plus one validator run and one read for each of the 192 `a5` answers. Of these, the three brief arms are 576 answers
and the unmentioned folder 192. Units run replicate 1 for every task first, then 2, then 3, so a run stopped early is
whole replicates. Within a unit the order of the drafts rotates by a fixed rule.

**Group R (the operator's real follow-up questions) is not run now.** The operator's anonymised retrospective lists
real follow-up questions from their work install. Each needs work artifacts that stay on the work machine and an answer
key only the operator can give, so none is runnable on this corpus and none is built from that file. If the operator
supplies questions with keys and a corpus, they are added as a labelled group R by a dated addendum to this file
**before** they run, with the same arms, measures, texts and rules, read per author and reported apart from P and C.
No text of the retrospective is in this repository.

## Measures

Every text is scored after removing any role header line. Judges are of a third family (GPT through `codex exec`,
read-only, told not to browse) and are never told an arm or an author; identical answer texts are judged once.

1. **Claims, each against its own cited lines.** A script parses the claim list and resolves each citation in the
   arm's own working directory. Each claim is **source missing** (no readable source, file not there, first line past
   the end), **no source** (`[source: none]`, counted apart) or goes to the judge with its quote and the cited lines
   (3 lines either side, at most 80) and **nothing else: the judge is not shown the question** (the lesson of v2, whose
   `contradicted` class marked claims that contradicted the question). It returns **supported** or **unsupported**.
   - **M1, supported share** = supported / cited claims. **M2, bad cited claims** = unsupported + source missing, per
     answer.
2. **Key facts, against the reference.** A second judge call gets the request, the reference, the key facts and the
   answer, and returns `stated`, `wrong` or `absent` for each key fact, and on correction tasks `corrected`, `original`
   or `neither`.
   - **M3, key-fact recall** = weight of stated key facts / total weight. **This is the "recall" of every rule.**
   - **M4, wrong key facts** per answer.
   - **M5, corrected state given**: 1 if `corrected`, else 0, on correction tasks.
3. **M6, tokens to answer**: everything the author processed (input, cache write, cache read, output), plus for `a5`
   the validator's small-model tokens and the reader's tokens. A forked session reports usage cumulatively, so the
   `a5` revision already holds its draft's tokens and the draft is not added again. Also reported: tokens that are not
   cache reads, output tokens, seconds. Judge tokens are not counted. A brief's text is in the author's input.
4. **Reported, deciding nothing:** tool calls per run; tool calls that name `earlier-work/` and the share of answers
   that opened it; the share of the task's oracle files a run opened; **for the brief arms, the share of the brief's
   files the host opened**; claims citing `earlier-work/`; no-source claims.

## Kill rules

Copied verbatim from the joint answer, section 2:

> **Kill rules, registered first. "Not shown" is never read as "refuted": it means build nothing new on that lever.**
>
> | Result | Decision |
> | :-- | :-- |
> | Oracle does not beat cold (5 points of recall, or clearly fewer tokens at equal recall) | Prior work does not lift agents at this model generation. Delphi is a library for human readers plus deterministic checkers. Stop claiming agent capability; agent-side work stays frozen. |
> | Oracle beats cold, folder within 5 points of oracle | The content is the value. Ship the library as files. Retrieval, ranking and push stay frozen. |
> | Padded folder falls more than 5 points below the folder | Retrieval reopens, at the size where it fell. Test a pushed brief then. |
> | Arm 5 shows no recall gain over the folder | The read comes off research by default; the validator stays. |

### How each rule is read (mechanical)

Comparisons are paired by task and replicate. The statistic is the mean over tasks of the paired difference (second arm
minus first, averaged over a task's replicates), with a 95% interval from a bootstrap over tasks (10,000 resamples,
fixed seed). A difference is **shown** when its interval excludes 0. Each rule is read **per author and per group**.
`claude-opus-5-5` on group P decides rules 1 and 2; group C is reported apart.

1. **Oracle beats cold** (`a1` -> `a4`) when M3 rises by 5.0 points or more on the point estimate, **or** M3 differs by
   less than 5.0 points and the interval of the token difference (M6) lies wholly below 0 ("clearly fewer tokens at
   equal recall"). The report says beside it whether the recall gain is shown. When oracle does not beat cold, it says
   whether a 5-point gain is ruled out (interval wholly below +5) or merely not shown (interval reaches +5). Only the
   first is evidence against; the second means "build nothing new on that lever". On group C this rule is printed and
   labelled a tautology.
2. **Folder within 5 points of oracle** (`a4` -> `a2`) when the absolute M3 difference is under 5.0 on the point
   estimate; "shown" when the whole interval lies inside -5 to +5. `a2` (folder mentioned) is the folder of rules 2, 3
   and 4.
3. **Padded falls more than 5 points below the folder** (`a2` -> `a3`) when the M3 difference is below -5.0 on the
   point estimate; "shown" when the interval lies wholly below 0. When it does not fall, "a 5-point fall is ruled out"
   when the interval lies wholly above -5.
4. **Arm 5 shows a recall gain over the folder** (`a2` -> `a5`) when the M3 difference is shown above 0.
   **Second registered reading:** real use credits a read for catching errors, so `a5` is also read on M1 (supported
   share), M2 (bad cited claims), M4 (wrong key facts) and M5 (corrected state): which are shown better and which
   shown worse. If rule 4 fires on recall while `a5` is shown better on M1, M2, M4 or M5 and worse on none, the report
   says the rule's decision ("the read comes off") is contested by this reading and leaves it to the operator. This
   design does not separate the read from the validator inside `a5`; v2 did (`a2v` -> `a3`).

### Brief rules (the unmentioned folder and the three briefs)

In real use the host looked at earlier work mostly when the operator pointed at it. These rules use M3 with the same
5-point margin, per author and per group, with Opus deciding. "Mentioned" is `a2`, "unmentioned" is `a2u`.

1. **Unmentioned within 5 of mentioned** (`a2` -> `a2u` is above -5.0) -> no brief is needed. Rules 2 to 4 presuppose
   a fall; when there is none they are printed for the record and decide nothing.
2. **Unmentioned falls** (by 5.0 or more) **and `pA` recovers to within 5** (`a2` -> `pA` is above -5.0) -> pointers
   work.
3. **`pA` recovers and `pB` does not** (`a2` -> `pB` is -5.0 or below) -> the selector is the problem.
4. **`pA` does not recover** -> the host ignores briefs.
5. **`pC` below `pA`** (`pA` -> `pC` is below -5.0) -> pushed content is worse than pointers.

Each is given with its interval and with how often the host opened the files the brief named. The same comparisons on
M1, M2, M4 and M6 are printed and decide nothing.

**Headroom:** when `a1`'s mean M3 is 90% or more in a group for an author, the report says recall had no headroom there
and that rule 1 could not be passed on recall.

No correction for multiple comparisons. Two authors by two groups by nine rules is 36 readings; the report says how many
fired and reads a lone one with that in mind.

## Blind judgement pairs

`blind-pairs.md`: 10 pairs, cold (`a1`) against folder (`a2`), replicate 1, `claude-opus-5-5`, on the strategy-like
tasks (`strategy_like` in the cases file, fixed before any run), group P before C, by id. Order within a pair by a
fixed seed. Sources and quotes are removed so that a path cannot give the arm away. The operator marks which they would
act on; the key is in `data/blind-pairs-key.json`. **I do not judge them**, and they enter no rule.

## Exclusions

- A run is graded if it produced an answer. A failed call is retried once by the runner and once more by a rerun of the
  same command; after that it is excluded and listed, and its pairs drop out of the paired comparisons.
- A run that stops at the 60-turn limit is **no answer** and is kept: recall 0, no claims.
- An `a5` whose validator run or read failed is excluded. A read that comes back empty is asked for up to three times.
- A run whose tool calls name a path outside its working directory is flagged and counted; the rules are computed with
  these runs in, and again without them if there are any.
- A claim the judge returned no verdict for is `ungraded`, counted in the denominator of M1 and reported.
- No graded run is repeated or replaced; no case is added or dropped after the first graded run; I look at scores only
  after all runs of both authors end.
- **Audit (reported, changes no number):** I read a fixed random sample of 40 claim verdicts and every correction
  verdict of `original` (up to 30) against the corpus, and report my agreement with the judge.
- **If the work passes about 8 hours of wall time**, I report what is complete as whole replicates, say so, and the
  rules are read on those.

## Known biases, written down now

1. **The cold arm is this repository without `missions/`, not a model with nothing.** Specs and docs record many
   decisions, which is why group P exists. "Earlier work" here means the mission records, not the specs.
2. **Group P is defined by pointers, not by difficulty.** For 7 of the 16 P tasks every cold pointer is in one spec
   file, which a search can find quickly; cold may have little headroom there. The headroom clause covers it.
3. **The oracle is told where to look.** It is a ceiling on finding, not on reading: its recall can fall short of 100%
   through the answer shape (12 claims, six sentences) and the judge. In the pilot the oracle scored 33% on one task.
4. **Padding is unrelated and looks unrelated.**
5. **The folder name is a hint.** `earlier-work/` says what it is, so `a2u` is a kind unmentioned folder. A folder
   named by date or project code would be opened less.
6. **Cases and references are drafted by helpers of my own model family and chosen by me**, and a judge follows the
   reference. Key facts are a floor. Applied alike to every arm. Doubts the helpers raised and I kept: in three P
   tasks the earlier work and the present repository differ on a detail the facts avoid (a slice later folded into
   another, a count of writers, specs since approved), so a folder answer may add a stale detail that costs it nothing
   in recall; in three C tasks the repository states part of the outcome (a later adoption, resolved values), so cold
   is not at zero there; the two chapter-exam tasks share both oracle files.
7. **The validator checks nearly what M1 measures**, so M1 and M2 favour `a5` by construction. M3 and M4 are graded
   against a reference no checker sees.
8. **The contract helps every arm**, cold included: asking for a quote and a line range is a grounding technique.
9. **Recall and supported claims are stand-ins for judgement** (the architect's third dissent). The blind pairs are the
   only measure of "would act on", and they are the operator's to read.
10. **`pA` is an oracle too**, with a softer instruction than `a4` and the whole folder present. `pB`'s selector and
    `pC`'s ranking were written for this test and tuned on nothing; a better selector could do better.
11. **One repository, one night, two authors, one reader, one judge, 3 replicates.** The machine is shared and busy;
    timeouts fall on whichever arm is running. Errors are listed per arm.
12. **Tokens are dominated by cache reads**; the split is reported. The reader's count is what `agy` reports (total
    plus cache reads), which may not cover every turn of its tool loop.
13. **The runner is outside the repository** (job scratch folder, as instructed). Cases, prompts, answers, reads,
    flags, verdicts and scores are committed as data with local paths replaced.

## What the pilot changed

The pilot (2 tasks x 1 replicate x 9 arms x 2 authors, 36 answers, 427 claims, both judges) ran end to end. It changed
three things in the scripts and nothing in the tasks, measures or rules:

1. The reader's task now says to use only file reading, search and listing tools: one read came back empty because the
   reader reached for a shell, which headless mode refuses. An empty read is asked for again, up to three times.
2. The reader's token count now adds its cache reads, as for the author.
3. Brief rule 1 is read as "not 5 or more below", and rules 2 to 4 are marked as presupposing a fall, so that an
   unmentioned folder that scores above the mentioned one is not read as needing a brief.

It also settled the plan: a run takes 20 to 120 seconds, so Opus runs every task and every arm.

## Files

`cases/cases.json`, `prompts/` (role line, contract, fixed texts, briefs, corpus manifest), and after the run `data/`
(`runs.jsonl`, `claims.jsonl`, `scores.jsonl`, `analysis.txt`, `blind-pairs-key.json`), `blind-pairs.md` and
`REPORT.md`.
