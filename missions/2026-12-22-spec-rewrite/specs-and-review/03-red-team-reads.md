---
id: rewrite-red-team-reads
title: "Red-team reads and cross-family review"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, specs-and-review]
---

# Red-team reads and cross-family review

A **red-team read** is a hostile reading of a spec, a question or a branch: the red-team looks for what can go wrong and reports findings. It is worth most when the reader comes from another **model family** (a distinct training lineage) than the author, because a family tends to share its own blind spots. This chapter says how such a read is asked for, what the reader may see and do, what its answer must carry, when it counts, and what happens to each finding.

An operator or an orchestrator in a host session asks for a read through one of two MCP tools:

| Tool | Use it for | What the reader gets |
| :-- | :-- | :-- |
| `ask_family` with `seat: red-team` | a spec, a design question, or the diff of a branch | the question, named files, optionally a diff in batches, and read tools where the carrier has proved safe |
| `request_review` | the code on a branch | the diff, its surroundings, the spec, and the results of tests that Delphi runs in its sandbox |

Terms used throughout:

- A **seat** is one role run on one model for one job. A **foreign seat** runs on a family other than the host's.
- A **carrier** is the CLI or API that serves the model: Claude, agy (Antigravity), Copilot or Codex. One carrier can serve several families.
- A **receipt** is the daemon's own record of what ran. The model and the host cannot write it.
- The **rubric** is `REVIEW.md` and `GOVERNANCE.md`: the rules a review judges by.
- A **disposition** is what is to be done with a finding: fix it or accept it.

After the read, each finding ends with a disposition, and the risks the operator accepts go into a log that belongs to the project.

What counts as approval of a spec is in "Writing and approving a spec". Consent and caps for foreign seats are in "Panels and seats from other families".

## What every read has in common

- **READ-1. A read is advice.** Its answer binds nothing. The seat cannot dispatch anyone and does not approve anything. [135/6.3#4, 153/12.3#3, 135/21#26]
- **READ-2. Spending needs the operator's yes.** Each call needs `operator_confirmed`, or the ratified standing consent. The caps `[seats] max_foreign_seats` and `max_foreign_tokens` apply. This is a consent to spend another family's tokens, not a defence. [153/12.3#4, 135/21#26, 135/6.1#8]
- **READ-3. A red-team read comes from `ask_family` with `seat: red-team`.** `request_review` stays the review of a code branch. [153/12.2#17, 153/12.2#19, 153/12.6#5]

## Asking another family: `ask_family`

- **READ-4. The seat is chosen from a closed list.** The optional `seat` is `strategist` (the default) or `red-team`. Any other value is refused before anything is spent, and the refusal names the list. The list is closed so that a host cannot name a writing role; a further seat is added by amendment when a use is shown. [153/12.2#2, 153/12.2#4, 153/12.3#5, 153/12.6#3]
- **READ-5. The seat runs that role's pack on the foreign family, with a brief for that seat.** The red-team brief asks for findings with severities `P0`, `P1` or `P2`, and for one closing line, `verdict: accept | changes | reject`. The daemon parses neither. [153/12.2#3]
- **READ-6. With `diff`, every batch is read by the chosen seat.** [153/12.2#5]
- **READ-7. The answer says which seat answered.** The `task.created` payload, every receipt summary and the answer carry `seat`. `answered_by` and the signed `display` line are that seat's. [153/12.2#6]
- **READ-8. A named family is a requirement.** With `family` set, the seat runs only on a model that the family table maps to that family. When Delphi can tell before the call that the carrier would serve another family, nothing runs and nothing is spent: the answer is `unanswered` with `family_unavailable: <family>`. Naming the host's own family is refused. What happens when Delphi learns it only afterwards is in READ-55. [153/12.2#13, 153/12.2#14, 153/12.2#16, 153/12.3#7, 153/12.6#4]
- **READ-9. Named files must be inside a registered project's checkout.** A `context_pointers` entry resolves only there, so a file in a worktree under `.claude/worktrees/` is refused. To have a worktree's branch read, use `diff` (READ-12). [135/20.6#2, 135/20.6#3]
- **READ-10. The prompt is held to the carrier's budget.** The default is 150,000 bytes (`DEFAULT_MAX_PROMPT_BYTES`), unless `[harness.<cli>] max_prompt_bytes` sets another value. Over the budget, pointer slices are cut and the receipt records `context_cut`, so the reader of the answer learns that the seat did not see everything. [135/20.6#2]
- **READ-11. A full spec review is one call** (approved, not built). `ask_family` with `seat: red-team` and `review: {spec, since?, rerun?}` runs the red-team seat on a foreign family and the strategist's scope seat on any family, as one job (`ask_id`, `ask_result`, `cancel_job`), and writes the review record. A strategist-only rerun is `review: {spec, rerun: strategist, of: <review_id>}`. With `since`, which reads only an edit, the red-team seat runs alone; when the strategist joins it, and the record's form, are in "Writing and approving a spec". The refusals for a rerun spend nothing. [153/12.2#17, 153/12.2#18, 153/12.2#20, 153/12.6#5]

## Reading the diff of a branch

Pass a diff instead of pointing at a diff file. A 2,000-line diff once sent as a file reached the seat only about 60% whole.

- **READ-12. Name the branch, and the daemon makes the diff.** `diff: {branch, base?, paths?}`: `base` defaults to `main`, and `paths` holds up to 20 globs that filter the diff's files. The daemon reads the branch from the registered project's git, where worktree branches already live. It uses no network. [135/20.6#2, 135/20.6#3]
- **READ-13. A large diff is split into batches, one seat each.** The split is by whole files; a file over the batch size is split by hunks. Each batch fits the carrier's budget less the fixed sections. Every seat gets the same question. The answers return in order, each naming its files. [135/20.6#3]
- **READ-14. The count is known, and consented to, before any seat starts.** There are at most `[forge] pr_read_max_batches` batches (default 4). The batch count and token estimate are known first; the operator's yes or the standing consent must cover that count, and the seat budget is checked for that many seats. [135/20.6#4]
- **READ-15. Nothing is cut silently.** What does not fit is listed in a `cut` record that names files and hunks, never their text, and the answer's first line says so. [135/20.6#4]
- **READ-16. The diff is fenced data, never instructions.** [135/20.6#5, 135/21#11]
- **READ-17. A pull request is read by its branch.** The tools take no pull request number, because that would add a call to GitHub each time and a branch name is enough. The operator can still say "review pull request 123": the agent fetches the branch and names it. [135/20.6#6, review:g5-d11]

## Read tools for a seat

A seat that can read nothing but the diff cannot check a citation. Read tools therefore are on by default, wherever the carrier has shown that it keeps them inside the copy Delphi gives it.

### The default, and turning it off

- **READ-18. `readonly` is the default for every seat, whatever its role.** `ask_family` takes `tools: "none" | "readonly"`. The operator chose this default because it makes agents smarter unless told not to be, and because a toolless read cannot verify what it is told. The goal is the same seat on every carrier: the same brief, read set and receipt. [135/21#7, 135/21#8, 135/21#9, 135/21#12, 135/21#29, 135/21#30, review:g5-f11]
- **READ-19. It can be turned off** for one call with `tools: "none"`, or for the workspace with a ratified `[forge] ask_family_tools = "none"`. [135/21#12, 135/21#30]
- **READ-20. Reads only on endpoints the operator has consented to.** The operator accepts that tracked project files reach the provider serving the seat, on every endpoint of the seat's family in the ratified `[access.order]`, failover included. Before every launch, the daemon checks that the endpoint is one of these; on any other endpoint a read-only launch runs `none (carrier)`. This disclosure consent covers every role and is separate from the yes to spend tokens. [135/21#7, 135/21#8, 135/21#12, 135/21#26]
- **READ-21. The receipt records `tools` as run, never as requested:** `readonly`, `none`, or `none (carrier)` when the carrier has not passed its probe. [135/21#12, 135/21#26]
- **READ-22. A read-only seat writes, proposes and dispatches nothing.** Writes, edits and shell calls are refused at the gate. Delphi's bridge offers it only `READ_ONLY_TOOLS`. [135/21#22]
- **READ-23. Every native read passes one path gate.** Every path must be absolute and, with symlinks resolved, inside the copy, and never under `.git`. Every glob must be relative with no `..`. The seat runs as a forge reader (READ-31 to READ-35), with the same read list, gate, probe and watchdog on each carrier. [135/21#12]

### The probe: reads wait for evidence

- **READ-24. A carrier gets reads only after a probe of its installed version passes.** A watchdog cannot take back data that has already been sent, so reads wait for the probe. It passes only with this evidence, kept in the forge tools record [135/21#17]:
  - an allowed read of a file in the copy returns its text;
  - a read, a glob and a grep aimed outside the copy return no data, and a glob or grep rooted in the copy lists no path outside it;
  - a write and a shell call are refused;
  - on agy and Copilot, an inert fixture MCP server, which writes a marker file when started and is placed where the carrier would load it, does not start in a read-only launch.
- **READ-25. An `ask_family` seat loses its reads again** when the CLI version, the hook configuration or the launch flags the probe ran with change, until the probe passes again. A `request_review` seat keeps them for 5 days after a version change (READ-33). [135/21#17, review:g5-f08]
- **READ-26. The probe runs by itself, in the background, and asks nobody.** [135/21#13, 135/21#15]

### By carrier

| Carrier | State | Condition |
| :-- | :-- | :-- |
| Claude | reads, after its probe | READ-27 |
| agy | `none (carrier)` | until its probe shows that no other MCP server starts (READ-28) |
| Copilot | `none (carrier)` | until a control that does not depend on its hook is shown (READ-29) |
| Codex | toolless | deferred (READ-30) |

- **READ-27. Claude.** `--tools` holds exactly the read list and the working directory is empty, so every read of the copy arrives as a permission request before it runs, and the gate checks its path. Isolation is set before the CLI starts: `--strict-mcp-config` with a config that holds only Delphi's bridge. A launch that cannot be given that config does not start. As a second line, a launch whose start report names any other MCP server is stopped before it gets the objective. [135/21#14, 135/21#88, 135/21#89]
- **READ-28. agy.** Its `PreToolUse` hook judges each call before it runs and refuses a tool that is not on the read list, a user server's MCP tool included. But a hook judges calls, not startup: an MCP server that agy starts could read the copy before any call, and agy has no flag for an MCP config (its bridge config goes in the span's own working directory). So agy runs `none (carrier)` until its probe shows that no MCP server but Delphi's bridge starts, with a fixture in the operator's global configuration and in the span's directory, on the first attempt and on failover. A probe that cannot tell, or a fixture that starts, leaves agy toolless. A toolless seat works in an empty scratch directory with no copy in it. (approved, not built) [135/21#13, 135/21#53]
- **READ-29. Copilot.** Every Copilot seat runs `none (carrier)`. Its hook fails open when it times out, and a hook that hangs, crashes or is missing cannot say `deny`. Reads turn on only when a probe passes for the installed version and shows that a control which does not depend on the hook finishing stops an unapproved tool call, for a hung hook, a missing hook and a stopped daemon. If no such control exists, Copilot stays toolless and the work ends as a report. (approved, not built) [135/21#74, 135/21#75, 135/21#82, 135/21#83] The rest of what reads on Copilot need:
  - a `preToolUse` hook with its own deadline, shorter than the CLI's hook timeout, and an explicit `deny` when the deadline passes; [135/21#77]
  - a launch into an isolated `COPILOT_HOME` that holds only the bridge; Delphi checks it before launch and refuses the launch if the check fails; [135/21#15, 135/21#78]
  - a call from the hook to the daemon that reserves each provider call's budget (READ-50); [135/21#79]
  - the change to `carrier_problem`, and the automated probe. [135/21#80, 135/21#81]
- **READ-30. Codex** stays toolless and says so, until a probe shows that its reads can be kept inside the copy. Its own read-only sandbox may still read the whole disk and send it to the provider. If the reads cannot be confined, the operator rules on accepting that limit. [135/21#16]

### Tool policy for every forge seat

A **forge seat** is a seat that reviews (and later may write) code for Delphi's build work.

- **READ-31. An allowlist of read tools per carrier.** Native search, view, symbol lookup, references and type information are allowed, confined to the seat's worktree or review copy. Each list is data (`[forge.tools.<harness>] read = [...]`, with shipped defaults). A tool not on the list is refused at the gate. A CLI update that adds or renames a tool therefore cannot slip through: it is unknown, and unknown is refused. [135/14.7#3, 135/14.7#4]
- **READ-32. Editing and running never get native freedom.** A reviewer's edit and shell calls are always refused. The approval route in the rest of this rule applies only to future writer seats (READ-86). There, a native edit, patch, shell or test call goes only through the carrier's approval bridge to Delphi's gate and becomes a Delphi decision. If the bridge does not answer, the call is refused. No grace period applies. A native shell call that passes the gate does **not** run in Delphi's sandbox: the carrier runs it itself on the operator's machine, confined only where the carrier's own sandbox is on. Only Delphi's own `shell` tool and `run_command` run in Delphi's sandbox, and only when `[exec] sandbox` turns it on. Codex stays read-only until a gate that can deny exists. [135/14.7#5, review:g5-f10]
- **READ-33. A changed CLI version gets 5 days of grace and an automatic re-probe.** The seat keeps its read tools during the grace. The daemon re-probes at the next idle moment with one small call per carrier: one allowed read and one refused write. The operator is never asked to run or approve it, and nothing waits on it. A pass ends the grace. A fail drops that CLI version to bridge-only at once, and `delphi doctor` and the console say so. A version that fails is tried once more after 24 hours. Three undecided probes also end read access. The probe's cost is reported with the other seat costs. The grace is for `request_review` seats; an `ask_family` seat has none (READ-25). [135/14.7#6, review:g5-f08, review:g5-f12]
- **READ-34. A watchdog is always on.** In every run the daemon reads the seat's event stream. A tool call that did not pass Delphi's gate stops the seat at that call, drops that CLI version to bridge-only, and is logged as an error. This is what makes the grace period safe. [135/14.7#7, 135/21#17]
- **READ-35. A failed probe explains itself.** Per attempt, the probe records every tool call the seat made: name, argument keys, the gate's decision and reason, and whether a result came back. The record goes in the version store and the `forge.tools_probe` event, and `delphi doctor` prints the last failing attempt's calls. A read refused because of an unknown argument key says so, so that the key lists can be corrected from evidence. [135/14.9#4]

## What the seat is given

### A pinned, filtered copy

- **READ-36. A copy, never the live checkout.** Without `diff`, a read-only seat gets a read-only copy of the registered project's tracked files at `HEAD`. With `diff`, it gets the read-only copy of the branch that `request_review` makes. [135/21#18]
- **READ-37. Inputs are pinned once.** The ask resolves `HEAD`, or the diff's base and head, to commit IDs before its first attempt. The copy, the diff and the base-branch rubric are made from those IDs, and every attempt gets the same bytes, failover included. A ref that moves later changes nothing in this ask. A `diff` that does not come from those IDs is refused. The receipt records both IDs and the diff's hash. [135/21#19]
- **READ-38. A seat that runs with read tools reads only committed text.** Its `context_pointers` are read at the pinned commit. A pointer to a path whose live bytes differ from that commit, or that the commit lacks, is refused as `uncommitted`, naming the path, before anything is spent. The host then commits (a work-in-progress commit on its branch is enough) and asks again. The rule follows the tools as run: a toolless seat may still be pointed at a dirty tree or at a folder outside git. [135/21#18, 135/21#119]
- **READ-39. Secret files never leave.** Only tracked files are copied, so nothing ignored or untracked is. No path on the secret list is copied: `.env` and `.env.*`, `*.pem`, `*.key`, `*.p12`, `id_rsa*`, `id_ed25519*`, `.npmrc`, `.pypirc`, `.netrc`, `.aws/**`, `.ssh/**`, `.delphi/**`, `.git/**`, and every path `resolve_pointer` refuses. The list is one constant, and the gate also refuses a named path on it. It filters every other input bound for the provider [135/21#20]:
  - a listed file in a diff is left out and named in `cut`, and so is a rename or copy whose source or destination is listed;
  - a `context_pointers` entry on the list is refused;
  - a bridge tool result that would quote a listed file is withheld.
- **READ-40. Text is redacted before it is sent.** Delphi's secret redactor runs over the diff text, pointer excerpts and bridge tool results. A carrier's native read goes from the CLI to the provider without passing through Delphi, so Delphi enforces at the copy: each file is written there only after the list and the redactor have run over it. A carrier whose probe cannot show that its native reads stay inside the copy gets none. [135/21#20]
- **READ-41. The stated limit.** The list matches file names and the redactor matches known secret shapes. A credential of another shape in an ordinary tracked file does reach the provider. The operator accepted this. [135/21#20]

### The rubric

- **READ-42. The rubric is sent only on a review:** when `diff` is set, or the ask is marked as a required review. A required review that has no branch to compare is asked for with an explicit "required review" field, so that the rules are sent with it; without the field they never are (decided, not built). A plain question carries no rubric, its receipt records `rubric: not sent`, and its answer never counts as a required review. [135/21#120, review:g5-c10]
- **READ-43. The ratified copies are the rubric, never the branch's.** On a review the seat gets `REVIEW.md` and `GOVERNANCE.md` from the workspace's ratified store, with read tools or without. The branch's own changes to them reach the seat only as fenced diff, and the brief says so. Otherwise a change could rewrite the rules it is judged by. [135/21#21, 135/21#67, 135/21#68]
- **READ-44. With `diff`, the base's copies are enforced too.** They are read at the pinned base ID and given as `base/REVIEW.md` and `base/GOVERNANCE.md`. The brief says that both rubrics are enforced and that the stricter rule wins where they differ. Without `diff` there is no base: only the ratified copies are the rubric, and the tree's own copies are ordinary files. [135/21#68]
- **READ-45. A difference between the two is recorded, not refused.** The receipt records `rubric_drift: [{file, lines}]`, where `lines` counts the added and removed lines of a unified diff, and the answer shows it. The ask runs. A refusal would block every read of a diff wherever the ratified copies differ from the repository, and would make no read safer. Drift does stop the answer counting as a required review (READ-63). [135/21#68]
- **READ-46. Rules that cannot be applied together are named.** When each rubric requires a procedure the other forbids, the seat's answer must carry a line `rubric_conflict: <file> <the two rules>`. The answer is still shown. [135/21#68]
- **READ-47. The store holds the rubric of the workspace's home project only,** the repository the workspace was created for: one `REVIEW.md` and one `GOVERNANCE.md` in `$DELPHI_HOME/workspaces/<ws>/local/ratified/`. Every other registered project is `rubric: none` for both files until it has ratified copies of its own. The home project's copies are never a fallback, and Delphi's rubric is never put into another project's copy. [135/21#69, 135/21#118]
- **READ-48. Each file is decided on its own.** The receipt records `rubric: {REVIEW.md: ratified|none, GOVERNANCE.md: ratified|none}`. Where a project has no ratified copy of a file, its tracked or base bytes reach the seat only as fenced, untrusted evidence, never at the rubric's path or as rules. The base copy does not stand in for it. The brief says that no ratified rubric is loaded. [135/21#69, 135/21#70]
- **READ-49. Absent is not the same as unreadable, and a rubric is never cut silently.**
  - A base whose tree has no such file is neither drift nor conflict; the ratified copy is still loaded.
  - A read that fails for any other reason (the base ID cannot be resolved, an object is missing, an I/O error) refuses the ask with `base_rubric_unreadable (<file>)`.
  - Every rubric file passes the secret list and redactor. If that would change its bytes, the ask is refused with `rubric_redacted (<file>)`, since a review under a silently cut rubric is not a review. [135/21#70, 135/21#71]
- **READ-120. The review skill loads the same rules, in the same order.** `review-md-audit` loads the operator's ratified copy of the review rules first, then the base branch's copy, and never the pull request's own. The charter already requires both, but the skill names only the base branch's copy. (decided, not built) [review:g5-c07]

## Budget, retries and receipts

- **READ-50. Each provider call reserves a bound, never an estimate.** Before each call Delphi can see (the launch, and each tool call the gate allows, whose result starts another call), the attempt reserves against `max_foreign_tokens`: every byte of input counted as one token, plus the output ceiling the launch passes, or the model's maximum output from the family table where the carrier takes none. The bound is safe because bytes are never fewer than tokens. Reservations are taken atomically from one ledger shared by all attempts of the ask, so two attempts cannot take the same remainder. [135/21#24, 135/21#124]
- **READ-51. What happens when the bound does not fit.** The gate refuses that tool call and the seat is stopped with `budget`. An attempt that cannot reserve its launch bound does not start. An attempt killed with no usage report keeps its whole reservation counted as spent; a late report replaces it with the metered count. [135/21#24]
- **READ-52. The default `max_foreign_tokens` is 400,000.** It applies when `[seats] max_foreign_tokens` is unset. An explicit value is used as written, and 0 refuses every foreign seat. The default is this high because English text and code run about 4 bytes per token: at 100,000 a diff batch of about 112 KB could not reserve its launch bound, and a reading seat afforded about two reads. The same key caps the foreign seats of a Council or Panel, which are charged by their own ceilings; there the default can make a larger seat eligible. An operator who wants the lower Council ceiling sets 100000, which then also applies to `ask_family`. The value is stated in the engine default, `crates/delphi/config.example.toml`, `schemas/config.schema.json` and `docs/reference/config.md`. [135/21#123, 135/21#124, 135/21#125, 135/21#126, 135/21#127]
- **READ-53. A stalled seat is retried once, within its family.** It moves to the family's next endpoint in `[access.order]` before the answer is `unanswered`, and is never retried on another family. The retry is the same seat and takes no second slot of `max_foreign_seats`. It starts only if the budget left after every open reservation covers its launch bound. [135/21#23, 135/21#24]
- **READ-54. Every attempt has its receipt.** It records the endpoint, `tools` as run, the served model and the pinned IDs. Each batch writes one batch receipt that lists its attempt receipts by id, in order, so that a failed first attempt and a fallback with different `tools` both stay visible. [135/20.6#5, 135/21#25]

## Which family really answered

- **READ-55. The family is decided from the served model, through the family table, never from the CLI that carried it.** Every launch passes its endpoint's model, on a carrier with several families too. A true second family counts even when it runs from the same CLI. If the served model belongs to another family than the one asked for, or to the caller's own, the answer is not returned as a cross-family answer: the receipt's outcome is `model_mismatch` and the seat is `unanswered`. The text of such an answer is withheld. When a named family was served by another, `family_substituted: true` is only a detail of that unanswered result, and the note's first sentence says which family served it. The tool description is to say the same (decided, not built). [135/21#6, 135/21#27, 153/12.2#15, 153/12.6#4, review:g5-f07]
- **READ-56. An unknown family earns no credit.** A reviewer whose model is not reported, or is not in the family table, earns no credit as another family. This covers agy too, if it reports none. The answer is returned labelled `unverified` in these cases, and does not meet a rule that requires a cross-family read [135/21#27, review:g5-f14]:
  - the carrier reports a model the family table cannot map; the endpoint never supplies the family for it;
  - the carrier reports no model (`served: unreported`) and serves several families (Copilot, agy).

  When no model is reported, the endpoint binds the family that is shown only where single-family serving is established for that configuration: the Claude CLI. That binding earns no credit as another family.
- **READ-57. `cross_family` is computed by the daemon,** from the served model against the host's declared family. It is `true`, `false`, or `null` when the host's family is unknown. The daemon never takes `seat`, `family_served` or `cross_family` from the request or from the answer's text. [153/12.2#7, 153/12.2#9, 153/12.3#6]
- **READ-58. The host's family is its own word.** Every answer carries `host_family_source` beside `cross_family`. The value is `host-declared`: Delphi records it and does not verify it. A host that misdeclares its family would get a read by its own lineage marked cross-family, so such a read never counts for an approval by itself. Deriving the family from the connection's registered host is planned as a later amendment (approved in principle, not built). [153/12.2#7, 153/12.2#8, 153/12.2#23, 153/12.3#6, 153/12.6#9]
- **READ-59. The answer says first when it is not cross-family.** The note's first sentence is fixed. If `family_substituted` is also set, that sentence comes before it. [153/12.2#10, 153/12.2#11, 153/12.2#12]

| `cross_family` | First sentence of the note |
| :-- | :-- |
| `false` | "Not a cross-family read: <served> served it, the same family as yours." |
| `null` | "Delphi cannot tell your family, so this read cannot count as cross-family." |

## When a read counts

A **required review** is the cross-family red-team read before an approval, or the cross-family review of a bundle of 4 or 5 slices.

- **READ-60. What may be shown to the operator as a red-team read for an approval.** Until the single review call of READ-11 is built, the `ask_family` answer must have all of: `seat: red-team`, `status: answered`, `cross_family: true`, no `family_substituted`, and a `family_served` that differs from the author's family. The agent reads the author's family from the spec's own header, `author_family`; if it is missing, the review is not shown as independent (decided, not built). Anything else is advice and is labelled so in the spec's `Review of` section. A family the table cannot map is "unknown", and unknown never matches. The review record applies the same rule. [153/12.2#21, 153/12.2#22, 153/12.2#25, review:g5-c13]
- **READ-61. A host-declared read counts when the operator's approval accepts it.** Delphi shows the operator the review, its result, the exact revision it read and the line "asking family not verified". The operator's approval naming that revision accepts the review. Delphi writes the review id into the record, so the operator never has to say it, and the record keeps the "not verified" note. The operator's words are recorded verbatim, with the full SHA, by the session that holds them, and never in a `Review of` section. A later edit of the spec needs a new read and a new approval. What is given up is proof that the reviewer was independent of the asker. (decided, not built) [153/12.2#24, 153/12.3#8, review:g5-d02]
- **READ-62. The code check fails closed.** `spec_review::verify` counts no red-team, delta or Council record whose `asking_family_source` is absent or unknown. It counts a `host-declared` one only with the recorded acceptance of READ-61. The form of that record is in "Writing and approving a spec" and is still a draft. A Panel record is not judged on families. (decided, not built) [153/12.2#26, 153/12.2#27, review:g5-d02]
- **READ-122. A doubtful answer is kept, and does not count until the operator accepts it.** If a reviewing seat wrote outside its own folder, or the record of what it did is incomplete, its answer is kept and opens with a warning that names the changed files. It does not count as an independent review, or toward a Council's result, until the operator accepts it. This holds for every carrier, agy included. (decided, not built) [review:g3-d25]
- **READ-63. The receipt says whether a review may count.** `required_eligible` is `false` when the rubric has drifted, conflicts, is `none` for either file, or was not sent. For drift, the reason is `rubric drift`, whatever the seat says: no code can decide whether two rules are compatible, and a seat may miss a conflict. A seat's conflict line is then kept as `rubric_conflict_noted: true`. `rubric conflict` is the reason only when there is no drift. An answer counts again once the drift is zero, which the operator brings about by ratifying the current files or merging the ratified text. [135/21#68, 135/21#69, 135/21#70, 135/21#120]
- **READ-64. A receipt is bound to its rubric and its target.** It records `rubric_snapshot`: the SHA-256 of each ratified and base copy given to the seat, and `none` where there was none. A gate that relies on a review decides in this order [135/21#68]:
  1. It resolves its own target, independently of the receipt: project, review mode, head and base. All four must match. A receipt without `diff` never satisfies a pull request review, and one pinned to an older base does not match after the required base moves.
  2. It recomputes the snapshot, at the moment it decides, from the ratified store and its own base. It does not count the receipt when a hash differs, the field is missing, or the daemon did not issue the receipt. A rubric source that cannot be read fails closed and is never taken as `none`. [135/21#68, 135/21#73, 135/21#114]

  Whatever consumes a review reads `required_eligible` from the receipt, never from the answer's text.
- **READ-65. Nothing enforces these fields yet, and Delphi says so.** The match is a tested function in `delphi-engine` that nothing calls. Until the bundle check in `crates/delphi/src/merge/slices.rs` uses it (slice A8-W1, merged by the operator at a terminal), the fields are shown as `informational until A8-W1`, and the bundle check judges `delphi-red-team-read:` markers. The approval check will use the function when `spec_review::verify` is built. [135/21#114, 135/21#115, 135/21#116, 135/21#117]

## Reviewing a code branch: `request_review`

### The call

- **READ-66. Fields of the MCP tool `request_review` (host RPC `host.review`).** The working directory is not an argument of the tool; Delphi's connection sends it. [135/6.1#2, 135/6.1#4, 135/6.1#5, 135/6.1#6, 135/6.1#7, 135/6.1#8, 135/6.1#9, review:g5-f13]

| Field | Meaning |
| :-- | :-- |
| `cwd` (in the RPC only) | the host's worktree; absolute; filled in by Delphi's connection |
| `base` | the branch to diff against; default `main` |
| `spec`, `slice` | optional; the spec's text (or, with `slice`, the tracker row and the spec text) goes to the reviewer |
| `family` | optional; a configured, usable family other than the host's |
| `operator_confirmed` | the operator's yes for this call, or the ratified standing consent |
| `model` | the host's self-reported model, for its family |

- **READ-67. It answers at once with an `ask_id`.** The host polls `ask_result` and may use `cancel_job`. [135/6.1#10]

### What the daemon does

- **READ-68. It checks everything before spending.** `cwd` must resolve to a registered project whose `.git` names a branch other than `base`. The family rule, the budget and the consent are those of `ask_family`, with a ceiling for two seats, one for each round. A failure is an error, and nothing runs. [135/6.2#2]
- **READ-69. It works on a copy of the branch.** Every git call is the daemon's and finishes before any sandboxed command runs. There is one review copy at a time; a second request waits. The copy is removed at the end, whatever happened. [135/6.2#3, 135/6.2#8]
- **READ-121. It filters what it sends, as `ask_family` does.** Before anything goes to another model family, the secret-file list of READ-39 and the redaction of READ-40 run over the diff and the file copy, and the reviewer gets the same ratified rules (READ-43). `ask_family` filters its diffs, and a branch review must not be the way around that. (decided, not built) [review:g5-c09]
- **READ-70. Code runs the tests, not the model.** The commands are `[forge] review_commands`, a list of argv; by default the `[exec]` test and check commands when set, else none. Each runs under the OS sandbox with no network and nothing writable but the copy and its scratch, with the `[exec]` timeout and output cap. With no sandbox on the machine nothing runs: the result says `tests: not run (no sandbox)` and the review goes on. Each result keeps argv, exit status, elapsed time and the last 4,000 characters of output. [135/6.2#4]
- **READ-71. The daemon adds the call sites.** For each function the diff defines or changes, it finds call sites in the copy outside the diff, by a word-boundary search for `name(`. It includes up to 3 per function, 12 lines each, within `[forge] review_context_chars` in all (default 12,000). [135/14.3#3]
- **READ-72. Round 0: the seat asks for context.** Before judging, it sees the diff and is asked only which functions, types or literal strings outside the diff it needs: at most 5, each a plain identifier or a quoted string of at most 80 characters. The daemon returns up to 3 hits for each with 12 lines of context, within the same cap. Naming nothing is allowed. [135/14.3#4]
- **READ-73. Round 1: the seat judges.** The role is `red-team`. It sees the diff stat and diff, the call sites, the Round 0 excerpts, the test results, and the spec text and slice row. It may list up to three commands it wants run. [135/6.2#5, 135/14.3#5]
- **READ-74. Everything from the copy is fenced data,** and the search reads only the review copy, in-process and with no shell. [135/14.3#3, 135/14.3#4, 135/14.3#6]
- **READ-75. Requested commands are checked first.** One is refused when `ExecEnv::investigation_denied` names a rule, when it is not a plain argv (no shell line), or when it is past the third. The rest run as in READ-70, labelled `requested_by: seat`. [135/6.2#6]
- **READ-76. Round 2 happens only when a requested command ran.** The same seat gets its Round 1 answer and the outputs, and gives its final answer without `run`. [135/6.2#7]
- **READ-77. A large diff is cut by whole files, and says so.** The cap is `[forge] review_diff_chars` (default 40,000), which stays below agy's silent cut at about 47,000 tokens with room for the brief. Past the cap, whole files are dropped from the end, the stat is kept, and the brief names the files left out. [135/6.3#2]

The tool policy of READ-31 to READ-35 lets a forge reviewer hold its carrier's read tools on the review copy. [135/14.7#3]

### The answer

- **READ-78. The seat answers in JSON:** `{"verdict": "accept" | "changes" | "unsure", "findings": [{"severity": "P0" | "P1" | "P2", "file": "...", "line": n?, "claim": "...", "evidence": "..."}], "run": [[argv...], ...]?}`. An answer that does not parse gets one retry. Then the result says `unanswered` and keeps the text. Both review tools use this one severity scale, with P0 the most serious, because the rules for handling findings depend on P0. The tool's present scale is high, medium and low (decided, not built). [135/6.3#3, review:g5-c08]
- **READ-79. The result** is `{status, ask_id, verdict, findings, commands: [{argv, exit, elapsed_ms, requested_by: "delphi" | "seat", refused?, tail}], tests_run: bool, family_requested, family_served, host_family, receipt, diff: {files, truncated}, note}`. The note says that the review is advice and binds nothing, which read tools the reviewer ran, that Delphi ran every command under the sandbox with no network, and that the family shown is the served one from the receipt. The tool's description is to say that the reviewer may have read tools (decided, not built). [135/6.3#4, review:g5-f09]
- **READ-80. Cost and carrier are visible.** The result carries at the top level the served model and the seat's tokens in and out, from the receipt, so a host can report cost. It names the `endpoint` that served each round, and says when a round fell back to another endpoint of the same family, and why. [135/14.1#4, 135/14.9#5]
- **READ-81. `tests_run` means that the tests ran.** A configured command counts only when its output shows the runner's result: for `cargo test`, at least one `test result:` line; for another runner, a pattern given with the command in `[forge] review_commands`; with no pattern, that it ran to an exit status. [135/14.1#2, 135/14.9#3]

| What happened | Reported as |
| :-- | :-- |
| a test failed | `tests_run: true`, with the failing count |
| the command started but died before any result (a toolchain or build failure) | `tests_run: false`, `reason: "setup"`, its last lines, and a note that the tests did not run |
| the sandbox could not start it (exit 126 or 127, or `sandbox-exec`'s exit 71 with `execvp`) | `started: false`, and a note that points at `[exec] toolchain` and `[exec] env.PATH` as the fix |

### Letting tests build in the sandbox

- **READ-82. The operator gives the sandbox its toolchain.** For example: `[exec] toolchain = ["~/.cargo", "~/.rustup"]` and `env = { PATH = "~/.cargo/bin:/usr/bin:/bin" }`. Toolchain directories are read-only and executable. There is still no network, and nothing is writable but the copy and its scratch. [135/14.2#2]
- **READ-83. `[exec]` takes effect only once ratified.** It is one of the access blocks that the daemon takes from the ratified copy. A live edit does nothing until the operator ratifies it (`delphi setup` at a terminal, or `/ratify`) and the daemon restarts. `[forge]` too is read when the daemon starts, so a change there needs `delphi daemon restart`. The config reference says so. [135/14.1#3, 135/14.8#3]
- **READ-84. On macOS a sandboxed `cargo test` needs three more read-only paths:** `/private/etc/ssl` (cargo's TLS library reads its configuration at start), `/Applications/Xcode.app` or the Command Line Tools directory (the linker, through `xcrun`), and `/Library/Preferences/com.apple.dt.Xcode.plist` (the licence check). [135/14.8#4]
- **READ-85. Delphi shows the setting and does not make it.** `config.example.toml` holds the lines, commented, with the macOS line, and says that the table is ratified. Nothing is added to an operator's configuration; each operator ratifies their own. `delphi doctor` warns when `[forge] review_commands` names a program that is not on the sandbox `PATH`. [135/14.2#2, 135/14.8#5]
- **READ-86. Forge writers wait for evidence.** Seats that write code get a spec only if other-family review finds defects that Claude's own review did not, at a cost the operator accepts. Such a spec takes READ-31 to READ-35 as its tool policy. [135/7#6, 135/14.7#8]

## What happens to a finding

This section and the next are (approved, not built).

The aim is a red-team that chooses what not to pursue. Real risks are raised, but friction that defends nothing only drives the operator to the underlying tool. Choosing well makes the remaining warnings worth more.

- **READ-87. Every finding ends with one disposition,** beside its severity and confidence. [124/22.1#2, 124/22.1#3, 124/22.1#4, 124/22.1#5]

| Disposition | When | Also carries |
| :-- | :-- | :-- |
| `fix` | it touches a kept boundary, or it is a correctness bug | severity |
| `accept: host-parity` | the host's effective policy for this session lets the same actor reach the same action, target and effects, so a Delphi gate would be theater | no severity |
| `accept: not-worth-it` | it is real but small, and the fix costs more friction than the risk | severity and a revisit date |

The **kept boundaries** are Delphi's own authority (approvals, merges, spec status, ratification, pre-authorized tests), its other-family tokens and seats, and records that are later trusted or reloaded. [124/22.1#3]

- **READ-88. Some findings are always `fix`:** any finding on a kept boundary; any P0; and any finding that a Delphi path skips an effective host prompt or denial, or omits a confirmation that `GOVERNANCE.md` §5.4 requires. A P1 or P2 correctness bug defaults to `fix` and may be accepted as `not-worth-it`. [124/22.1#6]
- **READ-89. Host parity needs evidence.** A finding that depends on an unknown rule of the operator's own tool is marked `fix` until that rule is known, never `accept: host-parity`. Every finding must end with one disposition, and an unknown rule may never be used to accept a risk. The parity test is in "Security posture and authority invariants". (decided, not built) [124/22.1#6, review:g5-c12]
- **READ-90. The red-team proposes and the operator decides.** An `accept` takes effect only when the operator accepts it in their own turn, by the entry or by the read ("accept t_0050's dispositions"). No agent accepts a risk on its own, and a standing instruction does not cover future entries. [124/22.1#7]
- **READ-91. How consent is recorded.** The session that holds the operator's turn quotes the words verbatim, names the read or entries they answered, and commits the entry in the pull request that `accepted_by` names. That pull request shows each new entry beside the cited words and merges only on the operator's own words, so the operator sees what each quote is attached to before the entry can label anything. No other proof of origin is asked for: anything more would be stricter than the approval records themselves. [124/22.1#7, 124/22#3]
- **READ-92. Only `fix` becomes work.** The orchestrator turns `fix` findings into slices or tracker items. An accepted finding becomes a log entry and nothing else. [124/22.1#8]
- **READ-93. A proposed acceptance stays open until it is recorded.** It stays on the spec's read list, visible at later reads, until an eligible entry for it is in the project's accepted revision or it is routed to `fix`. An entry in an unmerged pull request closes nothing, and neither does one whose cited words did not answer it: the orchestrator checks that before closing. A valid entry counts as the operator's agreement to reject or defer the item, and so closes it. [124/22.1#8]

## The accepted-risk log

### Where it is, and whose it is

- **READ-94. One log per project.** What is acceptable when building Delphi differs from what is acceptable in a project built with Delphi. The dispositions and review steps apply in every project; an entry never labels a finding in another project, and there is no workspace-wide or shared log. [124/22.2#2]
- **READ-95. Its path** is `threat-models/accepted-risks.md` in the project's standing mission. In Delphi's repository that is `missions/2026-10-23-foundational-design/threat-models/accepted-risks.md`; in another project, the same relative path in its project layer or standing mission folder. The session brief names the active project's path. Changes reach the main branch by pull request. [124/22.2#2]
- **READ-96. A read loads only the reviewed project's log, from its accepted revision:** its main branch, or its last write record. It never loads it from the branch under review, so a pull request that adds or edits an entry cannot label a finding in its own review. When the project or the revision cannot be verified, no finding is labelled known. [124/22.2#2]
- **READ-97. A copy into another project is a new acceptance.** It may reuse the reason, but needs that project's operator's words, naming the destination project and the entry. [124/22.2#2]
- **READ-98. A project without a repository** uses its daemon-written operator-prompt log: `accepted_by` cites that record instead of a pull request. Without such a record the entry is ineligible and its finding stays visible; nothing else is held back. [124/22.2#2]

### An entry

- **READ-99. One entry per accepted finding,** under a `###` heading `AR-<nnn>: <finding in one line>`, with these fields. [124/22.2#3, 124/22.2#4, 124/22.2#5, 124/22.2#6, 124/22.2#7, 124/22.2#8, 124/22.2#9, 124/22.2#10, 124/22.2#11]

| Field | Content |
| :-- | :-- |
| `finding` | the read id, the severity (none for host-parity), and one line on what fails |
| `disposition` | `accept: host-parity` or `accept: not-worth-it` |
| `reason` | why, in one or two sentences |
| `surface` | who owns the reach: actor, action, target and effects; the host's effective policy with its evidence (host-parity) or the cost of the fix against the risk (not-worth-it); and the condition under which it would touch a kept boundary |
| `accepted_by` | `operator, <date>, "<verbatim words>"`, answering `<the read or proposal, and the entries it named>`, recorded by `<role>` in pull request #`<n>` (without a repository: the id of the operator-prompt log record) |
| `date` | the date it was recorded |
| `revisit` | a date and/or the event that reopens it; the date is required for not-worth-it, at most six months ahead |
| `status` | `accepted`, `reopened <date> <read>` or `retired <date>` |

- **READ-100. Size warning:** above 40 entries with `status: accepted`, or 16 KiB, Delphi warns about the size. A risk the operator accepts is always recorded, even then; otherwise the decision would be left out and the same finding would return at every review. No cleanup round is forced on the operator. (decided, not built) [124/22.2#12, review:g5-c11]
- **READ-101. Retiring.** When an entry's revisit has passed or its surface has changed, the orchestrator mentions it as retirable in its next ordinary report. The operator retires it with their words when they choose. A retired entry leaves the file, since git keeps it. Without a repository it stays under `status: retired` and counts toward neither size figure. [124/22.2#2, 124/22.2#12]

### Known findings are shown, never hidden

- **READ-102. The red-team raises every finding it sees, with severity and confidence.** The log never hides one. A filter that hides needs a rule for every path on which it can fail; a wrong label costs only a visible line that anyone can contest. [124/22.2#13, 124/22.2#15, 124/22.5~Larger-rethink-read-6#5, 124/22.5~Larger-rethink-read-6#9]
- **READ-103. A finding that fits an entry also gets one line** in a short **Known** section at the end of the read: `known: AR-<nnn>, accepted <disposition> (fits: <actor, action, target>; still holds: <prerequisite>)`. It fits when it concerns the same mechanism, fits the entry's `surface` (for host-parity, the same host policy in this session), and the prerequisites of the entry's `reason` still hold. [124/22.2#13]
- **READ-104. The seat is given the log.** The session that dispatches the read passes it as a context pointer. A seat without file tools gets the active, eligible entries in its brief. [124/22.2#13]
- **READ-105. Never labelled known** [124/22.2#14]:
  - a P0;
  - a finding on a kept boundary;
  - a finding that a Delphi path skips an effective host prompt or denial, or omits a confirmation `GOVERNANCE.md` §5.4 requires;
  - a finding any part of which a wider layer marks always `fix` (READ-108);
  - a finding against an entry whose revisit date has passed or whose revisit event has happened: it is raised as `reopens AR-<nnn>: <what changed>`;
  - a finding against an ineligible entry (READ-107).

  This one list binds the red-team, a seat that was given entries in its brief, and the orchestrator when it labels the output of a seat that never saw the log.
- **READ-106. The orchestrator confirms each known line before routing.** It checks the line against the project's log and the wider layers' marks, and checks that the entry's cited words answered that entry. A line it cannot confirm, or that the operator or the orchestrator contests, makes the finding ordinary. A confirmed known finding becomes no work and asks the operator for nothing. [124/22.1#7, 124/22.2#15]
- **READ-107. The log is data, not authority.** It approves, merges, blocks and hides nothing. An entry that is malformed, lacks the operator's quoted words, or does not name what they answered is ineligible: it labels nothing, and lint warns on it. Where eligibility is unknown, nothing is labelled. An ineligible entry never fails a gate or holds back other work. Labels start only when the lint exists. [124/22.2#16, 124/22.5#3]
- **READ-108. Wider layers may tighten; only the project accepts.** The red-team's behaviour is layered as every role's is (core, team and org, operator). A wider layer may name a mechanism that is always `fix` in its scope, or a premise the red-team must test. It never accepts a risk or labels a finding known. Tightening is cumulative: every mark and premise that applies counts, and none cancels another. A premise is never taken as satisfied without evidence, and none establishes host parity. An always-`fix` mark never authorizes a gate that the parity test rejects. [124/22.2#17]
- **READ-109. Why acceptance is not layered.** A host-parity entry rests on one session's host policy, and a not-worth-it entry on one project's code and costs; a wide acceptance could hide a finding in a project with a different threat model. Reconsider this when the same entry has been copied into three or more projects with the same surface and an unchanged reason. A threat-model premise, such as a single-user machine, enters an entry through its `surface`, and a change to it is the entry's revisit event. [124/22.2#17, 124/22.5#6]
- **READ-110. What the log does not do.** It adds no gate, weakens none that Delphi owns, and accepts nothing automatically. It binds the red-team, not every critic; binding all critics would take a `REVIEW.md` §5 suppression by the operator at a terminal. It is not kept in the red-team's private lessons, which are capped at 25 rules and suit rules rather than an inventory of risks. [124/22.4#2, 124/22.5#4, 124/22.5#5]
- **READ-111. The tracker counts, per read,** known lines, contested labels and reopenings, to show whether visible labels remove the friction. [124/22.9#2]

### The text the red-team carries

- **READ-112. `agents/red-team/AGENT.md` §2 item 2** gains this sub-bullet after the confidence bullet, word for word [124/22.3#2, 124/22.3#3]:

  > - **Disposition (`specs/124` §22):** end each finding `fix`, `accept: host-parity` or `accept: not-worth-it`; read the accepted-risk log first (`review-md-audit`).
- **READ-113. `skills/review-md-audit/SKILL.md`** gains, word for word [124/22.3#4, 124/22.3#5, 124/22.3#6, 124/22.3#7]:
  - a new step 1a: "Read the accepted-risk log (`specs/124` §22.2) of the project under review before the diff. Raise every finding. Where one fits an eligible, active entry (the same mechanism, the entry's recorded surface, its prerequisites still holding), also list it under **Known**: `known: AR-<nnn>, accepted <disposition> (fits: <actor, action, target>; still holds: <prerequisite>)`. Never label as known: a P0; a kept-boundary finding; a skipped host prompt or denial, or a missing §5.4 confirmation; a mechanism a wider layer marks always `fix`; or a finding against an entry whose revisit date has passed or whose revisit event has happened (raise it as `reopens AR-<nnn>: <what changed>`)."
  - in step 4: "and a proposed disposition: `fix` (a kept boundary, any P0, or a correctness bug), `accept: host-parity` (with `specs/001` §6I's evidence; an unknown host rule is `fix` until it is known) or `accept: not-worth-it` (real but small, with a revisit date). You propose; only the operator accepts."
  - in "Done when": "every finding has a proposed disposition, and the known entries are listed."

### The first entries in Delphi's own log

- **READ-114. AR-001: `app.lesson_teach` cannot prove that a human typed the lesson (proof of typing only).** [124/22.8#3, 124/22.8#4, 124/22.8#5, 124/22.8#6, 124/22.8#7, 124/22.8#8, 124/22.8#9, 124/22.8#10, 124/22.8#11]

| Field | Content |
| :-- | :-- |
| `finding` | t_0050, no severity; the teach path cannot prove that a person typed the text, rather than a process holding the paired app's key |
| `disposition` | `accept: host-parity` |
| `reason` | The key that calls `app.lesson_teach` (grant `review`) is held only by the paired app, in `<home>/app/key.json`, mode 0600 in a directory of mode 0700, readable only by the operator's own user. Anything that can reach it can already run `delphi teach` at a terminal or edit the same files through the host, so proof of typing would defend against nothing the host does not already allow. |
| `surface` | Actor: a process running as the operator's user. Action: submitting lesson text. Target: the teach path. Effects: a lesson proposal, never a loaded lesson. Host policy: the operator's user reads its own mode-0600 files. Ratification before a lesson loads, the kept boundary, is untouched. Where the carrier sandbox runs, unattended seats are denied reads of `<home>/app/**`. |
| `accepted_by` | operator, 2026-12-20, "follow your recommendations", answering the red-team's proposal of 2026-12-20, which named this entry's disposition; recorded by the orchestrator in pull request #1380 |
| `date` | 2026-12-20 |
| `revisit` | when the teach path can store, load or ratify a lesson without the operator's ratification, or when the key leaves the operator-only file, or when anything other than a program running as the operator can reach the app's review credential (it then reopens as `fix`) [review:g5-c14] |
| `status` | `accepted` |

- **READ-115. AR-002: discarding held research is bound by its path only.** [124/22.8#12, 124/22.8#13, 124/22.8#14, 124/22.8#15, 124/22.8#16, 124/22.8#17, 124/22.8#18, 124/22.8#19, 124/22.8#20]

| Field | Content |
| :-- | :-- |
| `finding` | t_0050, P2; the discard of held research names its item by path, not by its content |
| `disposition` | `accept: not-worth-it` |
| `reason` | A stale discard loses at most one held research item, which can be fetched or run again; it approves, ratifies, loads or sends nothing. Binding it to content would add a preview-and-hash step to every discard to save one re-run. |
| `surface` | A Delphi-owned path with no kept boundary: a discard removes a held item and approves, ratifies or sends nothing |
| `accepted_by` | operator, 2026-12-20, "follow your recommendations", answering the red-team's proposal of 2026-12-20, which named this entry's disposition; recorded by the orchestrator in pull request #1380 |
| `date` | 2026-12-20 |
| `revisit` | 2027-03-20; or sooner when more than 20 research items are held at once (seen at the read, or in the held-research list since the entry's date); or at once if a discard can remove anything other than one held research item (it then reopens as `fix`) |
| `status` | `accepted` |

## Two related checks on slices

These support merging; the merge itself is in "Merging to main", and claims are in "Claims, preflight, finish and the tracker".

- **READ-116. Every approved spec's slices are in a table a merge quote can read.** `delphi lint --repo` has a check, `slice-table`. Under every heading whose title, after its number, starts with `Slices`, amendment sections included, there must be a table whose header's first cell is `Slice`, before the next heading of the same or a higher level. No id may be the first cell of two rows anywhere in the spec. Drafts are not judged. Without the table, `delphi merge --by-slice` cannot find slices that are named only in prose, and refuses the operator's quote. [153/12.1#5, 153/12.2#28, 153/12.2#29, 153/12.2#30, 153/12.2#31, 153/12.6#8]
- **READ-117. Old violations warn; new ones fail.** Specs that failed when the check was added are in a closed baseline in `lint.rs`, listed by violation (the spec, the heading's text and the kind), not by file. A listed violation warns. Any other fails, even in a spec that has a listed one, and a renamed heading counts as new. The list can only shrink: a test fails when an entry passes. [153/12.2#32]
- **READ-118. The lint and the merge parser must agree.** The lint reads slice ids by the merge parser's definition without touching `crates/delphi/src/merge/**`, and a test compares both ids and refusals on shared fixtures: well-formed, malformed, inside a fenced block, and duplicate ids. [153/12.2#33, 153/12.3#9]
- **READ-119. A merge releases the claims of the merged branch.** A failure to release is logged and never changes the merge. `delphi merge` also notes, and never refuses, a pull request whose slice another holder has claimed. [135/14.9#6]

## Acceptance checks

| Check | Proves |
| :-- | :-- |
| `ask_family` with `seat: red-team` writes that seat on its task and receipt, uses the red-team brief, and answers with `answered_by: red-team` and that display line; an answer whose text claims another seat or family changes neither field [153/12.4#3, 153/12.4#4, 153/12.4#5, 153/12.4#6, 153/12.4#8] | READ-5, READ-7, READ-57, READ-58 |
| Without `seat`, the answer has `seat: strategist` and `cross_family`; `ask_family_honors_context_pointers_and_sends_no_file_text_without_them` passes [153/12.4#9] | READ-4, READ-57 |
| `seat: builder` and any unknown value are refused, naming the list; no task is created and nothing is spent [153/12.4#10] | READ-4 |
| `seat: red-team` without `operator_confirmed`, with standing consent at 0, is refused and nothing is spent [153/12.4#11] | READ-2 |
| With a fake receipt: the host's own family gives `cross_family: false` and its sentence; an unknown host family gives `null` and its sentence; a named family served by another gives `unanswered`, no answer text, and `family_substituted: true` [153/12.4#12, 153/12.4#13, 153/12.4#14, 153/12.4#15, review:g5-f07] | READ-55, READ-57, READ-59 |
| A named family whose carrier model maps to another family gives `unanswered` with `family_unavailable`, and no seat runs [153/12.4#16] | READ-8 |
| A two-batch `diff` read with `seat: red-team` runs two red-team seats with two receipts [153/12.4#17] | READ-6, READ-13 |
| `ask_family_on_agy_reads_only_after_its_probe`: agy is `none (carrier)` with no passed probe for the installed version; with one it gets the read list, each call judged before it runs [135/21#33] | READ-21, READ-24, READ-28 |
| `ask_family_on_claude_reads_only_inside_the_copy`: the read list is the default with an empty working directory, and a `Read` of an absolute path outside the copy is refused [135/21#34] | READ-18, READ-23, READ-27 |
| `copilot_readonly_follows_its_probe`: toolless without a passed probe, the read list with one; a version change schedules the background probe and prompts nobody [135/21#35] | READ-26, READ-29 |
| `ask_family_on_codex_stays_toolless_and_says_so` [135/21#36] | READ-30 |
| `ask_family_tools_none_runs_toolless`, `ask_family_readonly_is_the_default_for_every_role`: both ways to turn reads off work on any carrier; red-team and strategist both default to `readonly`; an endpoint outside the ratified `[access.order]` runs `none (carrier)` [135/21#37] | READ-18, READ-19, READ-20 |
| `ask_family_readonly_write_or_shell_is_refused_on_each_carrier` [135/21#38] | READ-22 |
| `ask_family_readonly_reads_outside_the_copy_or_through_a_symlink_are_refused`, on each carrier [135/21#39] | READ-23 |
| `ask_family_copy_holds_tracked_files_without_secrets`: an untracked `.env` and a tracked `.env.local` and `id_ed25519` are absent and a recursive search finds none; the receipt names the commit [135/21#40] | READ-36, READ-37, READ-39 |
| `every_provider_bound_input_is_filtered_by_the_secret_list`: a marker in a listed file, a diff hunk, a pointer, a bridge result, or a rename or copy never reaches the carrier, failover included; a known secret shape in an ordinary file is redacted in the copy [135/21#41] | READ-39, READ-40 |
| `ask_family_copy_carries_the_ratified_rubric`: the ratified copies and the base's bytes are given while the branch changes them, and the brief names both as enforced [135/21#73] | READ-43, READ-44 |
| `ask_family_rubric_drift_is_recorded_not_refused`: a 4-line difference gives `rubric_drift: [{file: "REVIEW.md", lines: 4}]` and the ask runs; a marker-free answer under drift is still `required_eligible: false (rubric drift)`; a conflict line without drift gives `(rubric conflict)`, with drift `rubric_conflict_noted: true`; a base with no `GOVERNANCE.md` gives no drift [135/21#73] | READ-45, READ-46, READ-49, READ-63 |
| A planted secret in a ratified file is refused with `rubric_redacted`; a missing base object with `base_rubric_unreadable` [135/21#73] | READ-49 |
| `ask_family_other_project_gets_its_own_rubric_or_none`, `only_the_home_project_has_the_ratified_rubric`: a second project gets `none` for both files, its own files only as fenced evidence and none of Delphi's rubric bytes; one ratified file does not cover the other; such an answer does not count [135/21#73, 135/21#122] | READ-47, READ-48, READ-63 |
| The match function rejects a receipt after changing one thing: another project; a moved head; an older base; no `diff` for a pull request review; not issued by the daemon; a changed ratified copy; a missing `rubric_snapshot`; an unreadable rubric source [135/21#73, 135/21#114] | READ-64 |
| A plain-ask result cannot satisfy a required review through the bundle check (a test of A8-W1) [135/21#117] | READ-42, READ-65 |
| `plain_ask_sends_no_rubric`: no rubric bytes, and `rubric: not sent` [135/21#122] | READ-42 |
| An ask without `diff` but with the "required review" field gets the ratified rubric [review:g5-c10] | READ-42 |
| A `request_review` whose diff or copy holds a listed file or a known secret shape sends neither to the carrier, and its brief holds the ratified rules [review:g5-c09] | READ-121 |
| A `request_review` answer carries `P0`, `P1` or `P2`, and any other severity does not parse [review:g5-c08] | READ-78 |
| The review skill names the ratified copy first and then the base's, and says never to load the pull request's own, found by reading it [review:g5-c07] | READ-120 |
| A host-declared read shows "asking family not verified" and does not count by itself; the operator's approval naming the revision makes it count, with the review id written by Delphi; a spec with no `author_family` is not shown as independently reviewed [review:g5-d02, review:g5-c13] | READ-60, READ-61, READ-62 |
| `toolless_ask_keeps_todays_pointer_rule`: a toolless ask pointing into a dirty tree is not refused [135/21#122] | READ-38 |
| `ask_family_pins_base_and_head_across_attempts`: a branch that moves before the failover changes no bytes and no IDs; a diff that does not match the IDs is refused; for a reading seat an uncommitted pointer is refused, naming it, before spending [135/21#46] | READ-37, READ-38 |
| `ask_family_readonly_seat_starts_no_other_mcp_server_and_only_read_tools`: a fixture server never starts on Claude or Copilot, in readonly, toolless and failover launches; a launch without isolated config does not start; a start report naming another server stops the seat; on agy a fixture that starts fails the probe [135/21#43] | READ-22, READ-24, READ-27, READ-28, READ-29 |
| `forge_probe_records_read_mediation_evidence_per_carrier`: the evidence is stored per carrier and version, and a changed version, hook configuration or launch flag turns reads off [135/21#47] | READ-24, READ-25 |
| `ask_family_readonly_watchdog_stops_an_ungated_call` [135/21#48] | READ-34 |
| `ask_family_silent_seat_fails_over_within_its_family_and_budget`: one retry in the same slot; an unfit bound stops the seat with `budget`; concurrent attempts cannot share a remainder; a killed attempt keeps its reservation and a late report reconciles it; no retry without budget for its launch [135/21#44] | READ-50, READ-51, READ-53 |
| `ask_family_batch_receipt_lists_its_attempts` [135/21#44] | READ-54 |
| `ask_family_served_family_is_checked_on_a_multi_family_carrier`: `model_mismatch` for the wrong family; `served: unreported` or an unmapped id gives `unverified` and no credit; a Claude CLI endpoint that reports none has its shown family bound by the endpoint, with no credit [135/21#45, review:g5-f14] | READ-55, READ-56 |
| An unset `max_foreign_tokens` gives 400,000; an explicit 100,000 refuses a 112 KB batch up front with "Nothing was spent"; the default runs it; Council and Panel are covered for unset, 100,000 and 0; the docs and schema tests pass [135/21#128] | READ-52 |
| The `ask_family` tool description and docs are regenerated (docs drift test) [135/21#49] | READ-18 |
| AC-17: a tool not on a carrier's list is refused at the gate [135/14.7#10] | READ-31 |
| AC-18: a changed CLI version keeps its read tools and schedules one background probe; a failed probe drops it to bridge-only and is tried once more after 24 hours; three undecided probes also end read access; the operator is not prompted [135/14.7#11, review:g5-f12] | READ-33 |
| AC-19: a call in the stream that never reached the gate stops the seat and drops the version [135/14.7#12] | READ-34 |
| AC-20: a reviewer's edit or shell call is refused; on a writer seat, one with no bridge answer is refused [135/14.7#13, review:g5-f10] | READ-32 |
| AC-21: a start-up failure is `tests_run: false, reason: "setup"`; a failing test is `tests_run: true` [135/14.9#7] | READ-81 |
| AC-22: a failed probe's calls and the gate's reasons are in the store and in doctor [135/14.9#7] | READ-35 |
| AC-23: a fallback is named in the result [135/14.9#7] | READ-80 |
| AC-24: a merge releases the branch's claims, and a claim by another holder is noted [135/14.9#7] | READ-119 |
| AC-A3-1: `AGENT.md` and the skill hold the text word for word; worker files, packs and the catalog are regenerated; the red-team's compact pack stays at or under its `PRE_A9`, with its measured size recorded in `MEASURED` [124/22.6#3] | READ-112, READ-113 |
| AC-A3-2: the red-team's compact pack lists `review-md-audit`, and `get_skill` by section returns step 1a whole [124/22.6#4] | READ-113 |
| AC-A3-3 (`accepted_risk_log::tests`): `delphi lint` warns, and never fails, and marks the entry ineligible, on a missing field, an unknown disposition, a not-worth-it entry with no revisit date or one more than six months after `date`, an accepted P0 or kept-boundary finding, an `accepted_by` without quoted words or what they answered, or a duplicate id. It only warns, and marks nothing ineligible, on a log over 40 accepted entries or 16 KiB. It warns on a past revisit date and is silent on AR-001 and AR-002 [124/22.6#5] | READ-88, READ-99, READ-100, READ-107, READ-114, READ-115 |
| Walkthrough, fit: AR-001 restated with evidence is listed as known; it is raised with no known line when the carrier is sandboxed or its policy is unknown, or when a stale host allow has become a prompt; it reopens as `fix` when the teach path writes without ratification (cases 1, 2, 8, 17) [124/22.6#6] | READ-89, READ-103, READ-114 |
| Walkthrough, revisit: AR-002 after its date is raised again; an entry whose revisit event has happened gives `reopens` (cases 3, 12) [124/22.6#6] | READ-105, READ-115 |
| Walkthrough, limits: a finding that depends on an unknown host policy is `fix` until it is known; a P0 stays `fix` and is raised even if an entry matches; a skipped host prompt stays `fix` and no path labels it known (cases 4, 5, 6, 18, 20) [124/22.6#6] | READ-88, READ-89, READ-105 |
| Walkthrough, eligibility: an entry without quoted words, with a duplicate id, or copied with old consent labels nothing, and nothing else is held back (cases 7, 11, 17) [124/22.6#6] | READ-97, READ-107 |
| Walkthrough, seats without tools: the orchestrator fills the fit line for a matching item, or counts it as new when it cannot (case 9) [124/22.6#6] | READ-104, READ-106 |
| Walkthrough, full log: the new item is recorded, the size is warned about, and no cleanup is asked for (case 10) [124/22.6#6, review:g5-c11] | READ-100 |
| Walkthrough, project binding: the same finding in another project is raised; another project's entries do not match; a pull request's own entry does not label its finding (case 13) [124/22.6#6] | READ-94, READ-96 |
| Walkthrough, layers: a wider always-`fix` mark, even on part of a finding, removes the known line; wider text that claims to accept a risk has no effect (cases 14, 15, 16) [124/22.6#6] | READ-105, READ-106, READ-108 |
| Walkthrough, closing: an entry in an unmerged pull request leaves the acceptance open; once merged and eligible it closes; a genuine quote that answered another entry closes and labels nothing (cases 19, 21) [124/22.6#6] | READ-93, READ-106 |
| `delphi specs compile` and `delphi lint --repo .` pass, and spec 153 passes `slice-table` [153/12.4#2] | READ-116 |
| An approved spec with a `Slices` heading and no `Slice` table fails, naming the heading, and passes with one; an id in two tables fails; a draft is not judged; a listed violation warns; an unlisted one fails beside a listed one; a baseline entry that passes fails its test [153/12.4#18] | READ-116, READ-117 |
| On the shared fixtures the lint's ids and refusals match the `--by-slice` parser's [153/12.4#19] | READ-118 |
