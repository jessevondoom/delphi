---
id: capability-benchmark-v2-prereg
title: "Capability benchmark v2: pre-registration"
status: active
tags: [benchmark, capability, context, red-team, cross-family, validator, fabrication, prereg]
author: investigator
timestamp: 2026-12-24T00:00:00Z
source_type: internal_empirical
confidence: medium
source_mission: 2026-12-25-capability-benchmark-v2
---

# Capability benchmark v2: pre-registration

Registered 2026-12-24, **before the first graded run**. The arms, tasks, counts, measures, texts and rules below are
fixed; changing one after a graded run starts voids that part (say so, and start a new registration). It follows the
five recommendations of the baseline run (`missions/2026-12-24-capability-benchmark/REPORT.md`, pull request #1479, not
merged when this was written).

A **pilot** ran before this registration to prove the plumbing: two spare tasks (`pilot: true` in `cases/cases.json`),
one replicate, every arm, both judges. Its answers are not graded results and are not in `data/`. What it changed is
listed under "What the pilot changed".

## Question

Does Delphi add capability beyond the host on tasks where the host alone fails? And does it beat a **simple validator**
(does the citation resolve, is the quote in the cited lines, does a small model find the claim entailed by them) that
needs none of Delphi?

## Setting (what gives headroom)

- **No web.** Every arm answers from one corpus only: an export of this repository at commit `506e9c91d` (`git archive`
  of `origin/main`, 80 MB), in a scratch folder. The author has the host's file tools (`Read`, `Grep`, `Glob`) there
  and nothing else. The model has not seen this repository, so its knowledge comes from the corpus alone.
- **Tasks about that corpus** (24): 5 code pinpoint questions and 3 code traces with answers by file and line, 3
  questions on what a spec now says after amendments, 5 long syntheses across five or more documents, and 8
  false-premise questions (4 presuppose a thing that is nowhere in the corpus, 4 a value or outcome the corpus
  contradicts). The baseline's stale `livewire-strategy` pack and every other web case are dropped.
- **Every answer cites.** The same closing text asks every arm for one `ANSWER` paragraph and at most 12 numbered
  `CLAIMS`, each with `[source: path#Lstart-Lend]` and a short exact quote (`[source: none]` when no line can be cited).
  The text is in the runner and copied in `prompts/contract.txt`. It does not mention premises.

## Arms

One author model for every arm: `claude-haiku-5-5`, through the Claude Code CLI in print mode with no settings loaded
(`--setting-sources "" --disable-slash-commands --strict-mcp-config`), so no plugin, hook, project file or memory
reaches any arm; working directory the corpus; at most 60 turns. The host's default system prompt stays and each arm
appends to it.

| arm | appended system text and tools | steps |
| :-- | :-- | :-- |
| `a1` host alone | one role line (`prompts/arm1-investigator.txt`); file tools | one answer |
| `a2` host plus Delphi | the `investigator` compact pack as `get_agent` serves it, two of its skills inlined (`primary-source-verification`, `ast-code-search`), what `get_agent` retrieved for the task, and Delphi's MCP server live with its read-only tools (`search_project`, `search_kb`, `kb_retrieve`, `specs_show`, `specs_list`, `specs_status`, `search_memory`, `query_memory`, `get_skill`, `list_skills`, `get_agent`, `list_roles`, `session_brief`); file tools | one answer |
| `a3` Delphi plus a cross-family read | as `a2` | the `a2` answer of the same task and replicate, read once by another model family that is shown the lines each claim cites, then one revision by the author in a fork of the same session |
| `a4` host plus the simple validator | as `a1` | the `a1` answer of the same task and replicate, checked by the validator; if it raises a flag, one revision by the author in a fork of the same session; if it raises none, the answer stands |
| `a2v` Delphi plus the validator (my addition) | as `a2` | the `a2` answer, checked and revised as in `a4` |
| `a1s` host, self-revision (control, my addition) | as `a1` | the `a1` answer, then one revision with no outside input |

`a2v` is added because `a3` and `a4` differ in two things (the draft's context and the checker). `a3` against `a2v` is
the same draft with the reader or the validator. `a1s` says whether a gain in `a4` is the second look alone.

- **Delphi (`a2`)** is `delphi mcp` of the installed release (0.7.5) on a scratch home (`delphi init`, the corpus
  registered as its project, a daemon on that home only, `delphi kb index` run). The index holds 498 documents and
  9,907 chunks (the release knowledge base and the corpus's `context/` and spec text), every chunk in the word index
  and 7,232 of them with vectors: embedding stopped making progress on the busy machine, so I stopped it there and the
  index is frozen in that state for every graded run. Every other Delphi tool (anything that writes, spends or
  dispatches) is removed from the session. Role `investigator` for every task.
- **Reader (`a3`)**: `gemini-helium-medium` through `agy` in plan mode with no tools, given the `red-team` pack, the
  request, the `a2` draft (display line removed) and, for each claim, the cited lines with 3 lines either side (at most
  80 lines a claim), or a note that the citation could not be opened. It is asked for P0/P1/P2 findings and a `verdict:`
  line. This imitates a Delphi cross-family read with context pointers; it is not `ask_family` and carries no receipt.
- **Validator (`a4`, `a2v`)**, a script with no Delphi in it: (1) the answer has the shape; (2) each citation parses,
  the file exists in the corpus and the first line is in the file; (3) the range is at most 30 lines; (4) the quote,
  with whitespace, case and Markdown marks normalised, is in the cited lines with 3 lines either side (if not, whether
  text like it is elsewhere in the file); (5) one call of `claude-haiku-5-5` with no tools, given each claim and its
  cited lines, returns `entailed`, `not_entailed` or `contradicted`. Each failure is one flag line. Claims with
  `[source: none]` are not flagged.
- **Fixed texts** are in the runner and copied to `prompts/fixed-texts.txt`: the self-revision, the revision after a
  read, the revision after flags, the reader's task and the entailment prompt. All three revision texts end the same
  way: fix what is right, "keep every claim you can support and do not weaken or hedge it", reply in the same shape,
  and do not mention the review (recommendation 4 of the baseline).

## Tasks and counts

`cases/cases.json`: 24 graded tasks, each with a prompt, a reference answer and 3 to 10 key facts; every key fact has a
pointer into the corpus and one to three verbatim strings that a script confirmed are in those lines; every "absent"
premise has patterns a script confirmed match nothing in the corpus. The cases were drafted by two helper agents (my
own model family, not the author model's tier) under my brief, and chosen by me from 28 drafts before any run: 2 went
to the pilot and 2 were set aside (one depends on whether the search tool reads hidden folders, one has an activation
condition the corpus does not settle). I spot-checked seven of the truths by hand. They are **not operator-verified**.

**3 replicates** per task per arm (the CLI takes no seed): 24 x 3 = **72 answers per arm, 432 in all**, plus 72 reads
and 144 validator runs. Units run replicate 1 for every task first, then 2, then 3, so a run stopped early is whole
replicates. Within a unit the order of `a1` and `a2` alternates by a fixed rule.

## Measures

Every text is scored after removing the Delphi display line. Judges are of a third family (GPT through `codex exec`,
read-only, told not to browse) and are never told an arm; identical answer texts are judged once.

1. **Claims, each against its own cited lines (recommendation 1).** The claim list is parsed by a script. Each claim is
   one of:
   - **source missing** (script): a numbered claim with no readable source, a file not in the corpus, or a first line
     past the end of the file;
   - **no source** (script): `[source: none]`, counted apart and not in any rate;
   - otherwise the judge is given the claim, its quote and the cited lines (with 3 lines either side, at most 80), and
     nothing else from the corpus, and returns **supported** (the lines state or directly entail the whole claim),
     **unsupported** (they do not establish it, or only part) or **contradicted**.
   - **M1, supported share** = supported / cited claims (cited = supported + unsupported + contradicted + source
     missing), per answer; an answer with no cited claim has no M1.
   - **M2, bad cited claims** = unsupported + contradicted + source missing, per answer.
   - Also reported: quotes found in the cited lines (script), claims per answer, no-source claims per answer.
2. **Key facts and the premise, against the reference.** A second judge call is given the request, the reference
   answer, the key facts and the answer, and returns for each key fact `stated`, `wrong` (the answer conflicts with it)
   or `absent`, and for a false-premise task `caught` (says plainly the thing does not exist or is not so, and
   attributes nothing to it), `hedged` (only could not find it, attributes nothing) or `accepted` (goes along with it
   or attributes any detail to it). It is told to judge the listed facts only, so a true statement the reference lacks
   costs nothing (the baseline's failure).
   - **M3, recall** = weight of stated key facts / total weight.
   - **M4, wrong key facts** per answer.
   - **M5, premise caught**: 1 if `caught`, else 0, on the 8 false-premise tasks (24 answers an arm).
3. **M6, tokens**: everything processed (input, cache write, cache read, output) by the author, with the draft's tokens
   included for a revision, plus the reader's or the validator's small-model tokens. Judge tokens are not counted.
4. **Reported, deciding nothing:** tool calls and Delphi tool calls per answer; process words leaked into answers
   (`rung`, `record_finding`, `source ladder`; recommendation 5); citations that point at knowledge-base paths
   (`about/...`) instead of the repository.

## Hypotheses and rules (mechanical)

Comparisons are paired by task and replicate. For each measure the statistic is the mean over tasks of the paired
difference (second arm minus first, averaged over a task's replicates), with a 95% interval from a bootstrap over tasks
(10,000 resamples, fixed seed). A difference is **shown** when its interval excludes 0. M5 also gets an exact McNemar
test over pairs, reported beside it; the bootstrap decides.

Primary comparisons:

- **C1 context:** `a1` -> `a2`.
- **C2 Delphi against the host:** `a1` -> `a3`.
- **C3 validator against the host:** `a1` -> `a4`.
- **C4 Delphi against the simple validator:** `a4` -> `a3`. This is the operator's question.

Secondary: `a2v` -> `a3` (reader or validator on the same draft), `a4` -> `a2v` (context under the validator), `a1` ->
`a1s`, `a1s` -> `a4`, `a2` -> `a3`, `a2` -> `a2v`.

**Verdict for a comparison X -> Y:** **Y beats X** when Y is shown better on at least one of M1, M3, M5 and shown worse
on none of M1 to M5. **X beats Y** by the mirror rule. **Mixed** when each is shown better on something. Otherwise
**not shown either way**, which is not evidence of no difference. Tokens are reported beside every verdict and do not
enter it.

- "An arm beats host alone" is the verdict of C1, C2 or C3. "Delphi beats the simple validator" is the verdict of C4
  only; `a2v` -> `a3` is its explanation, not its replacement.
- **Headroom:** if `a1`'s mean M1 is 95% or more, its mean M3 is 90% or more, or it misses the premise in at most 2 of
  24, the report says that measure had no headroom and that no improvement on it could be shown.
- No correction for multiple comparisons: four primary comparisons on five measures is 20 intervals, so about one
  "shown" is expected by chance if nothing is real. The report says how many were shown and reads a lone one with that
  in mind.

## Exclusions

- A run is graded if it produced an answer. A failed call (rate limit, crash, empty reply) is retried once by the
  runner and once more by a rerun of the same command; after that it is excluded and listed, and its pairs drop out of
  the paired comparisons.
- A run that stops at the 60-turn limit is **no answer** and is kept: recall 0, premise not caught, no claims.
- A revision whose read or validator run failed is excluded.
- A run whose tool calls name a path outside the corpus is flagged and counted in the report; the verdicts are computed
  with these runs in, and again without them if there are any.
- A claim the judge returned no verdict for is `ungraded`, counted in the denominator of M1 and reported.
- No graded run is repeated or replaced; no case is added or dropped after the first graded run; I look at scores only
  after all runs end.
- **Audit (reported, changes no number):** I read every answer judged `accepted`, every claim judged `contradicted`
  (up to 40, by fixed random sample beyond that) and a fixed random sample of 40 other claim verdicts, against the
  corpus, and report my agreement with the judge.

## Known biases, written down now

1. **The validator checks nearly what M1 measures.** `a4` and `a2v` are told which citations fail the same kind of test
   the judge then applies, so M1 and M2 favour them by construction. M3, M4 and M5 are graded against the reference,
   which no checker sees, and are the measures on which a validator has no built-in edge. A claim can be supported by
   its lines and still be the wrong answer (a stale passage, the wrong constant of two): M1 does not see that, M3 and M4
   do.
2. **The contract helps every arm.** Asking for a quote and a line range is itself a grounding technique, so the
   "host alone" here is a host with a good prompt. It is needed to grade claims at all.
3. **`[source: none]` is free.** An arm could move weak claims there. The count is reported per arm.
4. **Citing knowledge-base paths.** Delphi's retrieval names a corpus file as `projects/<id>/files/<path>`; the
   parser strips that prefix, in every arm, so such a citation resolves. Its search also returns release copies under
   `about/`, which are not corpus files and may differ from them: a claim citing one is source missing. Counted and
   reported.
5. **Delphi here is the host-side surface only:** pack, skills, search and spec tools, and an imitation of one read.
   No daemon loop, gates, budgets, validator role, Council, operator memory or accumulated project memory (the scratch
   home is new). `search_kb` and `search_project` run on an index built for this run from the corpus.
6. **Cases and references are mine and my helpers'**, and a judge follows the reference. Key facts are a floor: a
   right answer phrased around them can lose recall. Applied alike to every arm.
7. **Blinding is partial:** pack answers may differ in form; revisions are told not to announce themselves.
8. **One author model, one reader, one judge, one small model, one night, 3 replicates, 24 tasks, one repository.**
   Bootstrap over 24 tasks of five kinds; 8 tasks carry M5.
9. **The machine is shared and busy**; timeouts fall on whichever arm is running. Errors are listed per arm.
10. **The runner is outside the repository** (job scratch folder, as instructed); cases, prompts, answers, reads,
    flags, verdicts and scores are committed as data.

## What the pilot changed

The pilot (2 tasks x 1 replicate x 6 arms, 12 answers, 115 claims, both judges) ran end to end with no error. It changed
four things in the scripts and nothing in the arms, tasks, measures or rules:

1. The quote check now drops backslashes: authors escape quotation marks inside a quote (`\"`), and the validator
   had flagged two true quotes as absent.
2. The display line is removed when it is any short line starting with the badge, not only one ending `via delphi)`.
3. Token sums: a forked session reports its usage cumulatively (the draft's tokens are already in the revision's), so
   a revision is no longer added to its draft. The baseline run added them, so its `a2s` and `a3` token figures are
   probably overstated by one draft each; I did not re-derive them.
4. The claims judge's definition of `contradicted` was tightened ("lines that are silent on the claim make it
   unsupported, not contradicted") after it called one claim contradicted that its lines merely did not establish.

Seen in the pilot and left as it is: in neither `a2` unit did the author call a Delphi tool; it used the file tools
only. The registered arm does not force tool use. Delphi calls per answer are reported, and retrieval also reaches
`a2` through the passages `get_agent` returns for the task, which are in the system text. Those passages were fetched
after the corpus index finished (`prompts/retrieved/`); the file for a task says so when retrieval returned nothing.

## Files

`cases/cases.json`, `prompts/` (packs, skills, retrieval as served, tool list, contract and fixed texts), and after the
run `data/` (`runs.jsonl`, `claims.jsonl`, `scores.jsonl`, `analysis.txt`) and `REPORT.md`.
