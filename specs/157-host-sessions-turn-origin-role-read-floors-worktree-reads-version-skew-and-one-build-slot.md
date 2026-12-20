---
id: spec-157-host-sessions-turn-origin-role-read-floors-worktree-reads-version-skew-and-one-build-slot
title: "157: Host sessions: who is speaking at the prompt, a read floor for every role, reads in the caller's worktree, version skew, and one build-slot register"
author: architect
timestamp: "2026-12-19T00:00:00Z"
status: draft
reviewed_by: []   # cross-family red-team reads: t_0017 read revision 1 (changes, three P0s); t_0018 read revision 2 (changes, three new P0s); t_0019 read revision 3 (changes, no P0, six P1 and one P2); t_0020 read revision 4 (changes, no P0, four P1 and one P2); t_0021 read revision 5 (changes, no P0, three P1 and one P2); revision 5a answers t_0021 without a further read, unless the operator asks for one (specs/153)
source_type: internal_generated
confidence: low   # code paths are cited from the specs that own them, not read in code; host behaviour is from one host and one plugin release
source_mission: 2026-12-19-host-parity
tags: [spec, hosts, hooks, workers, tools, forge, attribution, version-skew]
---

# Spec 157: Host sessions: turn origin, read floors, worktree reads, version skew, one build-slot register

> **Status: draft.** Nothing here takes effect until the operator approves it.
> **Release:** 0.7.6. **Author of record:** `architect`. **Scribe:** `orchestrator` (§4).
> **Amends:** `specs/105` §4 (the prompt hook), `specs/087` §14.5 (its `UserPromptSubmit` row), `specs/106` §4 item 4 and `specs/126` §3 (worker tool policy), `specs/135` §20.6, §21 item 3 and §23 (cross-family reads, build slots). **Extends:** `specs/074` §12, `specs/110`.
> **Revision 2 (2026-12-19)** answered cross-family red-team read t_0017.
> **Revision 3 (2026-12-19)** answers read t_0018 by narrowing, not adding:
> - skew is reported only, and every gate failure blocks (§7);
> - the read boundary is the project, read from committed objects only (§6);
> - `unknown` turns get nothing (§3);
> - attribution receipts are advisory (§4);
> - an `unavailable` capability carries a probe record and marks the worker `degraded` (§5);
> - after the cutover, Delphi never ignores a live legacy slot entry (§8).
>
> **Revision 4 (2026-12-19)** answers read t_0019 (no P0):
> - reads stay inside the caller's own read scope (§6 item 2);
> - a receipt names the commit it compared (§4 item 2);
> - mappings bind to the running host version (§3 item 2);
> - floor probes run per distinct worker policy (§5 item 2);
> - the slot cap is guaranteed among managed admissions only, and a legacy overrun is detected (§8 item 3);
> - the `repo_*` tools ship with the §6 resolver in one slice (§13);
> - tags are peeled and targets checked (§5 item 3, §6 item 1).
>
> **Revision 5 (2026-12-19)** answers read t_0020 (no P0):
> - every source of a read passes the caller's scope: default `HEAD`, both diff endpoints, each path (§6 item 2);
> - the live probe identifies the serving executable, never a command name (§3 item 2);
> - over cap counts total occupancy, and managed admission pauses at capacity (§8 item 3);
> - attribution diffs are redacted or withheld (§4 item 2);
> - F2 refreshes the floor probes before advertising `repo_*` (§5 item 4).
>
> **Revision 5a answers t_0021** (no P0):
> - a caller limited to some paths must name its paths (§6 item 2);
> - replacing the executable before the first probe is a stated residual (§3 item 2);
> - a receipt field that cannot be shared is left out (§4 item 2);
> - AC-18's fixture is at capacity.

## 1. Scope and objectives

**The operator's words (2026-12-19, verbatim):** "yeah draft a spec and make sure to inly include instructions relevant to all instances, not just this one". So every rule here holds for any Delphi install and any host CLI. Host names appear only in mapping rows and examples.

**Why.** One host session with an installed plugin release showed seven general gaps:

| # | Gap (general form) |
| :-- | :-- |
| G-1 | Hosts deliver subagent results, task notifications and other sessions' messages through the same prompt-submit hook as operator turns. Delphi's prompt hook then prints "The operator addressed …" and duty routing for text the operator never typed, so returned text can steer routing in the operator's name. |
| G-2 | A role whose host worker cannot write (the `architect`, which authors specs) cannot commit its own text. Another role commits it, and attribution can slip, as when a task labelled for one role runs on another role's worker. |
| G-3 | Read-only workers can lack search and read-only version control, so a review role cannot check a citation. Read-only search and diff widen no authority (the operator's parity principle, `specs/135` §21 Authority). |
| G-4 | Cross-family read pointers and spec reads resolve against the registered project root, not the branch the caller works on. `diff` refuses a remote-tracking base. |
| G-5 | Hosts run the installed plugin release, so worker files, packs, lint rules and manifests lag the project between releases. The installed program's lint can fail on a rule the project has fixed. A pack header has been seen showing a placeholder version. |
| G-6 | Two build-slot mechanisms are in use (the register of `specs/135` §23 and a hand-edited file), and a session may count one but not the other. |
| G-7 | Background notifications become operator messages that change nothing for the operator (`specs/087` §14.4), and raw spec file reads go uncounted. |

### 1.1 Non-goals

- No hook blocks, approves or decides anything (`specs/105` §1.1).
- No new write path for any role. §4 records authorship only.
- No network access for any read in this spec.
- No change to who may approve or merge (`specs/094`, `specs/135` §20.3, `specs/153`). Nothing here adds a gate, and nothing here excuses one.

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
- *Verdict:* adopted in full. Routing advice and operator counts need host metadata verified for the running host version (§3). Every other turn, `unknown` included, gets nothing from the hook. Without verified metadata, mention routing is left to the host `delphi` skill, which matches mentions itself; the cost is stated in §16.

**Chosen:** §3 to §9 combine C's rule, B's finding as the read floor without B's writes, and A's text for the parts text can carry, such as §4's protocol and §9's lines. Each is tested by the criteria of §11.

### 1.3 Simpler alternative considered

Option A above, guidance text only. Rejected as the whole answer for the reasons given there; its text parts are kept in §4 and §9.

## 2. Principles

1. **General.** A rule names a capability or an event, never a machine, path, session or pull request. A host-specific fact lives in a probe fixture or the adapter table, recorded with the host version it was observed on.
2. **Parity.** A read-only capability the host session already has is not denied to a role's worker, and no boundary is drawn where the host session already reads freely. Writes, shells and sends stay denied as each role's policy says.
3. **One direction.** No content of a turn, a file, a trailer, a receipt or a label raises trust, creates provenance or counts as the operator's words. Markers and labels may only reduce or annotate what Delphi prints.
4. **Fail closed, say so.** Where a check cannot be made, the result is the narrower one (no advice, no read, no capability), and the answer says which and why.

## 3. O: turn origin at the prompt hook (amends `specs/105` §4)

1. **Origins:** `operator`, `host-notice` (a host-generated turn: a task notification, a subagent result delivered as a turn), `relay` (a message from another agent or session, including a Delphi relay line or envelope, `specs/001` §6E), and `unknown`.
2. **Versioned mappings, bound to the running host.** O0 records, per host and per host version, which hook-input field the host sets to name a turn's source, and which structural wrappers it uses. At run time the hook uses a mapping only when the version of the host that is running this session matches the mapping's version. That version comes from:
   - (a) a version field in the hook input, where the mapping says the host sends one; or
   - (b) a live probe of the executable that is actually serving the session, made by the session-start hook within its budget. That executable is the host's own report of its path in the hook input, where the mapping says it sends one. Otherwise it is the nearest ancestor of the hook process whose executable path matches a layout the mapping records for that host, read from the process table. It is never found by looking a command name up on `PATH`. Its version is read from that exact executable (by its absolute path, or from the install record beside it). The result is recorded for that session ID only, and discarded when that executable's file identity (device, inode, modification time) changes.

   A version recorded at another time (by `delphi doctor` or `specs/074` §12) is never used for this. Any of these makes every turn `unknown`: a missing or unreadable version; a version with no mapping; a changed executable; a serving executable that cannot be identified (no candidate, more than one, or an unreadable process table).

   **Stated residual.** A path names an install location, not the running image. If the file is replaced after the session starts and before the first probe, the probe reads the new file's version, and the hook may use the wrong mapping. The cost is at most one wrong advisory line, or a missing one, because no gate reads the origin (item 6). Where the host sends its version in the hook input (a), that version is used, and the residual does not arise.
3. **Precedence: any non-operator signal suppresses.** A turn is `operator` only when all three hold:
   - the current mapping's field is present, well formed and names the turn as typed by the user;
   - no wrapper of the mapping and no Delphi relay header matches at the start of the prompt (the first non-blank line, within the first 4 KiB);
   - nothing else in the input contradicts it.

   A matching wrapper or relay header gives `host-notice` or `relay`, whatever the field says. Anything else is `unknown`. Text never makes a turn `operator`.
4. **Output.** `operator` gets today's lines (`specs/087` §14.3 item 4.6). `host-notice` gets only §9 item 1's line. `relay` and `unknown` get nothing.
5. **Counts.** The `specs/105` §5 item 4 nudge counter and the session-end marker's `prompts` count only `operator` turns. Where no mapping is current they count none, and the marker records `prompts: unverified`.
6. **Never authority.** The origin selects which fixed text the hook prints, or none. It is not stored as provenance, not read by any gate, merge, card, send or approval, and not shown as "the operator said". An `operator` turn approves nothing by being classified (charter §1.1).
7. **Budget.** `specs/105` §2's 150 ms target and 2 s deadline hold. Past the deadline the hook prints nothing.

## 4. A: authorship when a role cannot write

**The choice.** *(a) A scribe protocol*, which needs no new permission on any host, or *(b) a write grant scoped to `specs/**`*. Not every host can enforce a path-scoped write in a worker definition (plugin agents ignore `permissionMode` and `hooks`, `specs/126` O-3), Delphi's hooks never block, and approval lines belong to the session holding the operator's turn (`specs/135` §20.3). **Recommended: (a).** (b) only on a host that enforces path-scoped writes natively, shown by probe (OD-1).

**The protocol (any role, any host). All of it is advisory:**

1. **Labels.** A `Scribe:` line in the status block, the commit trailers `Author-Of-Record: <role>` and `Scribe: <role>`, and one pull-request body line. These are labels, never evidence on their own.
2. **Receipt.** Where the host fires a subagent-stop event, the hook writes an attribution receipt of fixed fields:
   - the host's run id for the subagent (or the event id where no run id is sent);
   - the role resolved from the subagent type, never from the task label;
   - the stop time;
   - the SHA-256 of the returned bytes.

   At the scribe's request, `forge finish --body` adds:
   - the artifact path;
   - the SHA-256 of the artifact block the scribe names in the returned bytes;
   - `committed bytes match: yes|no`, with the full commit ID that was compared;
   - a link to, or an inline copy of, the full diff between the returned artifact and the file at that commit ID, pinned to that ID, for review. No line count stands in for the diff. The secret list and redactor of `specs/135` §21 item 3, and the rules for where the diff is going (the pull-request body, a linked copy), are applied to both the inline and the linked diff before either is written. A diff, or any part of one, that cannot be shared under them stays local in the workspace, and the line says `diff: withheld (<reason>)`.

   Every other outbound field passes the same rules: the artifact path, the run ID, the commit ID, each SHA-256 and the `committed bytes match` bit. A field that cannot be shared is left out, never replaced by a digest. When the artifact or its diff is withheld, its hashes and the match bit are left out too, because a digest can confirm a guess about the withheld content. The full receipt stays local.

   When the file changes in a later commit, the line reads `stale: compared at <id>` until the scribe asks again.

   Anything missing makes the line `attribution: unverified`.
3. **Scribe edits.** These are listed under "Scribe changes", and the diff shows them. The operator or a reviewer judges a substantive edit; nothing decides it automatically.
4. **Approval is untouched.** Labels and receipts are read by no gate, merge or approval code. Approval is the operator-turn session's own record (`specs/135` §20.3), checked as `specs/153` says. This spec adds no approval check and claims none.
5. **Mismatch line.** When a subagent-start hook sees a task description whose leading display name resolves (through the theme resolver) to role X, while the subagent type is `delphi:<Y>` with X not equal to Y, it adds one fixed line: `This task was labelled for <X> but runs as <Y>: answer as <Y> and say so.` Only where the current mapping (§3 item 2) shows both fields.

## 5. F: a read-only tool floor per role (amends `specs/106` §4 item 4, `specs/126` §3)

1. **The floor, for every role on every host:**
   - read a file; list or glob paths; search file contents;
   - read-only version control over committed history (log, diff, show);
   - Delphi's `READ_ONLY_TOOLS`.

   Working-tree status and blame are native-only, where a host has them; Delphi provides neither (OD-3). Write, edit, shell and send tools stay as each role's policy says (`specs/126` §3.1).
2. **Per-host state.** For each host, role and floor capability, the adapter table (`specs/110`) records one state:
   - `native`: the host's own tool, with a probe record;
   - `delphi`: a tool of item 3;
   - `unavailable`: with a probe record naming the reason.

   On every host that loads Delphi's server, `READ_ONLY_TOOLS` are `delphi`, never `unavailable`, and so are the tools of item 3 once slice F2 has merged. Before F2, no adapter row or generated file names them. A generated worker file never denies a `native` or `delphi` capability. Probes run per host and per distinct generated tool policy, so every distinct set of allowed and denied tools across the roles on that host gets its own record. A worker with any `unavailable` capability, a worker with no floor capability at all, and a worker whose policy has no probe record are each reported as `degraded`, never as meeting the floor, and the wrapper names what the worker lacks.
3. **Delphi's read-only git, an isolated object reader.** `repo_log`, `repo_diff` and `repo_show` are added to `READ_ONLY_TOOLS`. They read only git objects in the registered project's common directory, at IDs pinned as §6 says. Required:
   - **No helpers, no config.** No repository, global or system git configuration is honoured. No filter, textconv, external diff, fsmonitor, hook, pager, credential helper or `GIT_*` variable takes effect. Objects are read in process; where a child process is used, its environment is cleared, every configuration source is disabled, and it runs in Delphi's sandbox with no network and a read-only view (OD-4).
   - **No alternates.** A repository using alternates is refused with `alternates_unsupported` unless every alternate resolves inside the project's own common directory.
   - **No network, no writes.** Nothing fetches; nothing writes refs, the index, objects or a tree.
   - **Refs.** Only `HEAD`, `refs/heads/*`, `refs/remotes/*` and `refs/tags/*` are accepted, each resolved once to a full object ID. A tag is peeled to the commit it names. A ref whose final target is not a commit (a tree, a blob, or a tag of either) is refused as `not_a_commit`. Revision expressions (`..`, `^`, `~`, `@{…}`, `:`) are refused. A range is built by Delphi from two resolved IDs. A ref that does not resolve locally is `ref_not_local`, with nothing fetched.
   - **Literal paths.** Paths are literal, never parsed as options, with no pathspec magic. Options come from a fixed set per tool.
   - **Disclosure.** The secret list and redactor of `specs/135` §21 item 3 apply to every output: diff hunks, file lists, log entries, commit messages, `show` bodies and error text. A listed path's content is withheld, and output is capped.
4. **Ordering.** The first callable `repo_*` tool ships in slice F2 together with §6's resolver and caller-scope check. The slice merges only with AC-10 to AC-15, AC-20's scope part and AC-22 passing. It must also refresh the AC-8 and AC-9 probe records for the `repo_*` tools, on every host and every distinct policy, before any generated file or adapter row advertises them. No earlier slice advertises `repo_*`.

## 6. P: reads name a branch of the project (amends `specs/135` §20.6, §21 item 3)

1. **The boundary is the project.** `ask_family`, `request_review`, `specs_show` and the `repo_*` tools take an optional `worktree` or `branch`.
   - A `worktree` must be listed in the registered project's common directory. It is used only to read that worktree's `HEAD` from the common directory's own records, never from files in the worktree.
   - A `branch` must be a ref in the allowed namespaces of §5 item 3.
   - Anything else is refused as `not_of_project` before anything is spent. Naming both `worktree` and `branch` is refused as `ambiguous_target`.
2. **Why not a per-session grant (the sibling-worktree objection, weighed).** Every worktree of a project shares one object store and one set of refs. The host session can already read all of them with its own tools (`git log` and `git show` on any branch, or a plain file read of a sibling worktree). A grant that lets a session read only its own worktree's commits through Delphi would deny nothing the session cannot read directly. It would add a binding to protect, and it would be security theater (§2 item 2). What matters here is that a read stays inside the project, never runs a helper or reaches the network, and comes from committed objects. §5 item 3 and this section enforce exactly that. Uncommitted files in a sibling worktree are never read through Delphi.

   **The caller's own scope still applies.** That argument holds for a caller whose own reach covers the project, not for one whose reach is narrower. So Delphi checks the caller before resolving or forwarding anything. Where Delphi holds a narrower read scope for the caller (a role's `read` scope in a daemon seat, or an app or bridge key's grant), every source a call would read must pass it before anything is read, spent or forwarded:
   - the selected `worktree` or `branch`, or, with neither, the registered root's `HEAD` and the branch it names (a detached `HEAD` fails a scope that limits refs);
   - both endpoints of a diff, base and head;
   - each requested path and `context_pointers` entry;
   - the effective path set of every tool. A caller limited to some paths must name its paths for `repo_log`, `repo_diff` and `repo_show`, each one inside its scope, and the output covers only the named paths. A call without paths from such a caller is refused as `paths_required`.

   If any one fails, the whole call is refused as `outside_caller_scope`, naming the source that failed.

   A cross-family seat receives only what its caller selected, inside the caller's scope and the disclosure consent of `specs/135` §21 (OD-A8-2). Delphi forwards nothing its caller could not read itself.

   Where Delphi cannot tell a host worker from its session, the session's scope applies. The read floor of §5 makes reading the project part of every role's scope there.
3. **Committed objects at pinned IDs only.** The named ref (or the worktree's `HEAD`), and a diff's base and head, are each resolved once to commit IDs. Every read is from objects at those IDs, so no working-tree path, symlink or rename can redirect it. All of `specs/135` §21 item 3 holds: pinned IDs, the secret list and the rubric rules.
4. **No live dirty-state claim.** Delphi says nothing about uncommitted changes. A pointer whose path is absent at the pinned commit is refused as `not_at_commit`, naming the commit. This replaces `specs/135` §21 item 3's `uncommitted` refusal for asks that name a `worktree` or `branch`. Whether a file is dirty is the host's own status tool's to say (§5 item 1).
5. **Omission is said.** Without `worktree` or `branch`, reads come from the registered root's `HEAD`, and the answer says `read from the registered root at <commit>; name a worktree or branch to read another`.
6. **Remote-tracking bases.** These are allowed under item 1. They are resolved locally, pinned and never fetched. The receipt records the name and ID, and the answer says "base as last fetched".
7. **Spec reads name their source.** `specs_show` answers name the ref and commit they read.

## 7. V: version skew, reported only (extends `specs/074` §12)

1. **The versions:** the installed program; each connected host's Delphi plugin (`specs/074` §12); and, when the registered project is a Delphi source checkout, the checkout's version and commit.
2. **Reporting.** `delphi doctor` always reports them. When any differ, the session-start brief adds one fixed line within its budget: `Delphi versions differ: program <v>, <host> plugin <v>[, this checkout <v> at <short>]. Run delphi update.` A pack header's `delphi_version` is the serving program's real version.
3. **No outcome is excused.** A gate failure blocks, whichever program produced it: the installed program, the checkout's build or a host's plugin. Skew is shown beside the failure, naming the versions. Only the operator decides to proceed, as with any failed gate. Delphi never reclassifies a failure as skew.
4. **What each artefact is.** Runtime enforcement belongs to the installed program. Worker and hooks files are the installed plugin's (`delphi connect <host> --update`). When a role, skill or rule is changed in a Delphi checkout, the branch's files are the text under change, and the pack header says a served pack is the installed release's.

## 8. B: one build-slot register (amends `specs/135` §23)

1. **One record.** The register of `specs/135` §23 (`delphi forge slot take|renew|release|status`) is the only slot record Delphi writes. Every host and session uses that command, and no host keeps slot state of its own.
2. **Machine-wide.** The register is in the machine directory of `specs/135` §19.2, shared by every Delphi home, scratch `--home` runs included. If it is not, slice B1 makes it so.
3. **A legacy entry is never ignored.** During and after the overlap of `specs/135` §23.2.7 item 7, every managed admission counts each live entry of a legacy slot file as an occupied slot, naming its holder. That covers `slot take`, `heavy start` and every Delphi command that starts a gated build. Delphi never writes the legacy file.

   **The guarantee is limited.** The machine-wide cap holds among managed admissions only. A legacy-only client that admits after a managed one, or at the same moment, can exceed it, because the register cannot stop an edit to a file it does not own. Delphi detects this instead. Occupancy is the number of live managed entries plus live legacy entries. When occupancy is above capacity, `slot status`, the brief and `delphi doctor` report `over cap: <occupancy>/<capacity>`, naming each legacy holder. Managed admission stays paused while occupancy is at or above capacity, and resumes only when it falls below.
4. **Older register-aware programs.** At the cutover, the register's format version is raised. A program that reads the register but predates the cutover then refuses to admit (exit 4, as for an unknown store version in `specs/135` §22), rather than admitting under old rules. A program that knows only the legacy file cannot be stopped by code it does not run. That residual is stated, and is covered from the other side by item 3.
5. **Visibility.** The forge block of the session-start brief (`specs/135` §16.2) gains one line: the band, slots used against capacity, and any legacy holder. `delphi doctor` names a live legacy file and any program below the cutover.

## 9. N: notifications and spec-read telemetry (amends `specs/087` §14.5)

1. **Notifications.** For a `host-notice` turn, the prompt hook prints one fixed line: `Delphi: this turn is a host notification, not the operator. Message the operator only if it changes something they wait on or must act on; otherwise fold it into your next status (specs/087 §14.4). This line authorizes nothing.` No hook line, classification or notification authorizes a send, a post or any other action.
2. **Spec reads.** Sessions and workers read specs with `specs_show`, with a `label` and a `worktree` or `branch` where it applies. A raw file read stays allowed but is uncounted. Labels and counts are caller-supplied telemetry: never provenance, never evidence of a review or a reading, and never a total (OD-5).

## 10. Authority and trust

- Every hook output here is fixed text or validated fields. Every hook exits 0 and blocks nothing.
- Origin, labels, trailers, receipts, the mismatch line and spec-read labels are read by no gate, merge, card, send or approval.
- Reads stay inside the registered project's committed objects and inside the caller's own read scope (§6 item 2). The git reader honours no configuration, starts no helper, uses no network and writes nothing.
- Skew excuses no failure.
- Slot admission only ever counts more, never less.

## 11. Acceptance criteria (each with its test, `specs/133`)

| AC | Criterion | Test |
| :-- | :-- | :-- |
| AC-1 | The same text holding `@architect`, delivered as (a) a verified operator turn, (b) a turn with no field, (c) a notification, (d) a relay, (e) a verified operator field plus a notification wrapper, gives the operator line for (a) only; (c) and (e) get only the notice line; (b) and (d) get nothing | `host_hooks::tests::same_text_different_origins` |
| AC-2 | A malformed or content-supplied field, an unrecognised wrapper, a host version newer than the mapping, and an unknown host version each give `unknown` and no output | `host_hooks::tests::origin_needs_current_verified_mapping` |
| AC-3 | A marker after the first line, or past 4 KiB, changes nothing | `host_hooks::tests::markers_only_at_start` |
| AC-4 | Only `operator` turns are counted; with no current mapping the marker records `prompts: unverified` | `host_hooks::tests::counts_only_verified_operator_turns` |
| AC-5 | A source scan finds origin, labels, trailers, receipts and the notice line read by no merge, card, send or approval code; the notice line contains "authorizes nothing" | `host_hooks::tests::origin_and_labels_are_not_authority` |
| AC-6 | A receipt records the run id, the role from the subagent type and the SHA-256 of the returned bytes; `forge finish --body` shows the artifact hash, `committed bytes match` with the commit ID compared, and the full diff pinned to that ID; after a later commit to the file the line reads `stale: compared at <id>`; a diff holding a planted secret is redacted both inline and in the linked copy; a diff that cannot be shared is kept local, and the line reads `diff: withheld (<reason>)`; with the artifact withheld, a scan finds no artifact path, hash or match bit in the pull-request body or in the linked copy; a trailer with no receipt, and a committed file differing from the returned artifact, show `unverified` and `match: no` with the diff | `host_hooks::tests::attribution_receipt`, `finisher::tests::receipt_match_and_diff` |
| AC-7 | The mismatch line appears only when X is not Y, and only where the current mapping shows both fields | `host_hooks::tests::subagent_label_mismatch_line` |
| AC-8 | For every host, role and floor capability the state is `native` or `unavailable` with a probe record, or `delphi`; `READ_ONLY_TOOLS` (and `repo_*` once F2 has merged) are `delphi` on every host loading Delphi's server; a fixture marking them `unavailable` fails; no row names `repo_*` before F2; a worker with any `unavailable` capability, one with no floor capability at all, and one whose policy has no probe record are each reported `degraded` | `mcp_hosts::tests::read_floor_states_are_complete_and_honest` |
| AC-9 | Per host and per distinct generated tool policy, a probe record shows a worker with that policy calling each `native` and `delphi` capability and getting data; a policy with no record fails the test | `mcp_hosts::tests::floor_probe_records_per_policy` (fixtures from O0/F1) |
| AC-10 | Hostile-repository fixtures (repo config with textconv, filter, external diff, fsmonitor, pager, hooks; `GIT_*` set; alternates outside; a credential helper): no helper runs (a marker file stays absent), no configuration takes effect, alternates are refused, nothing is written | `repo_tools::tests::hostile_repo_runs_nothing` |
| AC-11 | Revision expressions, refs outside the namespaces, options in a path, pathspec magic and `..` paths are refused; a missing local base is `ref_not_local` with no connection attempted (a runner that fails on any connection) | `repo_tools::tests::refs_paths_and_no_fetch` |
| AC-12 | A secret marker in a listed file's diff, a commit message, a log path and a git error never appears in output | `repo_tools::tests::disclosure_covers_history_and_errors` |
| AC-13 | A `worktree` not listed in the project's common directory, a ref outside the namespaces, and another repository's path are refused `not_of_project`; a sibling worktree of the project resolves to its committed `HEAD` only, and an uncommitted file in it is never returned | `ask_family_reads_project_commits_only` |
| AC-14 | After resolution, a symlink, a rename or a moved ref changes no byte read; a pointer absent at the pinned commit is `not_at_commit`; a call with neither parameter carries the omission line | `ask_family_pinned_objects_not_at_commit_and_omission` |
| AC-15 | `origin/main` as a base is pinned with its name and ID and fetches nothing; `specs_show` names ref and commit | `ask_family_remote_base_without_fetch`, `mcp_host::tests::specs_show_names_source` |
| AC-16 | Doctor and the brief report skew; the pack header carries the real version; a gate failure from the installed program, from the checkout build and from each with the other passing is reported as blocking in every case, with skew shown beside it | `doctor::tests::version_skew`, `gate_report::tests::skew_never_excuses_a_failure` |
| AC-17 | Two processes from two homes (one a scratch `--home`) and two host IDs race for the last slot: exactly one wins | `forge_slot::tests::last_slot_race_across_homes_and_hosts` |
| AC-18 | Mixed admission: at capacity 1, with one live legacy entry and no managed entry (occupancy at capacity), `slot take`, `heavy start` and a gated build all wait, during and after the overlap, naming the holder; a program at the pre-cutover register version refuses to admit (exit 4) after the version is raised; the brief shows band, slots and legacy holder | `forge_slot::tests::mixed_old_new_admission`, `host_hooks::tests::forge_block_shows_slots` |
| AC-19 | Generated docs, catalog and ecosystem files are current | `cargo test -p delphi --test docs` |
| AC-20 | Scope: an unrestricted parent session reads a sibling branch's committed file; a caller whose held scope excludes that branch gets `outside_caller_scope` with nothing read; a cross-family ask from that caller naming it is refused before anything is sent; with no selector, a registered-root `HEAD` on an excluded branch, and a detached `HEAD` under a ref-limited scope, are refused; a diff with an allowed head and an excluded base is refused, naming the base; a path outside a path-limited scope is refused, naming it; for a caller limited to some paths, a pathless `repo_diff`, `repo_log` and `repo_show` between allowed refs, over a range that changes one file inside the scope and one outside it, is refused as `paths_required`, and the same call naming the in-scope path shows only that file. Slots: a legacy entry first makes managed admission wait; a managed admission first, then a legacy entry, and a simultaneous pair, each pause the next managed admission; with capacity 3, two managed and two legacy entries report `over cap: 4/3`, naming both legacy holders, and managed admission stays paused at occupancy 4 and at 3, resuming only at 2 | `ask_family_respects_caller_scope_for_every_source`, `forge_slot::tests::legacy_orderings_and_occupancy` |
| AC-21 | A stale recorded host version that matches a mapping, while the live hook-input version or live probe does not, gives `unknown`; a changed executable identity discards the session's probe; a matching live version enables the mapping. Two installations: with two installs of one host at different versions, and `PATH` resolving to the one not serving the session, the probe reports the serving install's version, and no command-name lookup is made (a fake `PATH` entry that fails the test if run); with no identifiable serving executable (no candidate, two candidates, an unreadable process table) the turn is `unknown`; when the executable file is replaced between session start and the first probe, the probe records the replacement's version (the stated residual), and the only effect is which fixed advisory line the hook prints, or none (AC-5 shows no gate reads it) | `host_hooks::tests::mapping_binds_to_running_host_version`, `host_hooks::tests::probe_identifies_serving_executable` |
| AC-22 | An annotated tag resolves to its commit; a tag of a tree or a blob, and a ref naming a tree or a blob, are `not_a_commit`; `worktree` and `branch` together are `ambiguous_target` | `repo_tools::tests::tags_peeled_targets_checked` |

## 12. Verification Plan

- Unit and fixture tests as in §11.
- O0 commits real hook inputs per host and per host version: operator turn, notification, subagent result, relay, subagent start and stop.
- F1 commits a floor probe per host and per distinct worker tool policy.
- After O1, a live check on each probed host records that non-operator turns get no routing advice.
- Gates: the project's gate block. Every failure blocks.

## 13. Slices

| Slice | What | ACs | Hours |
| :-- | :-- | :-- | --: |
| S0 | this spec | none | 1-2 |
| O0 | per-host, per-version hook-input fixtures and mappings | none | 2-3 |
| O1 | origin rule with mappings bound to the running host version, serving-executable probe, operator-only counts, §9 item 1 line | 1-5, 21 | 6-8 |
| A1 | advisory receipts, finisher body lines, redacted or withheld diff, mismatch line | 6, 7 | 4-6 |
| F1 | floor states per host and per distinct policy with probe records, `degraded`, generated files (no `repo_*` yet) | 8, 9 | 5-6 |
| F2 | the isolated `repo_*` object reader and §6's resolver in one slice: project-bounded `worktree`/`branch`, caller scope on every source, tag peeling, pinned-object reads, `not_at_commit`, omission line, remote bases, `specs_show` source, and refreshed floor probes for `repo_*` before they are advertised | 8 and 9 (`repo_*` part), 10-15, 20 (scope part), 22 | 14-20 |
| V1 | skew reporting, real pack version, failures shown with skew | 16 | 2-4 |
| B1 | machine-wide register, legacy entries counted, over-cap detection, register version raise, brief line, race, mixed and ordering tests | 17, 18, 20 (slot part) | 4-6 |

Total about 38 to 55 hours. If 0.7.6 cannot carry all of it, the recommended order is O0, O1, F1, F2; then A1, V1, B1. B1 changes admission, so its slice merges at a terminal, as does any `AGENTS.md` change.

## 14. Required review

- **Required now:** a cross-family `red-team` re-read of this revision (`specs/153`). Reads t_0017 and t_0018 read revisions 1 and 2.
- **Approval:** because the spec number is above `specs/134`, approval needs a Council record, a witnessed Panel record, or the operator's own waiver quoted in `approved_by` (GOVERNANCE §1.3).

## 15. Decisions for the operator

| # | Decision | Recommendation |
| :-- | :-- | :-- |
| OD-1 | Scribe protocol, or a `specs/**` write grant | Scribe everywhere. A grant only where the host enforces path-scoped writes natively |
| OD-2 | Routing advice for turns of unverified origin | None from the hook. The host `delphi` skill still matches mentions |
| OD-3 | Delphi working-tree status or blame | No: native only |
| OD-4 | The git reader: in process only, or a sandboxed child as fallback | In process; a sandboxed child only where in process cannot serve a tool |
| OD-5 | Count raw spec reads through a pre-tool hook | No: guidance and telemetry only |
| OD-6 | When the register's format version is raised | At the release after `specs/135` A9-L1 ships |

## 16. What is not verified

- Which hosts set a prompt-source field that content cannot forge, and on which versions. Until one is verified, the hook gives no routing advice on that host, and mention routing rests on the host `delphi` skill alone.
- Whether each host sends its version or executable path in hook input, whether the serving executable can be identified from the hook's process ancestry on each host, and whether the probe fits the session-start hook's budget.
- The probe's stated residual (§3 item 2): an executable replaced before the first probe is read at its new version. This is accepted because only advisory text depends on it.
- For which callers Delphi holds a narrower read scope, and whether any host lets Delphi tell a worker from its session. Where none does, the session's scope applies (§6 item 2).
- Whether each host's subagent-stop input carries a run id and the returned bytes.
- Whether the git library in use can read objects with every configuration source disabled (F2's first task).
- That the machine directory of `specs/135` §19.2 is shared by scratch homes.
- That the code paths cited from other specs are where those specs say. None was read in code.
- That `specs/135` §22's exit 4 for an unknown store version fits the slot register's version raise.
- The hour estimates.
