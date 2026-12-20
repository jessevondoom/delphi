---
id: spec-157-host-sessions-turn-origin-role-read-floors-worktree-reads-version-skew-and-one-build-slot
title: "157: Host sessions: who is speaking at the prompt, a read floor for every role, reads in the caller's worktree, version skew, and one build-slot register"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: draft
reviewed_by: []   # none yet: a cross-family red-team read (specs/153) is required before approval; no Council or Panel has read it
source_type: internal_generated
confidence: low   # code paths are cited from the specs that own them, not read in code; host behaviour is from one host and one plugin release
source_mission: 2026-12-19-host-parity
tags: [spec, hosts, hooks, workers, tools, forge, attribution, version-skew]
---

# Spec 157: Host sessions: turn origin, read floors, worktree reads, version skew, one build-slot register

> **Status: draft.** Nothing here takes effect until the operator approves it. **Release:** 0.7.6.
> **Author of record:** `architect`. **Scribe:** `orchestrator` (§4 is the protocol this line follows).
> **Amends:** `specs/105` §4 (the prompt hook), `specs/087` §14.5 (its `UserPromptSubmit` row), `specs/106` §4 item 4 and `specs/126` §3 (worker tool policy), `specs/135` §20.6, §21 item 3 and §23 (cross-family reads and build slots). **Extends:** `specs/074` §12 (stale host installs), `specs/110` (host adapters).

## 1. Scope and objectives

**The operator's words (2026-12-19, verbatim):** "yeah draft a spec and make sure to inly include instructions relevant to all instances, not just this one". So every rule below has to hold for any Delphi install and any host CLI: Claude Code, Copilot CLI, agy, Codex and any host added later. Host names appear only in mapping rows and examples.

**Why.** One host session with an installed plugin release showed seven general gaps:

| # | Gap (general form) |
| :-- | :-- |
| G-1 | Hosts deliver subagent results, background-task notifications and messages from other sessions through the same prompt-submit hook as operator turns. Delphi's prompt hook then prints operator-facing routing advice ("The operator addressed …", duty defaults, research to the `scout`) for text the operator never typed. Text a subagent returned can therefore steer routing in the operator's name. |
| G-2 | The worker of a role whose host tool set cannot write (the `architect`, which authors specs) cannot commit its own text. Another role commits it, and attribution can slip: a task labelled for one role ran on another role's worker. |
| G-3 | Read-only workers can lack search and read-only version control. A review role that can read files but cannot search or diff cannot check a citation. Read-only search and diff widen no authority, so denying them protects nothing (the operator's parity principle, `specs/135` §21 Authority). |
| G-4 | Cross-family read pointers resolve against the registered project root, not the caller's worktree, so a branch's uncommitted-to-root files read wrong or are refused. The `diff` option refuses a remote-tracking base such as `origin/main`. The same root rule affects spec reads. |
| G-5 | Hosts run the installed plugin release, so worker files, packs, lint rules and manifests lag the project between releases. A lint run from the installed program can fail on a rule the project has already fixed. A served pack's version line has been seen showing a placeholder instead of the serving program's version. |
| G-6 | Two build-slot mechanisms are in use, the register of `specs/135` §23 and a hand-edited shared file, and a session may count one but not the other. |
| G-7 | Background notifications become operator messages that change nothing for the operator (against `specs/087` §14.4), and spec reads through raw file reads go uncounted. |

Objectives: routing advice goes only to operator-authored turns; every role can read, search and diff wherever it runs; reads resolve in the caller's own tree; skew is detected and said; one slot record.

### 1.1 Non-goals

- No hook blocks, approves or decides anything (`specs/105` §1.1 is unchanged).
- No new write path for any role. §4 records authorship and grants no write.
- No network fetch by Delphi for a diff base.
- No change to who may approve or merge (`specs/094`, `specs/135` §20.3).

### 1.2 Options considered

Three designs were weighed (`specs/124` §7; the `divergent-options` skill), each with the test that would tell it works.

**Option A, conventional: guidance only, with fixes case by case.** Add lines to `AGENTS.md`, the host `delphi` skill and the worker wrapper: "ignore routing advice on a turn you did not get from the operator", "author of record and scribe in the commit", "pass your worktree", "trust the checkout's gates under skew", "one slot command". Then fix each host's gap as a bug when it is reported.
- *Test:* replay the per-host fixtures of slice O0 (a notification, a subagent result and a relay, each holding `@architect`) through the unchanged prompt hook, and count routing lines. The count stays above zero, because Delphi's own hook prints them. Run `ask_family` with a pointer that exists only in a worktree: it still resolves against the registered root.
- *Verdict:* rejected as the whole answer. Text cannot withdraw text Delphi's code prints (G-1), cannot move where a pointer resolves (G-4), and cannot change a generated tool list (G-3). Its text parts are kept in §4 and §9.

**Option B, a named constraint removed: workers get no fixed tool list.** This removes the constraint that each role's worker file carries a tool policy generated per release (`specs/106` §4 item 4, `specs/126` §3.1). Every worker inherits the host session's tools, and the host's own permissions are the only limit, which is parity taken to its end. G-2 and G-3 disappear on hosts that allow inheritance, and a release can no longer leave a tool list stale (part of G-5).
- *Test:* on each host, a probe starts an inheriting worker for a read-only role and asks it to (1) search and diff, (2) write a file under `specs/`, and (3) write an `approved_by:` line. Record which calls the host prompts for, which it allows silently, and whether the operator sees them.
- *Verdict:* rejected. The search and diff succeed, which is the point of §5. But the write to a governed path and the approval line would happen in a context the operator does not watch, and nothing outside the text would stop them (`specs/135` §20.3). Hosts that cannot scope writes by path cannot keep the role's own write scope either. §5 takes what this option shows: the read floor is safe to grant everywhere.

**Option C, a named method (inversion): require proof that the operator wrote the turn, not proof that someone else did.** Invert the question. Instead of "how does the hook spot a turn the operator did not write?", ask "what makes the hook speak in the operator's name by mistake?" Answer: it assumes every turn is the operator's. Inverted, the hook prints routing advice only when the host's input positively names the turn as operator-authored, and prints nothing otherwise.
- *Test:* on the O0 fixtures, count (a) routing lines printed for non-operator turns, which must be zero, and (b) operator turns with an `@` mention that get no routing line, which is the cost. Run both on hosts with and without a source field.
- *Verdict:* adopted where a host supplies a source field (§3 item 2a). Where it does not, (b) would switch off mention routing for every operator turn, so §3 falls back to structural markers and, on hosts not yet probed, to today's behaviour (OD-2). A wrong guess then costs a routing line, never authority (§2 item 3).

**Chosen:** §3 to §9 combine C's rule where hosts give the signal, B's finding as the read floor without B's writes, and A's text for the parts text can carry. Each is tested by the criteria of §11.

### 1.3 Simpler alternative considered

Option A above, guidance text only. Rejected as the whole answer for the reasons given there; its text parts are kept in §4 and §9.

## 2. Principles

1. **General.** A rule names a capability or an event, never one machine, path, session or pull request. A host-specific fact lives in a probe fixture or in the adapter table, never in a rule.
2. **Parity.** A read-only capability the host session already has is not denied to a role's worker. Denial is kept for writes, shells and sends.
3. **One direction.** Classifying a turn, or reading a label or marker, may only reduce what a hook prints. Nothing in a turn's content raises trust, creates provenance or counts as the operator's words.

## 3. O: turn origin at the prompt hook (amends `specs/105` §4)

1. **Origins:**
   - `operator`;
   - `host-notice`: a host-generated turn, such as a background-task notification or a subagent result delivered as a turn;
   - `relay`: a message from another agent or session, including a Delphi messenger envelope or relay line (`specs/001` §6E);
   - `unknown`.
2. **Signals, in order:**
   - (a) a field in the hook input that names the turn's source, on a host whose probe (slice O0) shows one;
   - (b) a fixed per-host set of structural markers recorded from O0's fixtures, such as the host's wrapper element for notifications or subagent results, matched only at the start of the prompt (the first non-blank line, within the first 4 KiB);
   - (c) Delphi's own relay line and envelope header, matched the same way.

   Words elsewhere in the prompt are never matched.
3. **Deciding:**
   - (a) decides when present;
   - otherwise a match of (b) or (c) gives `host-notice` or `relay`;
   - a partial or conflicting match, or an unreadable field, gives `unknown`;
   - no match is `operator` on a probed host. On a host not yet probed, no match is `operator`, as today (OD-2).
4. **Output by origin:**
   - `operator` keeps every path of today (mentions, roles named in words, duty defaults, research to the `scout`; `specs/087` §14.3 item 4.6);
   - `host-notice` prints no routing advice, and on a probed host prints §9's single line;
   - `relay` and `unknown` print nothing.

   The words "The operator addressed" are printed only for `operator`.
5. **Counts.** The `specs/105` §5 item 4 nudge counter and the session-end marker's `prompts` count only `operator` turns.
6. **Never authority.** The origin selects which fixed text, or none, the hook prints. It is not written as provenance, not read by any gate, merge or card, and never shown as "the operator said". An `operator` turn still approves nothing by being classified (charter §1.1).
7. **Budget.** `specs/105` §2's 150 ms target and 2 s deadline hold. On a deadline the hook prints nothing.

## 4. A: authorship when a role cannot write

**Two options, weighed against the charter.**

- *(a) A scribe protocol.* The role that wrote the text is its author of record, and the session that commits it is the scribe. This needs no new permission on any host.
- *(b) A write grant scoped to `specs/**`.* The role's manifest already lists `specs/**` in its write scope. But hosts cannot all enforce a path-scoped write in a subagent definition (plugin agents ignore `permissionMode` and `hooks`, `specs/126` O-3). Delphi's hooks never block (`specs/105` §1.1). And approval lines may be written only by the session holding the operator's turn (`specs/135` §20.3), which a worker with a general `Write` could break with nothing to stop it.

  Parity does not condemn (b), since the main session already writes. But (b) moves writes to governed paths into a context the operator does not see. **Recommended: (a) everywhere.** (b) is allowed only on a host that enforces a path-scoped write rule natively, recorded by probe (OD-1).

**The scribe protocol (any role, any host):**

1. **Recorded in four places:** the spec frontmatter `author: <role>`, plus a `Scribe:` line in the status block when the two differ; the commit trailers `Author-Of-Record: <role>` and `Scribe: <role>`; and one line in the pull request body, `Author of record: <role>; scribe: <role>`.
2. **Mechanical changes only.** The scribe commits the text as returned. Mechanical changes (lint fixes, renumbering, reflow, citation form) are listed in the body under "Scribe changes". A substantive change goes back to the author, or is recorded as the scribe's own authorship.
3. **No approval lines.** The scribe writes no approval line or status flip for the author. `specs/135` §20.3 holds.
4. **The role that ran.** Attribution names the role whose worker actually ran, taken from the host's subagent type, never from the task label.
5. **Mismatch line.** When a subagent-start hook sees a task description whose leading display name resolves (through the theme resolver) to role X, while the subagent type is `delphi:<Y>` with X not equal to Y, it adds one fixed line to the subagent's context: `This task was labelled for <X> but runs as <Y>: answer as <Y> and say so.` This is advice only, and it is printed only on hosts whose subagent-start input carries both fields (probe).
6. **Checks.** `forge finish --body` writes the body line from the trailers. `forge preflight` warns, and never refuses, when the frontmatter `author:` and the trailer differ.

## 5. F: a read-only tool floor per role (amends `specs/106` §4 item 4, `specs/126` §3)

1. **The floor, for every role on every host:**
   - read a file;
   - list or glob paths;
   - search file contents;
   - read-only version control (status, log, diff, show, blame) against local and remote-tracking refs;
   - Delphi's `READ_ONLY_TOOLS`.

   Write, edit, shell and send tools stay as each role's tool policy says (`specs/126` §3.1).
2. **Delivery.**
   - Host-native tools first, mapped per host in the adapter table (`specs/110`) and confirmed by probe.
   - Where a host cannot grant read-only version control without a general shell (for example, a worker definition that denies the shell and has no command-pattern rule), Delphi serves `repo_status`, `repo_log`, `repo_diff` and `repo_show` as tools in `READ_ONLY_TOOLS`. They work as follows:
     - fixed git subcommands, refs and paths validated, inside the tree of §6, with a fixed option set and no caller-supplied options;
     - no pager, external diff, textconv or hooks, and no system or global git configuration;
     - no fetch, and no write to refs, the index or the tree;
     - output capped and filtered by the secret list of `specs/135` §21 item 3.
3. **Mapping.**

   | Capability | Claude Code | Copilot CLI, agy, Codex, later hosts |
   | :-- | :-- | :-- |
   | read, glob, search | native file tools | the host's native read tools, from its adapter row once probed |
   | read-only VCS | Delphi `repo_*` | Delphi `repo_*`, or a native read-only equivalent the probe shows |
   | Delphi reads | `READ_ONLY_TOOLS` | `READ_ONLY_TOOLS` |

4. **Generated files.** A generated worker file for any host must not deny or omit a floor capability that the host can grant. A drift test fails when one does.

## 6. P: reads resolve in the caller's worktree (amends `specs/135` §20.6, §21 item 3)

1. **The parameter.** `ask_family`, `request_review`, `specs_show` and the `repo_*` tools take an optional `worktree` (an absolute path). It is accepted only when all three hold:
   - its canonical path (symlinks resolved) is a directory;
   - its git common directory equals the registered project's;
   - it is listed in that project's worktrees.

   Otherwise the call is refused with `worktree_not_of_project` before anything is spent. With no parameter, behaviour is as today.
2. **Resolution.** Once accepted, `HEAD`, `context_pointers`, the diff's base and head, and the read-only copy are all resolved in that worktree. Every guarantee of `specs/135` §21 item 3 holds unchanged: committed inputs only, pinned commit IDs, the secret list, the rubric rules and the path gate.
3. **Remote-tracking bases.** A `diff` base may name `<remote>/<branch>` or `refs/remotes/<remote>/<branch>` for a remote configured in the project. It is resolved locally to a commit ID once, pinned, and never fetched. The receipt records the name and the ID, and the answer says "base as last fetched".
4. **Spec reads name their source.** `specs_show` answers name the tree and commit they read, so a caller can see a read of the registered root rather than its own worktree.
5. **Guidance.** The host `delphi` skill and the worker wrapper tell callers to pass `worktree` when they work in one.

## 7. V: version skew (extends `specs/074` §12)

1. **The versions:**
   - the installed program;
   - each connected host's Delphi plugin, read as `specs/074` §12 reads it;
   - when the registered project is a Delphi source checkout, the checkout's version and commit.
2. **Reporting.** `delphi doctor` always reports them. When any differ, the session-start brief adds one fixed line within its budget: `Delphi versions differ: program <v>, <host> plugin <v>[, this checkout <v> at <short>]. Run delphi update; specs/157 §7 says which files to trust.`
3. **Which artefact decides, during skew:**
   - Runtime enforcement (cards, approvals, merge refusals, hooks, tool behaviour) belongs to the installed program, because it is what runs.
   - When a role, skill or rule is being changed in a Delphi checkout, the branch's `agents/`, `skills/` and `memory/` files are the text under change. A served pack is the installed release's, and its header says so.
   - A Delphi checkout's repository gates run from the checkout's own build, as its gate block says. A lint failure from the installed program that the checkout's build does not reproduce is reported as skew, not as a gate failure. A checkout failure is never excused by the installed program passing.
   - Worker and hooks files are the installed plugin's. `delphi connect <host> --update` refreshes them (`specs/074` §12).
4. **The version line.** A pack header's `delphi_version` reports the serving program's real version.

## 8. B: one build-slot register (amends `specs/135` §23)

1. **One record.** The register of `specs/135` §23 (`delphi forge slot take|renew|release|status`) is the only build-slot record. A hand-edited slot file stops counting when the overlap of `specs/135` §23.2.7 item 7 ends (OD-6).
2. **Hosts.** Every host and session takes, renews and releases slots through that command, so the rule is the same on any host. No host keeps slot state of its own.
3. **Visibility.**
   - The forge block of the session-start brief (`specs/135` §16.2) gains one line from the register: the band, and slots used against capacity.
   - After the overlap, `delphi doctor` warns when a legacy slot file is present in the workspace or the project root.
4. **Scratch homes.** A session run with a scratch `--home` counts against the same machine-wide register (`specs/135` §19.2).

## 9. N: notifications and counted spec reads (amends `specs/087` §14.5)

1. **Notifications.** For a `host-notice` turn on a probed host, the prompt hook prints one fixed line: `Delphi: this turn is a host notification, not the operator. Message the operator only if it changes something they wait on or must act on (a result they asked for, a failure that needs them, a question only they can answer); otherwise fold it into your next status (specs/087 §14.4).` This replaces `specs/087` §14.5's `UserPromptSubmit` "unchanged" for these turns only.
2. **Spec reads.** Host sessions and workers read specs with `specs_show`, with a `label` (the slice, branch or task key) and `worktree` when they have one. A raw file read of `specs/` stays allowed, since refusing it would break parity, but it is uncounted. Read reports say counts cover `specs_show` only (OD-5).

## 10. Authority and trust

- Every hook output added here is fixed text or validated fields, and every hook still exits 0 and blocks nothing (`specs/105` §2, §8).
- The origin classifier and the subagent-mismatch check only reduce or annotate advice. Neither is provenance, and no gate reads either.
- The `repo_*` tools and the `worktree` parameter read only inside the registered project's own worktrees, keep the confinement and secret filtering of `specs/135` §21, and never fetch or write.
- The scribe protocol records attribution. It grants no write and moves no approval.
- Skew reporting changes no gate. The installed program still enforces.

## 11. Acceptance criteria (each with its test, `specs/133`)

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | On each probed host's fixtures, a notification, a subagent result and a relay turn that contains `@architect` print no routing line; the same text as an operator turn prints today's line; a partial marker prints nothing | `host_hooks::tests::origin_gates_routing_advice` |
| AC-2 | A marker appearing after the first line, or quoted mid-prompt, does not change the origin; a host field overrides markers | `host_hooks::tests::origin_matches_structure_at_start_only` |
| AC-3 | The nudge counter and the marker's `prompts` skip non-operator turns | `host_hooks::tests::counts_only_operator_turns` |
| AC-4 | A source scan shows the origin is not written to any record read by merge, card or approval code | `host_hooks::tests::origin_is_never_provenance` |
| AC-5 | `forge finish --body` writes the author/scribe line from the trailers; preflight warns, without refusing, on a frontmatter mismatch | `finisher::tests::scribe_line`, `forge_preflight::tests::author_mismatch_warns` |
| AC-6 | A subagent start labelled X running as `delphi:Y` gets the fixed mismatch line; X equal to Y gets none; a host without both fields gets none | `host_hooks::tests::subagent_label_mismatch_line` |
| AC-7 | No generated worker file, on any host, denies a floor capability the host can grant | `mcp_hosts::tests::worker_files_keep_the_read_floor` |
| AC-8 | `repo_diff` and friends refuse options, a ref with `..` outside validation, a path outside the tree and any write; run with no pager, hooks or system config; filter a listed secret file | `repo_tools::tests::confined_and_read_only` |
| AC-9 | `worktree` accepted for a worktree of the registered project; refused for another repository, a symlink escaping it, or a path not in the project's worktree list, before anything is spent | `ask_family_worktree_must_belong_to_project` |
| AC-10 | Pointers and `HEAD` resolve in the accepted worktree; §21 item 3's `uncommitted` and secret rules still apply there | `ask_family_resolves_in_caller_worktree` |
| AC-11 | `origin/main` as a base resolves locally, is pinned, triggers no fetch (a runner that fails on network), and the receipt names ref and ID | `ask_family_accepts_remote_tracking_base_without_fetch` |
| AC-12 | Doctor lists program, plugin and checkout versions; the brief prints the skew line only on a difference; the pack header carries the program's real version | `doctor::tests::version_skew`, `host_hooks::tests::skew_line`, `mcp_packs::tests::header_version_is_real` |
| AC-13 | The brief's forge block shows the register's band and slots; doctor warns on a legacy slot file after the overlap | `host_hooks::tests::forge_block_shows_slots`, `doctor::tests::legacy_slot_file_warns` |
| AC-14 | The notification line is fixed text, printed only for `host-notice` on probed hosts | `host_hooks::tests::notice_line_fixed_and_gated` |
| AC-15 | Generated docs, catalog and ecosystem files are current | `cargo test -p delphi --test docs` |

## 12. Verification Plan

- Unit tests as listed in §11.
- O0 commits real hook-input fixtures per host: operator turn, notification, subagent result, relay.
- After O1, a live check on each probed host records whether the routing advice disappears for non-operator turns.
- Gates: the project's gate block (`cargo test`, `cargo clippy`, `delphi lint`).

## 13. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this spec | none | 1-2 |
| O0 | per-host prompt-hook and subagent-start fixtures | none | 2-3 |
| O1 | origin classifier, routing gate, operator-only counts, §9 item 1 line | 1-4, 14 | 5-7 |
| A1 | scribe trailers, body line, preflight warning, mismatch line, skill text | 5, 6 | 3-5 |
| F1 | floor table, generated worker files per host, drift test | 7 | 3-4 |
| F2 | `repo_*` read tools | 8 | 5-8 |
| P1 | `worktree` parameter, remote-tracking bases, `specs_show` source line | 9-11 | 5-7 |
| V1 | skew detection, brief line, doctor, pack version, guidance | 12 | 4-6 |
| B1 | brief slot line, legacy-file warning, guidance | 13 | 2-3 |

Total about 30 to 45 hours. If 0.7.6 cannot carry all of it, the recommended order is O0, O1, F1, P1; the rest follow. A change to `AGENTS.md` for §4 is gate-changing and merges at a terminal.

## 14. Required review

- **Required now:** a cross-family `red-team` read of this text (`specs/153`), recorded in `reviewed_by` and bound to the text it read.
- **Approval:** because the spec number is above `specs/134`, approval needs a Council record, a witnessed Panel record, or the operator's own waiver quoted in `approved_by` (GOVERNANCE §1.3).

## 15. Decisions for the operator

| # | Decision | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Scribe protocol or a `specs/**` write grant for spec authors | Scribe everywhere. A grant only on a host that enforces path-scoped writes natively, by probe |
| OD-2 | A marker-free prompt on an unprobed host | Route as today. Marker-matched turns still get no advice |
| OD-3 | Read-only version control through Delphi tools, or only host shell patterns | Delphi `repo_*` as the floor; native equivalents where probed |
| OD-4 | Remote-tracking bases | Resolve locally and pin; never fetch |
| OD-5 | Count raw spec file reads through a pre-tool hook | No: guidance only (a hook on every read costs time on every read) |
| OD-6 | When the legacy slot file stops counting | The release after `specs/135` A9-L1 ships |
| OD-7 | Print the notification line, or nothing | Print it, on probed hosts only |

## 16. What is not verified

- Whether any host's prompt-hook input carries a source field. O0 settles this per host.
- The exact structural markers each host uses for notifications and subagent results.
- Whether every host's subagent-start input carries both the task description and the subagent type.
- That the code paths cited from other specs (the prompt hook's routing paths, `WORKER_ROLES`, `resolve_pointer`, `READ_ONLY_TOOLS`, the forge register) are where those specs say; none was read in code for this draft.
- That the machine-wide register of `specs/135` §19.2 is shared by scratch homes.
- Whether a Copilot CLI, agy or Codex worker can be given the native read floor; their adapter rows wait on probes.
- The hour estimates.
