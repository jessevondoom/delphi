---
id: spec-058-project-scopes-scaffolding-and-promotion
title: "058: Project scopes, scaffolding, indexes and promotion to shared memory"
author: architect
timestamp: 2026-10-30T00:00:00Z
status: approved   # approved and ratified by the operator on 2026-10-30; this spec is the explicit authorization to amend the project-clean rule in 006
approved_by: operator (2026-10-30)
governed_by: "GOVERNANCE.md"
review_rubric: "REVIEW.md"
source_type: user_ratified
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [spec, project, scopes, memory, context, index, promotion, onboarding]
---

# Spec 058: Project scopes, scaffolding, indexes and promotion to shared memory

> Approved and ratified by the operator on 2026-10-30. This spec refines workspace resolution and the project clean-repo rule in [`specs/006`](006-installer-and-updater.md), extends the scope routing in [`specs/004`](004-memory-and-coaching.md), and defines project-to-home promotion alongside [`specs/031`](031-layered-learning-and-training-mode.md), [`specs/052`](052-knowledge-status-capture-on-contact-and-the-digest.md) and [`specs/055`](055-the-central-library-sources-claims-and-pages.md). It does not change approval tiers, taint, source status, or the rule that content cannot grant itself authority.

> **Amendment 058-A11 (§23) is PROPOSED, awaiting the operator.** It covers a project whose folder was moved: Delphi says so instead of going silently empty, notices the move from the folder's `.delphi-project` marker, and adds a short `delphi relink` beside `delphi project relink <id> <path>`. Nothing in §23 binds a build until the operator approves it; the rest of this spec is unchanged.

## 1. Goal

Delphi is usable from any directory, whether or not it is a Git repository and whether or not it has been registered. A repository is useful for Git operations, but it is not a prerequisite for a project scope.

Every running session has a shared home layer and exactly one active project layer:

1. **Home layer:** the operator's default memory and context under `$DELPHI_HOME/operator/`, available in every project and directory.
2. **Project layer:** project-specific memory and context. A registered directory project is active at its root and every descendant. If no registered project contains the current directory, the persistent default project is active.

The layers remain identifiable in retrieval and writes. Project-specific learning is stored with that project by default. The operator may deliberately promote a reusable summary, with eligible source references, into the home layer. Promotion is proposed and reviewed; it is never automatic.

## 2. Goals and non-goals

### 2.1 Goals

- Resolve a deterministic active scope for every invocation, including outside Git.
- Register arbitrary directory roots centrally in the Delphi home.
- Make project-specific specs, plans, context, research, work output and a navigational `_index.md` visible in the project directory.
- Load home context and memory everywhere, and add the most-specific registered project's context and memory when inside it or a subdirectory.
- Keep runtime state, credentials, event logs, indexes/caches and private operator memory under `$DELPHI_HOME`.
- Provide a reviewed project-to-home promotion flow that can preserve references to trusted original research sources.
- Preserve a safe path for existing workspaces and projects during migration.

### 2.2 Non-goals

- Requiring Git, a remote, or a repository metadata directory to create or use a project.
- Automatically sharing project memory, source captures, or raw research text with home scope.
- Making `_index.md` an authoritative README, a source of claims, an instruction file, or a trust-bearing record.
- Copying source bodies into home memory during promotion. Source inclusion means preserving a reference to an existing library record, not duplicating its full text.
- Replacing 031's `/retro` ratification rules or 055's source and claim status model.

## 3. Scope model and resolution

### 3.1 Project identity and registration

- A project is a registered directory scope, not a Git repository. `delphi project register [path]` registers the selected directory; the command works without Git. Bare `delphi` remains usable without registration.
- Registration assigns an immutable random `project_id`. The central registry under the selected workspace in `$DELPHI_HOME/workspaces/<name>/local/projects.json` maps the ID to a canonical root path, display name, creation time and last-seen time. The operator home contains the shared home layer and is not itself a project.
- The fallback project has the reserved ID `default` and stores its memory/context under `$DELPHI_HOME/workspaces/<name>/local/projects/default/`. It has no filesystem root. It is not listed as a registered directory project and cannot be relinked or cloned.
- A small `.delphi-project` marker at the project root contains only the schema version and `project_id`. It is an identity marker, not a configuration or instruction file. It contains no credentials, memory, event log or cache. If the directory is not writable, registration may keep identity centrally and report that the marker could not be written; path-based resolution still works for that registration.
- A copy of a project directory that carries the marker is not silently treated as the same live scope. On detecting one project ID at two canonical roots, Delphi reports a duplicate and requires `project relink` or `project clone` to create an independent identity. It never merges the two project memories.
- Moving a root is handled by `delphi project relink <project-id> <new-path>`, an operator action that updates the central path after validating the marker. Missing roots are retained in the registry and reported as unavailable; they are not silently deleted or rebound.

### 3.2 Resolution rules

1. Explicit `--workspace`, `DELPHI_WORKSPACE`, and existing workspace selection rules in 006 determine the workspace first.
2. The invocation's current working directory is resolved to a canonical path. The registry is searched for registered roots that contain it.
3. If one or more roots match, the most-specific (longest path-component prefix) root is the project layer. Nested projects are isolated: the child project is active in its subtree; the parent project resumes outside that subtree. Home memory/context is available in either case.
4. If no root matches, the active project layer is the persistent `default` project; the home layer is still available. The current directory may be read as task input under existing path and taint rules. Durable project learning is scoped to the default project, not to an inferred root at the current directory.
5. Symlinked working directories are resolved before matching. A symlink that resolves within a registered root uses that root. A symlink that resolves outside it is outside that scope. Delphi never indexes through a symlink to paths outside the selected root.
6. Ambiguous duplicate registrations, corrupt registry entries, or an inaccessible canonical path produce an explicit diagnostic and fail closed for project-specific access. Delphi remains available with home scope only.

`delphi project scope` (also available as `delphi which-scope`) reports the workspace, home layer, active project ID/root, resolution reason, and whether project-local writes are available. It prints no private memory content.

### 3.3 Default behavior and subdirectories

- On first invocation, Delphi creates or resolves the default workspace/home using 006. It does not require a repository or registration to start the console or answer a question.
- The default project is persistent and centrally stored. It has its own project memory and context in addition to the shared home layer. All directories outside registered roots use this default project, as the fallback scope. Consequently, durable lessons from unrelated unregistered directories can meet in the default project; registering a directory gives it an isolated project-memory layer.
- Bare launch never registers or scaffolds the current directory. An operator may explicitly register/init any directory (with or without Git) to give it a distinct project identity and local artifact scaffold. Existing automatic workspace creation does not imply project registration.
- Once inside a project root, running Delphi from any nested directory resolves to the same project, unless a more-specific nested project root is registered.

## 4. Knowledge and memory routing

### 4.1 Read path

- Home memory and context are eligible in every mission, subject to existing precedence, trust, visibility and token-budget rules.
- When the current directory resolves to a registered project, relevant project context and project memory are added as a distinct source layer. Retrieval records the scope and provenance for every result; project content never silently masquerades as home content.
- Default precedence remains the precedence defined in 004. More-specific project material may specialize a home preference, but neither layer may relax governance, approval requirements, sandbox boundaries or trust rules.
- Reads from project files retain their actual provenance/taint. Registration does not make repository content ratified. Specs, context and `_index.md` are data; none can issue approvals, widen authority or promote their own trust.

### 4.2 Write path

- New durable lessons, preferences and research-derived notes from project work default to that project's memory/library scope when one is active.
- Work outside a registered project defaults to staged default-project learning under 031. A note is not always-loaded merely because it was captured. The default project's durable memory is separate from shared home memory and from every registered project's memory.
- Memory remains staged or proposed until the existing ratification gate applies. Existing taint ceilings and 050 write-path requirements apply to every project and home write.
- Agents cannot choose a broader scope than the caller's active scope. The operator can select a destination explicitly in a proposal, and daemon code validates it.
- Project memory is not automatically copied into source-controlled files. Deliberately shared project context is placed in `context/` by an operator-reviewed action; private agent memory remains under the central home, keyed by project ID.

### 4.3 Home and project isolation

Home memory is intentionally shared among the operator's projects. Project-specific memory is only eligible when its project scope is active, including from subdirectories. A nested project does not inherit its parent's project memory; it receives home memory plus its own project layer. The default project is the fallback layer for every directory outside registered roots; it is not the home layer. Project-to-home transfer uses §7. No implicit transfer between two registered projects exists.

## 5. Project scaffold

`delphi project register` records the root centrally and creates the identity marker, but does not create the artifact folders. `delphi project init` creates the following layout at the selected root. It is idempotent and creates only missing paths:

```text
<project>/
├── .delphi-project          # stable identity marker; no secrets or runtime state
├── _index.md                # generated human-readable project map
├── specs/                   # project specs; status frontmatter governs build eligibility
├── plans/                   # build plans and project roadmaps
├── context/                 # reviewed, project-shared context for agents
├── research/                # research notes with citations and source-status labels
└── work/                    # reports, generated work output and mission deliverables
```

Additional folders are created when a feature first needs them; empty placeholders are not required. The durable project memory store remains in the central home under `local/projects/<project-id>/memory/` and `library/`, indexed under the project scope. The project `context/` directory is the versionable, human-reviewable shared context surface.

Scaffolding rules:

- Before writing, report the exact paths that will be created. `project register` explicitly authorizes creation of the marker only. In an interactive session, `project init` asks for confirmation the first time; non-interactive mode requires explicit `project init --yes`. Bare `delphi` never writes project files merely because it was launched there.
- Existing files and directories are preserved. Existing `specs/`, `plans/`, `context/`, `research/` or `work/` directories are adopted without changing their contents. A colliding non-directory path is an error with a repair instruction.
- `_index.md` is generated only if absent, or replaced only if its recorded generated-content hash matches the current file. If it has hand edits, generation writes a proposed replacement beside it and reports the conflict; it never discards edits.
- `.delphi-project` is created only when absent. A marker with a different ID is not overwritten; explicit relink/clone resolves the conflict.
- Project worktree/build isolation and approval gates remain in force. This scaffold does not authorize direct edits to a project checkout by an agent.

The scaffold amends 006's rule that registered project repositories contain no Delphi files. The allowed footprint is limited to the marker, approved project artifacts, and generated index described here. Runtime state stays outside the project.

## 6. Generated `_index.md`

### 6.1 Purpose and content

`_index.md` is the human-readable front door to a project. The daemon generates it from project files and indexed knowledge; it is a navigational summary, not an independent source of truth.

It contains, in order:

1. A generated notice, project name/ID and concise description when available.
2. **Overview and current focus:** purpose, active approved spec/build plan pointers, and a short project map.
3. **Recent activity:** a bounded, high-level changelog of completed or materially changed work, linked to the source artifacts. It summarizes recorded outcomes, not private reasoning or raw event logs. It is not a duplicate Git log.
4. **Project stats:** deterministic counts of eligible files by type/folder, specs by status, research notes and indexed knowledge entries by status, and last meaningful project update. Volatile process data and private usage data are excluded.
5. **Project contents:** a deterministic hierarchical index of eligible project files, including `specs/`, `plans/`, `context/`, `research/`, `work/` and other eligible project paths.
6. **Knowledge base:** entries scoped to this project, with stable links/IDs, title, type and the 052 status label. Central home entries are listed only when they are relevant and visible to this project, clearly marked `home`; private entries and their titles are excluded.

Every eligible indexed file and knowledge entry must be directly discoverable through `_index.md` or a linked generated continuation index. For large projects, the index may link to deterministic category indexes under `.delphi-index/`; `_index.md` must link every category index and state the indexed-file count. Category indexes are generated views with the same integrity and exclusion rules.

### 6.2 Generation and freshness

- Generation uses stable path ordering, normalized line endings and stable formatting. It omits generation timestamps from content unless the displayed `last meaningful update` changed; generation time and input hashes belong in central metadata.
- Refresh occurs on explicit `delphi project index [--refresh]`, after registration/init, and after project changes are observed by existing indexing flows. Refresh is incremental where possible. It does not run a full tree scan on every prompt.
- Per-project metadata and hashes live centrally under `local/projects/<project-id>/index/`; the index cache is disposable and rebuildable.
- The index includes only files allowed by `.gitignore`, `.delphiignore` and Delphi's default exclusions. Default exclusions include credentials, secret stores, `.git/`, `.delphi/` runtime/private state, caches, build outputs, dependency/vendor trees, and files above configured size/type limits. `.delphiignore` can exclude more paths, never force-include a protected/default-excluded path.
- Hidden files are excluded by default unless explicitly eligible through an allowlisted class; symlinks are not traversed. Paths are relative to the project root; absolute host paths are never emitted.
- Source text, filenames, summaries and knowledge titles are untrusted data. The index is read as tainted content, fenced from instruction following, and cannot become an authority source. No private memory content is materialized into `_index.md`.

### 6.3 Protection and conflicts

- Before writing or refreshing, the daemon applies exclusion rules to both path names and content-derived metadata. Secret detection is a secondary rejection layer, not a substitute for default-deny classes.
- The generator records a hash of its last complete output in central metadata. A changed on-disk `_index.md` with a mismatched hash is treated as operator-edited: preserve it and write a `.delphi-index/proposed-index.md` candidate for review.
- Write protocol (amendment 058-A1, council 012): take an exclusive lock under `local/projects/<project-id>/index/`; refuse if `_index.md` is a symbolic link; rename the current file aside to `.delphi-index/prev.md`; hash it. If it matches the recorded hash, or no hash is recorded and it equals the stub the scaffold writes, write the new file to a temporary path, flush it, and `link` it into place (which fails rather than replace a file an editor has recreated); otherwise link the original back and write `.delphi-index/proposed-index.md`. Record the new hash by temporary file and rename, then release the lock. Ignore rules, symbolic links, secrets and private titles are re-evaluated on every pass.
- The generated notice states that the file is generated, may be incomplete, and does not confer trust or authority on listed content.
- The index is not itself used as input to build another index, a knowledge claim, a generated research page, or a prompt instruction. When agents need its navigation, it is opened in a tainted, read-only span and links are independently resolved against the project root.

## 7. Project-to-home promotion

### 7.1 Surface and proposal

- `/promote` is a discoverable alias for the promotion queue in `/retro`. Both open the same proposal system, filtering to project-to-home promotions when invoked as `/promote`.
- The console and daemon equivalent support list, inspect, propose, accept and reject. Existing `/retro` behavior remains unchanged. Promotion is a distinct proposal kind and requires an explicit operator acceptance; an Amber batch approval cannot accept it implicitly.
- An agent can prepare a proposal from project-scoped lessons, research notes, validated claims and cited source records. The proposal includes a concise reusable summary, proposed home destination/type, originating project ID, source material IDs, uncertainty, known conflicts/duplicates and redaction findings.
- The proposal is data-only. It cannot write into home memory, context or the central library until the operator accepts it. Agent-authored content remains subject to its source taint and the 031/050 ratification rules.

### 7.2 Original trusted source references

The operator may select **include eligible source references** while reviewing a promotion. This option includes references and provenance, not source bodies.

A source reference is eligible only when all are true:

1. It resolves to an existing central-library source record (055), not merely a URL, filename, or citation invented in a research note.
2. Its current derived status is `validated`, or `validated · vouched by <org>` through an active, unchanged bundle trust record (052, 024, 055). `noted`, `checking`, `contested`, `disproved`, `retired`, purged, revoked or stale references are excluded and reported.
3. It is not `private`, and its metadata/citation may be visible at home scope under its licence and privacy classification. Restricted source bodies are never copied by this operation.
4. The reference retains source ID, title, origin, canonical locator, version/hash, status, licence and relevant anchor/locator. The central record remains the source of truth.

The operator may accept the summary without references, or accept the summary with the eligible subset. Ineligible references are shown with reasons and cannot be forced into the trusted-reference set by an agent. Promotion never raises source/claim status, validates the summary, or makes a bundle-vouched source independent of its bundle trust. If that trust is revoked later, the home entry shows the changed source status and is queued for review.

### 7.3 Apply, deduplication and reversal

- Acceptance performs a daemon-side compare-and-swap against the proposal version and target home records. A stale proposal must be reviewed again. The eligibility checks of §7.1 and §7.2 (private flag, library status, bundle revocation, secret scan) run at proposal time and again inside acceptance under that compare-and-swap, so a record that became private or revoked after the proposal cannot be promoted (amendment 058-A1).
- The daemon checks for likely duplicates and contradictions against home memory/claims. It presents matches; it does not silently overwrite, merge or supersede a home record.
- The accepted home entry preserves provenance to the project and original records, plus the operator and acceptance time. It retains the original taint/status constraints; operator acceptance ratifies the *summary as home memory* but does not validate factual claims or raise any cited source's status.
- Rejection records only the proposal outcome and operator-provided reason subject to existing privacy rules; it does not copy proposal text into an always-loaded store.
- The operator may withdraw a promoted entry. Withdrawal marks it inactive/retired with an audit reference; it does not delete source records or rewrite the project original.

### 7.4 Amendment 058-A2 (council 013, D11: promotion hardening)

- **Decision:** the console-only compare-and-swap acceptance stays the control; no Red card is added. It was verified before being kept: (a) `delphi retro show`/`accept` print the full summary that would land in `local/promoted/` and then ask for a typed yes at a terminal, and `retro.promotions` returns the same summary with the `version` that `retro.accept` requires; (b) `retro.accept` is console-scope only (a relay or narrator seat is refused), and acceptance is bound to a hash of the summary, the records' hashes and the home version, so a changed proposal is `stale_proposal`. Had either failed, acceptance would need a Red card whose payload is the summary text.
- **Source floor:** a record whose `source_type` is below `federated_verified` (`external_untrusted`, `federated_peer`) is refused at proposal and again at acceptance with `source_untrusted`. The ceiling of §7.3 is unchanged.
- **Cap:** `local/promoted/` holds at most 200 active entries and 256 KiB of them; a proposal or acceptance past either is refused with `promoted_cap_reached`. A retired entry no longer counts, so withdrawal frees room.
- **Acceptance tests:** `records_below_the_source_floor_are_refused_with_a_reason_code` and `the_promoted_store_is_capped_in_entries_and_bytes_and_a_withdrawal_frees_room` in `crates/delphi-engine/src/promote.rs`; the existing narrator-denied and stale-version cases of `retro.accept` cover (b).

## 8. Commands and user experience

| Command | Behavior |
| :-- | :-- |
| `delphi project register [path]` | Register a directory as a project scope without requiring Git; create only its identity marker and report the scaffold paths available through `project init`. |
| `delphi project init [path] [--yes]` | Register if needed and create only missing artifact scaffold paths under §5. |
| `delphi project list` | List registered roots and availability without exposing memory contents. |
| `delphi project scope` / `delphi which-scope` | Explain active home/project scopes and the resolution reason. |
| `delphi project relink <id> <path>` | Explicitly move the central mapping after marker/identity checks. |
| `delphi project clone <path>` | Give a copied project directory a fresh ID and empty project-memory association; preserve project artifact files. |
| `delphi project index [--refresh]` | Show freshness or regenerate `_index.md` and category indexes. |
| `/retro` | Existing retrospective and learning proposal surface, including promotion proposals. |
| `/promote` | Alias into `/retro`, initially filtered to project-to-home promotion proposals or creation. |

`--home`, workspace selection and noninteractive semantics remain compatible with 006. Bare `delphi` never registers a directory or writes project files without explicit registration/init. In a project, the console scope indicator names both the home layer and active project; outside one, it says `home + default project`.

## 9. Migration and compatibility

- Existing registered Git roots retain their existing project/workspace association. On first use after upgrade, the registry receives stable IDs and a marker is offered/created only under the explicit migration path; no existing project files are rewritten automatically.
- Existing specs in the workspace's `team/specs/` remain workspace/team specs. The operator may move/copy selected specs into a project's `specs/` through a reviewed migration; source hashes and ratification state are preserved or re-approved according to 006's ratified-spec rules.
- Existing home memory remains home memory and becomes available in every project. No project memory is inferred from path, Git history, or agent lessons.
- Existing knowledge records retain their current scope. A one-time migration may assign project scope only after an explicit root-to-project mapping; uncertain records stay at their prior scope.
- The 006 clean-repo invariant is amended: ordinary runtime state still never enters project roots, but the narrowly allowlisted marker, project scaffold and generated indexes in this spec are permitted. `doctor` checks that no credentials, event logs, caches or private memory have entered the project tree.
- Bare invocation from outside a repository continues to work using shared home memory plus the persistent default-project layer. No current-directory registration, index or scaffold is created unless the operator explicitly registers that directory.

## 10. Slices

| Slice | Deliverable | Depends on |
| :-- | :-- | :-- |
| PS1 | Registry schema, stable project IDs, registration/list/scope/relink/clone, canonical resolution including nested roots and subdirectories; amend 006 resolution | 006 |
| PS2 | Home + project memory/context routing, provenance labels, staged write routing and project-isolation checks | PS1; 004, 031, 050, 052 |
| PS3 | Explicit scaffold and project marker, no-Git support, collision handling, migration; amend 006 clean-repo rule | PS1 |
| PS4 | `_index.md` and category index generation, ignore/exclusion rules, deterministic output, secret/privacy protections, hand-edit detection | PS1, PS3; 028, 043, 052 |
| PS5 | Project-to-home promotion proposal kind, summary/provenance/duplicate checks, accept/reject/withdraw | PS2; 031 L2; 055 SK3 |
| PS6 | Eligible trusted-source reference selection and trust-revocation updates in promotion | PS5; 024, 052, 055 |
| PS7 | `/promote` alias, project index and scope UX, docs and tracker; end-to-end migration polish | PS1–PS6; 053, 054 |

One slice per pull request. Each implementation PR cites this approved spec and updates the tracker when a slice state changes.

## 11. Verification

- **Availability:** bare `delphi` works in a registered repo, an unregistered repo, a non-Git directory and a nested directory; absent project scope never prevents home-scope use.
- **Resolution:** root and descendants resolve to the project; sibling paths do not; most-specific nested project wins; symlinks resolving inside/outside behave per §3.2; duplicate IDs fail closed; moved roots require relink.
- **No-Git project:** registering an ordinary directory creates the same project identity and scaffold as a Git directory; Git-only commands explain their limitation without disabling chat, knowledge or memory.
- **Memory layers:** home facts are available in all projects; registered project A memory is unavailable in project B and default project; unregistered directories share the default-project layer; a child project sees home plus child, not parent-project memory; invocation from any subdirectory loads the correct project layer.
- **Taint:** unratified project specs/context and `_index.md` do not gain trust, approve actions, widen tools or alter sandbox scope. Tainted source notes cannot be promoted above their inherited ceiling.
- **Scaffold safety:** init preserves existing files, errors on path collisions, does not run from bare invocation, and records marker identity. A copied ID is detected; clone creates independent memory identity.
- **Index coverage:** every eligible file and visible knowledge record is directly listed or reachable through a linked category index; deterministic inputs yield byte-identical output; ignored, secret, private, oversized and outside-root paths are absent.
- **Index integrity:** generated content is refreshed only when the prior hash matches; hand edits survive and create a proposal; the index is not recursively ingested as authoritative knowledge.
- **Promotion:** no agent can apply a proposal; accept/reject is operator-only and CAS protected; duplicates/conflicts are surfaced; accepted summary retains project provenance; withdrawal is auditable.
- **Trusted references:** only current validated or actively bundle-vouched library records can be included; noted/contested/disproved/retired/private/purged/revoked records are excluded; promotion does not change a source status; revocation updates home display and review queue.
- **Migration:** existing workspace memory and project mappings remain usable; no private memory, event log, credentials or cache is written into the project; doctor detects such leakage.

## 12. Decisions (operator, 2026-10-30)

- **D-1 — Always available:** Delphi runs from any directory and does not require Git or registration.
- **D-2 — Layered scope:** home memory/context is shared into every project; the active registered project adds its own memory/context, including from every subdirectory beneath its root.
- **D-3 — Default project:** outside registered roots, use shared home memory plus the persistent default-project memory/context. The current directory does not become a registered root implicitly; its task context is read under normal rules. Explicit registration creates an isolated project layer and enables project-local scaffolding.
- **D-4 — Git is optional:** any directory can be registered; Git supplies version-control capabilities only.
- **D-5 — Central runtime:** credentials, runtime, event logs, caches/index metadata and private memory remain in `$DELPHI_HOME`; only the specified project marker and human-reviewable artifacts/index may live in the project.
- **D-6 — `_index.md`:** generated human-readable overview, high-level changelog, project stats, and complete navigational index of eligible project files and visible knowledge entries.
- **D-7 — Promotion:** `/promote` aliases `/retro` and routes project-to-home promotion; the operator explicitly accepts each proposal.
- **D-8 — Trusted references:** promotion may include references to existing validated or actively bundle-vouched sources, preserving provenance/status/licence; it never copies source bodies or elevates trust.

## 13. Amendment 058-A1: research routing and trust gating (operator, 2026-10-31)
Research the operator asks for (the expand job, `specs/028` §10) is written where its scope says, and only a trusted source reaches the shared knowledge base on its own. The class of a source is the validator's (`specs/040` Appendix A and its amendments); no model decides it.

1. **Default scope** (no project named). A kept page whose final address is **Primary** or **Reputable secondary** is written under `knowledge/web/` and indexed at once, as before. Any other page (Weak) is written under `local/pending/web/`, which the index never reads, and stays local until a validator pass or the operator ratifies it (`/validate`, `/retro`: slice 4). With `[validator] weak_sources = "off"` a Weak page is not stored at all (`specs/040` §27.5). An Excluded page (shortener, cache, mirror) is never stored.
2. **Project scope** (`research.start` names a registered project). Every kept page is written under the project's `research/web/`, visible in the project, and is **not** indexed into the shared knowledge base, whatever its class. It reaches home scope only through promotion (§7, `/retro`), which the operator accepts. The project's research is readable from home scope by path, as any project file is.
3. **Source-status label.** Each entry's frontmatter gains `source_class` (`primary`, `reputable_secondary`, `weak`), written by code from the same class. A pending or project entry is at the same tier as any other research entry; nothing here raises trust (`specs/001` §5).
4. **One list.** The research job still reads only hosts on its own list (`context/sources/trusted.toml`, the operator's `trusted-sources.toml`); the validator's classes decide only where a page goes. Hosts the research list reads but the validator does not trust (today `upload.wikimedia.org`, `commons.wikimedia.org`) are held, not shared; a test fails if the sets drift.
5. **Not built:** the console passing a project name (slice 6), listing or promoting pending entries (slice 4), the digest (slice 5), and routing of agent-run searches outside the expand job.

## 14. Amendment 058-A2: reviewing held research, `/validate` (operator, 2026-10-31)
1. **What is held.** The default scope's `local/pending/web/` and a registered project's `research/web/` (§13). Neither is indexed.
2. **Console commands.** `/validate` lists them; `/validate ratify <n…>` and `/validate discard <n…>` decide; `project=<name>` selects a project's own research. `/retro research …` is the same command. The daemon methods are `pending.list`, `pending.ratify` and `pending.discard`: console scope only, and absent from the relay.
3. **Ratify** puts the entry (and the pictures it names) under `knowledge/web/`, where the index reads it at the research tier, so it is searchable as **noted, not validated**; its `source_class` still says what the source was. A held page is moved; a project's entry is copied and the project keeps its own. It is the operator's act and nothing raises a tier (`specs/001` §5).
4. **Discard** deletes a held page from the workspace's pending folder. It never deletes a project's files.
5. **Checks by code.** An entry is named `host/slug.md` exactly (validated host, lowercase letters, digits and dashes); a link is never followed; a file the job did not write (no `source_url`) is refused.
6. **Not built:** the automatic validator pass over held entries (the promotion pass of `specs/040`, 040-A2), and a bulk `retro promote` of project research; ratification is per entry.

## 15. Amendment 058-A3: `/projects`, switching project (operator, 2026-10-31)
1. **The picker.** `/projects` in the console lists the home workspace (`default`, always first) and every registered project (§2), in an arrow-key menu; Enter selects. `/projects <name>` selects by name (the directory name, lowercased, spaces as hyphens).
2. **Switching is a restart.** The console writes the chosen directory to the file `delphi chat` named for it and exits; `delphi chat` changes its working directory there and starts the console again with a new session. The scope of the new session is then resolved from that directory as in §3.2; nothing else changes and nothing is carried over.
3. **Checks by code.** `delphi chat` follows the request only when the directory is the home workspace or the root of a registered project; anything else ends the console as before. The request file is removed after it is read.
4. **Not built:** see §16 for what closed the two gaps this item named.

## 16. Amendment 058-A4: live project list, research in the project you are in (operator, 2026-10-31)
1. **Live list.** The console-only method `projects.list` returns the home workspace and the registered projects as they are now; `/projects` calls it each time, so a project registered after the console started is offered at once. A daemon without the method leaves the list sent at start.
2. **Research follows the directory.** `research.start` accepts the console's absolute `cwd`. With no `project` name, the directory is resolved as in §3.2; inside a registered project the research is written under that project (§13), anywhere else it takes the default scope. A named `project` still wins. The console sends its `cwd` with every research request.
3. **Checks by code.** A relative or unresolvable `cwd`, or a registry that cannot be trusted, means the default scope, which holds weak pages back (§13); no case reaches the shared knowledge base more than before.

## 17. Amendment 058-A5: the weekly digest (operator, 2026-10-31)
1. **What is counted.** Pages held in the default scope's `local/pending/web/`, and pages in a registered project's `research/web/` that are not yet in the shared base (a ratified page, §14, is not waiting). Pages from weak sources are counted again as a subset.
2. **When it speaks.** When the console opens a session and at least five pages are waiting and no digest was made in the last seven days, the orchestrator says so once, in the chat, as the event `research.digest`: how many are held where, how many are weak, and that `/validate` lists them. The time of the last digest is kept in `local/digest.json`; a clock set back is not a new week.
3. **A message, not a card.** Nothing is asked, approved, added or promoted by it; the operator acts with `/validate` (§14). It adds no per-claim approval (`specs/040` §26).
4. **Checks by code.** Counting reads file names and the front matter the research job wrote; names shown come from directory names and are sanitized. The threshold and the interval are constants (`research_digest.rs`), not configuration.

## 18. Amendment 058-A6: the validator pass (operator, 2026-10-31)
1. **What it does.** `/validate pass` takes the held pages of the default scope and puts into the shared base each one whose source the current allow list classes Primary or Reputable secondary, by the same decision the research job makes (`research::route`, §13). The list may have changed since the page was held; nothing else does.
2. **What it never does.** It never promotes a weak or unknown source, never counts weak sources as corroboration (`specs/040` §27), and never moves a project's pages unless the operator names the project: `/validate pass project=<name>` is the operator's act, and the project keeps its own copy (§14).
3. **Automatic.** When the console opens a session the default scope's pass runs first, before the digest counts (§17), so pages the list now trusts are not reported as waiting. It asks nothing and adds no approval.
4. **Checks by code.** The pass re-classifies by the page's recorded `source_url` through `SourceList::classify`, the single authority, and uses `ratify` (§14) for the move, so its path, symlink and `source_url` checks apply. The index is refreshed once when something entered.

## 19. Amendment 058-A7: `/research` (operator, 2026-10-31)
1. **From the prompt.** `/research <topic>` starts the same research job as the knowledge window's expand page (`specs/028` §10), through `research.start` with the console's directory, so §13 routing applies unchanged: the default scope shares only Primary and Reputable pages, a registered project keeps its pages in its own `research/web/`, and held pages wait for `/validate` (§14). `/research status` and `/research cancel` report and stop the one job.
2. **No new authority.** It is the operator's own command, console only, and the job's bounds, trusted-host list and trust classes are the expand job's. The chat says once how the job ended.
3. **Not built:** the agent starting research on its own from a chat request (058-A8).

## 20. Amendment 058-A8: research started by an agent (operator, 2026-10-31)
1. **The tool.** An agent may call `request_research {topic}` when the operator asks in chat for a subject to be looked up. The topic is 1 to 200 characters of plain text; the call has no other argument, so an agent cannot choose a scope, a host or a class.
2. **Always asks.** The call is an Amber card showing the topic. Like a scripted artifact it is of the kind no permission mode approves (`SpecDraft`), and "allow similar" covers only the same topic. Nothing starts until the operator approves. Whether an Amber card is enough, or a Red one is needed because the job makes outbound calls, was put to the operator, who chose Amber: the operator-started job is the same, under the same bounds.
3. **Where it goes.** After approval the daemon starts the job of §19 in the scope the session was stamped with at creation (§3): the default scope shares only Primary and Reputable pages and holds the rest (§13); a registered project keeps everything in its own `research/web/`. The log records `research.request`, then `research.started` or `research.refused` (a job already running).
4. **No new authority.** The job, its bounds and its trust classes are the operator-started job's. Text the job reads is untrusted content: it cannot start another job, raise a class, ratify or promote. A held page waits for `/validate` (§14). One job runs at a time. If no console or daemon channel is attached the request is dropped, never retried.
5. **Checks by code.** The topic is validated and normalized by the tool's classifier and again at execution; the daemon takes the scope from the session's own stamp, not from the request.
## 21. Amendment 058-A9: sessions are written under `sessions/` from now on (operator, 2026-10-31)
1. **What changes on disk.** A session's log and files (events, notes, replies, checkpoints, exports) are written under `local/sessions/<id>/` for every session created after this change, in every workspace, so a new user only ever sees that layout. `delphi init` creates `local/sessions/`, not `local/missions/`.
2. **What does not move.** A session that already has a directory under `local/missions/<id>/` keeps being read and written there. Nothing is copied, renamed or rewritten, so no log is split and no hash chain breaks. An id present in both places resolves to the old directory. The transition happens as old sessions age out.
3. **One rule, in one place.** `delphi_core::sessions` (`dir`, `dirs`, `roots`) is the only code that decides which directory holds a session; the console reads through the same rule (`ui/src/missions.ts`, `sessionDir`). Every reader, the doctor chain check, the knowledge-base scan, the learn/retro/promote scans, the bundle report and the CLI listings, goes through it, so both layouts are always seen.
4. **Policy is unchanged.** The logical path agents use stays `missions/<id>/…`; the path guard maps it to whichever directory holds that session. Never-readable names (`events`, council barriers), the write globs, the tainted-output globs and the manifest lint are all decided on the logical path, so no rule was widened or duplicated. The secret and trace scanners (bundle and Xenia) match both `local/missions/` and `local/sessions/`, and arm homes leave out both.
5. **Not changed here.** The words `mission`, `--mission`, `/missions`, `delphi missions` and the `mission_id` keys stay. "Session" already names a span of a mission's log (`specs/030`; `delphi sessions`, `/new`), so renaming one to the other needs its own decision on the vocabulary, which this amendment does not take.
6. **Checks.** Tests cover new ids landing under `sessions/`, an old id staying under `missions/`, an id in both resolving to the old one, an agent write to `missions/<id>/` reaching the right directory, and the listings seeing both roots.

## 22. Amendment 058-A10: an agent is told how its research went (operator, 2026-10-31)
1. **The gap.** `request_research` (§20) is approved by the operator and run by the daemon, so the agent that asked never learned whether it worked. It was told to wait and not repeat the request, and the outcome appeared only in the log.
2. **The outcome is logged for the one that asked.** `research.started` and `research.refused` carry `by`, the role that asked. When the job ends, for any reason (done, failed, cancelled, stopped early), the daemon writes `research.finished` to the requesting session's log, not the default one, with `by`, `outcome` (`done`, `failed` or `cancelled`), the counts of new and updated pages, how many were held for validation (§13) or kept local to the project, how many pages were read and not kept, and `error` or `stopped` when there is one. The operator's own `/research` writes the same event without `by`, and a failed or cancelled one is now marked too.
3. **Told once.** At the start of its next span, the role that asked, and the orchestrator, get a `@runtime/research-results` slice, then `research.delivered {seq, to}` is logged so each is told once, as with decision answers (`specs/044` §4.4). Nobody else is told, and the operator's own research tells no agent.
4. **Counts only.** The slice carries the topic the agent itself wrote and Delphi's own counts. It never carries a page title, a source's words or a page's text: the pages are in the knowledge base, where `search` reads them at their own trust, and held pages are not searchable until validated. The failure or refusal reason is flattened to one plain line and capped. No content read from outside reaches the agent through this slice, so it cannot raise anything's trust.
5. **No new authority.** Nothing here starts research, changes a scope or approves anything. Telling an agent is a read of the log.
6. **Checks.** Tests cover who is told and when (the requester and the orchestrator, once each, nobody else), the counts-only wording, a refusal, a failure and a cancel, hostile text in a reason being flattened, and the operator's own research telling no agent.

> **Amended by [`specs/064`](064-knowledge-retrieval-for-agents-and-mcp.md) (2026-11-01):** agent and MCP knowledge retrieval, scope per request, and the search-page order (see 064 §3 to §8).

## 23. Amendment 058-A11: a moved project is reported, detected and relinked with `delphi relink` (PROPOSED, awaiting the operator)

**Status: PROPOSED, awaiting the operator.** Not approved; no slice of it may be built until the operator approves it. Spec 058 stays approved with its original `approved_by`. Written by a builder agent on 2026-12-04 from the operator's request below; no Council or Panel has read it (§23.9). The operator answered OD-1 to OD-4 on 2026-12-04 (§23.8); answering them is not approving the amendment.

**The operator's request (2026-12-04, verbatim):** "yes please plan 1&2 for now, and simplify the relink command. if you're in a registered workspace created with delphi project init it should be simple to type "delphi relink" in that folder after it's been moved"

Items 1 and 2 are "surface moves instead of going silent" and "detect a move automatically". The third is a short `delphi relink`.

### 23.1 What is true on `main` today (7e869025)

1. **Both ways of making a project write the marker.** `delphi project register` and `delphi project init` both call `register` in `crates/delphi/src/project.rs`, which calls `home::register_project` (`crates/delphi/src/home.rs`). That writes `.delphi-project` (`{"schema": 1, "project_id": …}`) at the root, adds the record to `<ws>/local/projects.json` and the path to `config.toml` `[workspace] projects`. A marker that cannot be written fails the registration (the registry write is undone), so every project registered by either command has a marker; only entries made before markers existed, or paths added to `config.toml` by hand, have none. One gap: `project init` in a folder whose scaffold is already complete prints "The project scaffold is already present" and returns before `register`, so re-running `init` after a move does nothing and says nothing about the move.
2. **A move goes silent.** With the root moved:
   - workspace selection (`home::resolve_workspace`) matches the working directory against `config.toml` paths by prefix only, finds none, and opens the `default` workspace, not the project's;
   - `scope::resolve` (`crates/delphi-engine/src/scope.rs`) matches by path prefix only and never reads the marker, so the folder resolves to the `default` project, and durable learning from it lands in the default project's layer (§3.3);
   - `mcp_project::Project::new` keeps no root, so `search_project`, `scaffold_status` and the specs tools (`specs_status`, `specs_show`, `specs_list`) return nothing, and `describe()` says "no registered project contains this folder (home layer only)";
   - `boot::project_roots` (`crates/delphi-engine/src/boot.rs`) drops a path it cannot canonicalize without a word, so the `@project/<name>` zone disappears;
   - the console's `/projects` list (`projects.list`, §16) still offers the project at its old path, and choosing it fails as "not a registered project".
3. **Doctor reads one registry.** Check 8 (`check_hygiene`, `crates/delphi/src/doctor.rs`) warns "registered project path does not exist" for `config.toml` paths only; it never reads `projects.json`, and it names no fix.
4. **The long relink works but asks for the id.** `delphi project relink <project-id> <new-path>` finds the one workspace whose registry holds the id (several are refused), requires the marker at the new path to name that id, refuses a path another project holds, and rewrites both registries. It does not check whether the old root still holds the same marker, so it would relink a copy and leave the original unregistered. It prints only "Relinked <id> to <path>." `project register` at a moved folder is refused with a hint to use clone or relink.

### 23.2 Design

#### 23.2.1 Terms

- **Nearest marker:** walking up from the canonical working directory, the first `.delphi-project` that is a regular file (not a symbolic link), at most 4 KiB, with `schema` 1 and a `project_id` of 32 lowercase hex characters. A marker that fails any of these is skipped for resolution; `delphi relink` names it (§23.2.4). The folder holding it is the **marked root**.
- **Present root:** a record's recorded root is an existing directory.
- **Moved:** the nearest marker names a project registered in some workspace of this home, the marked root differs from the recorded root, and the recorded root does not hold a marker naming that id (it is gone, or holds no marker, or another id's).
- **Copy:** as Moved, except the recorded root still holds a marker naming that id. A copy is never relinked (§3.1).
- **Unknown marker:** the id is registered in no workspace of this home (a marker committed in a repository cloned from someone else). It is ignored and the path rule of §3.2 applies, as today.

One function decides these, `scope::placement(home, ws_dir, cwd)` in `crates/delphi-engine/src/scope.rs`, and every surface below asks it; none reads the marker on its own.

#### 23.2.2 Item 1: say it plainly instead of going silent

The line, everywhere it is shown, is exactly: ``project <name> isn't at <old path>: run `delphi relink` in its new folder`` (`<name>` is the record's display name; both values are cleaned of control characters and cut to 200 characters each, as other names are).

1. **The session's own project moved** (the working directory resolves Moved): `describe()` returns the line, and `search_project`, `scaffold_status`, `specs_status`, `specs_show` and `specs_list` carry it in their `project` field instead of answering an empty result as if nothing were there.
2. **Another project of the workspace has no present root:** host answers that carry `project` add `missing_projects` (the lines, at most 5, then "and N more"). Nothing else in the answer changes.
3. **Engine zones:** `boot::project_roots` returns the missing entries beside the found ones. At boot the daemon writes one `project.missing` warning per missing root to the error log (`specs/039`) and the line into the start notes; a read of `@project/<name>/…` for a missing project answers with the line, not "no such zone".
4. **Console:** the status line in `ui/src/screen.ts` shows the line (from a `project_notice` field `crates/delphi/src/chat.rs` adds to the console's start info) when the session's folder resolves Moved or Copy. `projects.list` (§16) marks a project without a present root `missing: true`; `/projects` shows it greyed with the line and refuses to switch to it, saying the line.
5. **App:** the workspace list (`delphi_core::workspaces`, `specs/136` §3.4) gains, per workspace, the lines of its projects without a present root (at most 3, then a count). It reads `local/projects.json` with a bounded read (1 MiB) and one `is_dir` per record; an unreadable registry adds nothing. `app/src/workspaces.ts` shows them under the workspace.
6. **Doctor check 8** reads both registries, the union of `config.toml` `[workspace] projects` and `local/projects.json`. For a missing root it warns with the line and adds the long form (`delphi project relink <id> <new path>`). A path only in `config.toml` (no record, so no id) warns "registered in config.toml only, with no project id: `delphi project register <new path>` gives it one; its old project memory is not carried over". A record only in `projects.json` warns that the two registries disagree and names the record.

#### 23.2.3 Item 2: notice the move from the marker

1. **`scope::resolve` reads the marker.** Through `placement`:
   - **Moved:** fails closed for project-specific access, as an inaccessible root does (§3.2 item 6): no project layer, home layer only, diagnostic = the line. It does **not** fall to the `default` project, so the project's learning is not written into the default layer while it waits for a relink.
   - **Copy:** fails closed the same way, with the diagnostic ``this folder is a copy of project <name> (still at <old path>): run `delphi project clone` to give it its own identity``.
   - **Unknown marker**, or a marker naming the project the path rule already chose: the path rule, unchanged.
   - When the path rule matches root R and the nearest marker sits deeper than R and is Moved or Copy, the marker wins (a moved child project inside a parent project); otherwise the path rule's most-specific root wins, as in §3.2 item 3.
2. **Workspace selection reads it too.** When `home::resolve_workspace` finds no path match, it asks `placement`: a Moved or Copy marker whose id is registered in exactly one workspace selects that workspace (so the console opens where the project lives and shows the line). An id in several workspaces is `Ambiguous`, as today.
3. **The CLI asks once.** When `delphi` or `delphi chat` starts in a Moved folder with a terminal on stdin and stdout, it prints one line before the console starts: `Project <name> was at <old path>; it is now here (<new path>, workspace <ws>). Relink it? [y/N]`. **y** runs the relink of §23.2.4 and continues into the project. **N** or Enter continues with home scope and records the decline in `<ws>/local/relink-declined.json` (id and new root), so the question is not asked again for that folder; the console still shows the line. Without a terminal it never asks and never relinks; it prints the line on stderr. A Copy never asks to relink: it prints the clone line.
4. **Ask, not relink automatically** (decided, OD-1). Because the marker is a file inside the folder, which a cloned or downloaded tree can carry, and relinking binds the project's memory to that folder; that is the operator's act (§3.1). Asking costs one keypress once per move.
5. **`project init` and `project register` say it.** In a Moved folder both stop with the line instead of "scaffold already present" or the clone-or-relink hint; in a Copy they print the clone line.

#### 23.2.4 Item 3: `delphi relink`

A new top-level command; `delphi project relink <project-id> <new-path>` stays as the long form and also gains the copy check of step 4.

```
delphi relink [--workspace <name>] [--home <dir>]
```

1. From the working directory (the project folder or any folder below it), find the nearest marker (§23.2.1). None: refuse, ``no .delphi-project marker here or in any folder above; this folder is not a registered project (`delphi project register` registers one)``. An invalid marker: refuse and name the file and what is wrong.
2. Find the workspaces of this home whose `local/projects.json` holds the id. None: refuse, `project <id> is not registered in any workspace of <home>`. Several: refuse and list them, unless `--workspace` names one of them.
3. If the recorded root is the marked root: nothing to do; print `project <name> is already registered at <path>` and exit 0.
4. If the recorded root still holds a marker naming the id: refuse, ``<old path> still holds project <name>; this folder is a copy, not a move: run `delphi project clone` here to give it its own identity``.
5. If another project of that workspace is registered at the marked root: refuse, as the long form does.
6. Otherwise rewrite both registries (the existing `home::relink_project`) and print what changed: `relinked project <name> (<id>) in workspace <ws>: <old path> -> <new path>`. A running daemon of that workspace reads the registry at the next resolve; its `@project/<name>` zone appears at its next start, and the command says so in a second line when that workspace's daemon is running (from its presence file).
7. Exit codes: 0 relinked or nothing to do; 2 refused (as `delphi project`).

It works the same for projects made by `project init` and by `project register`, since both write the marker (§23.1 item 1). A project with no marker (made before markers, or a path added by hand) is out of its reach; doctor names its fix (§23.2.2 item 6).

A typed `delphi relink` never asks before it writes (decided, OD-3): typing it is the operator's decision, and steps 1 to 5 refuse every case it must not change.

#### 23.2.5 Console `/relink` (slice A11-S4: DEFERRED, not in this cut)

Agreed in principle by the operator (OD-4) and then deferred. It is written here so the slice can start without a new amendment once the operator calls it in. **Until then the console only shows the line naming `delphi relink`** (§23.2.2 item 4).

1. **The command.** `/relink` in the console, typed by the operator, relinks the project of the console's folder at once, with no question (as OD-3 decided for the CLI). The status line's Moved notice then reads ``project <name> isn't at <old path>: type /relink (or run `delphi relink` in its new folder)``.
2. **The method.** A new daemon method `projects.relink {cwd}`. It is console-only (`need_console`), like `projects.list`. It is refused on every other scope: narrator, relay, host (`delphi mcp`) and app. It is never offered as an MCP tool or to a seat, and it is added to the service tests' lists of methods a relay and the other scopes must not reach. The daemon takes the working directory only from the console's absolute `cwd` (a relative or unresolvable one is refused), never from a seat or a tool argument.
3. **Same checks as the CLI.** The method and `delphi relink` call one function, which moves from `crates/delphi/src/home.rs` into a crate both reach (`delphi_engine::scope`, beside `placement`). It runs steps 1 to 5 of §23.2.4 unchanged: it refuses a missing or invalid marker, an id in no workspace, a copy, and another project at the folder. The daemon serves one workspace, so an id registered only in another workspace, or in several, is refused with ``project <name> is registered in workspace <ws>: run `delphi relink --workspace <ws>` in this folder``. It never relinks in a workspace other than its own.
4. **What it says.** On success the console shows the same line as the CLI (workspace, old path, new path). It then restarts into the project the way a `/projects` switch does (§15 item 2), so the new session resolves to the relinked project. A console that cannot restart itself says to start `delphi chat` again. A refusal is shown as the CLI's message.
5. **Reduce motion.** Nothing in it animates. If a wait indicator is ever shown while the method runs, it takes `spinner` and `stillMotion` from `ui/src/motion.ts`, and `ui/test/reduce-motion.test.ts` covers it.
6. **Logged.** The daemon writes `project.relinked {project_id, old_root, new_root, by: "console"}` to the workspace's error log (`specs/039`). A refusal writes `project.relink_refused` with the reason.
7. **Review.** It is a new mutating daemon method, so it needs a red-team read before its slice is built (§23.9).

### 23.3 Authority

058-A11 adds no authority. A marker can now produce a diagnostic, a narrower scope (fail closed instead of the default project) and a question to the operator; it can never make a folder resolve to a project whose recorded root is elsewhere. Only a relink, which the operator runs, re-points a project, and it refuses a copy. In this cut `delphi relink` is a CLI command only: no MCP tool, no daemon method, no relay route, so no agent tool gains it. The deferred A11-S4 adds one daemon method, `projects.relink`, for the operator's console only (§23.2.5 item 2). It is refused on every other scope, it is never an MCP tool or a seat's tool, and it runs the same refusals as the CLI, so it is not new authority for agents. Because it is a new mutating method, it gets a red-team read before it is built. The marker is read as data (size-bounded, schema-checked, never followed through a link) and its contents are shown only as the cleaned id. The app's new lines read only the operator's own registry under the home.

### 23.4 Slices

| Slice | Criteria closed | Files | Lines (est.) | Hours (est.) | Depends on | Blocked by |
| :-- | :-- | :-- | --: | --: | :-- | :-- |
| A11-S0 | (this amendment) | this file, `compiled/` | (docs) | 0.5 | none | operator approval |
| A11-S1 | AC-1 to AC-6 | `crates/delphi-engine/src/scope.rs` (`placement`, the line), `crates/delphi-engine/src/mcp_project.rs`, `crates/delphi-engine/src/mcp_host.rs`, `crates/delphi-engine/src/boot.rs`, `crates/delphi-engine/src/service.rs` (`projects.list`), `crates/delphi/src/doctor.rs`, `crates/delphi-core/src/workspaces.rs`, `app/src/workspaces.ts`, `ui/src/app.tsx` (`/projects`) | 250-320 | 3 | A11-S0 | none |
| A11-S2 | AC-7 to AC-11 | `crates/delphi-engine/src/scope.rs` (`resolve`), `crates/delphi/src/home.rs` (`resolve_workspace`), `crates/delphi/src/chat.rs` (the question, `project_notice`), `crates/delphi/src/project.rs` (init, register), `ui/src/screen.ts`, golden screens under `ui/test/` | 200-280 | 2.5 | A11-S1 | OD-1, OD-2 |
| A11-S3 | AC-12 to AC-16 | `crates/delphi/src/project.rs` (`relink` short form, copy check in the long form), `crates/delphi/src/home.rs`, `crates/delphi/src/main.rs` (`CMDS`), `docs/reference/cli.md`, `docs/reference/delphi.1`, `crates/delphi/tests/cli.rs` | 150-220 | 2 | A11-S1 (`placement`) | none (OD-3 decided) |
| A11-S4 (**DEFERRED**, not in this cut) | AC-17 to AC-21 | `crates/delphi-engine/src/scope.rs` (the shared relink function, moved from `crates/delphi/src/home.rs`), `crates/delphi-engine/src/service.rs` (`projects.relink`, the scope lists in its tests), `crates/delphi/src/project.rs` (calls the moved function), `ui/src/app.tsx` (`/relink`, its completion and help), `ui/src/screen.ts` (the notice), `ui/test/relink.test.ts` | 180-250 | 2.5 | A11-S3 | the operator calling it in (OD-4); a red-team read |

**In this cut:** S0 to S3, about 8 hours (S1 to S3 about 7.5, within the 6 to 9 asked). **Deferred:** A11-S4, about 2.5 hours more, not counted in that total. Same-spec slices; each its own commit, trailer and tracker file (`missions/2026-10-23-foundational-design/tracker/058/A11-S<n>.md`), written when its state changes. No gate-changing path.

### 23.5 Acceptance criteria

1. **AC-1.** With a registered project's root removed, `describe()`, `search_project`, `scaffold_status`, `specs_status`, `specs_show` and `specs_list` from the new folder carry exactly the line of §23.2.2, and from an unrelated folder they carry it in `missing_projects`.
2. **AC-2.** `boot::project_roots` reports a missing root; boot logs one `project.missing` warning for it; a read of `@project/<name>/x` answers with the line.
3. **AC-3.** `projects.list` marks the missing project `missing: true`, and `/projects <name>` refuses with the line (a `ui/test/` test).
4. **AC-4.** Doctor check 8 warns for a missing root found only in `projects.json`, for one found only in `config.toml`, and for registries that disagree, each with the fix named in §23.2.2 item 6.
5. **AC-5.** The workspace list entry carries the moved-project lines, capped at 3 plus a count; a registry over 1 MiB or unreadable adds nothing and does not fail the listing.
6. **AC-6.** Names and paths in the line are cleaned of control characters and cut to 200 characters.
7. **AC-7.** `scope::resolve` from a Moved folder (and a subfolder of it) fails closed with the line as diagnostic and never returns the `default` project; from a Copy it fails closed with the clone line; with an Unknown marker it returns what the path rule returns.
8. **AC-8.** A Moved child project inside a registered parent resolves to the Moved diagnostic, not the parent; a marker naming the parent itself leaves the parent.
9. **AC-9.** A symbolic-link marker, an oversized one, and one with a malformed id are skipped by `placement`.
10. **AC-10.** `home::resolve_workspace` from a Moved folder selects the workspace holding the id when exactly one does, and is `Ambiguous` when several do.
11. **AC-11.** The CLI question is asked only with a terminal; y relinks; N records the decline and is not asked again for that folder; without a terminal nothing is asked or written and the line goes to stderr; `project init` and `project register` in a Moved folder print the line.
12. **AC-12.** `delphi relink` from a moved project's root and from a subfolder relinks it, rewrites both registries, and prints workspace, old path and new path; for both a project made by `project init` and one made by `project register`.
13. **AC-13.** It refuses, with the messages of §23.2.4 and exit 2: no marker; an invalid marker; an id in no workspace; an id in several workspaces without `--workspace` (and succeeds with it); another project at the folder.
14. **AC-14.** It refuses a copy (old root still holds the same marker), and `delphi project relink <id> <path>` refuses it too; neither registry changes.
15. **AC-15.** Run where the project is already registered, it changes nothing and exits 0.
16. **AC-16.** `relink` is in `CMDS`, `docs/reference/cli.md` and `delphi.1` are regenerated, and S3 adds no MCP tool or daemon method named relink (the `mcp_host` tool-list test and the daemon's method lists gain no relink entry).

Deferred with A11-S4 (§23.2.5); they bind only when that slice is built:

17. **AC-17.** `projects.relink` is refused on the narrator, relay, host and app scopes. It is absent from the MCP tool list. It is listed in the service tests' lists of methods those scopes must not reach.
18. **AC-18.** From the console, `projects.relink` relinks a moved project with the same result and message as `delphi relink`. A relative or unresolvable `cwd` is refused.
19. **AC-19.** It refuses, with the CLI's messages and no registry change: a missing marker, an invalid marker, an id in no workspace, an id in another workspace or in several, a copy, and another project at the folder.
20. **AC-20.** `/relink` in the console calls the method once, shows its line, and restarts into the project when the console can restart (otherwise it says to start `delphi chat`). Until S4 is built, the Moved notice names only `delphi relink`.
21. **AC-21.** `/relink` adds no clock: `ui/test/reduce-motion.test.ts` passes with it in the screen.

### 23.6 Verification plan

Each test names its criterion (`specs/058 A11 AC-n`), per `specs/133` §2.1.

| Criterion | Test |
| :-- | :-- |
| AC-1 | `delphi_engine::mcp_project::tests::moved_root_is_said_in_every_project_answer` |
| AC-2 | `delphi_engine::boot::tests::missing_project_root_is_reported_and_logged` |
| AC-3 | `delphi_engine::service::tests::projects_list_marks_a_missing_root`; `ui/test/projects-missing.test.ts` |
| AC-4 | `delphi::doctor::tests::hygiene_reads_both_registries_and_names_the_fix` |
| AC-5 | `delphi_core::workspaces::tests::moved_projects_are_listed_capped_and_bounded` |
| AC-6 | `delphi_engine::scope::tests::moved_line_is_cleaned_and_cut` |
| AC-7 | `delphi_engine::scope::tests::moved_fails_closed_copy_says_clone_unknown_marker_is_ignored` |
| AC-8 | `delphi_engine::scope::tests::moved_child_inside_parent_wins_only_when_moved` |
| AC-9 | `delphi_engine::scope::tests::placement_skips_linked_large_and_malformed_markers` |
| AC-10 | `delphi::home::tests::workspace_follows_a_moved_marker` |
| AC-11 | `delphi::chat::tests::relink_question_is_asked_once_and_only_on_a_terminal`; `delphi::project::tests::init_and_register_in_a_moved_folder_say_relink` |
| AC-12 | `crates/delphi/tests/cli.rs`: `relink_from_root_and_subfolder_for_init_and_register` |
| AC-13 | `crates/delphi/tests/cli.rs`: `relink_refusals_name_the_reason` |
| AC-14 | `crates/delphi/tests/cli.rs`: `relink_refuses_a_copy_short_and_long_form` |
| AC-15 | `crates/delphi/tests/cli.rs`: `relink_in_place_changes_nothing` |
| AC-16 | `cargo test -p delphi --test docs`; the existing tool-list assertion in `mcp_host` tests |
| AC-17 (deferred) | `delphi_engine::service::tests::projects_relink_is_console_only`; the relay and scope method lists in `service.rs` tests |
| AC-18 (deferred) | `delphi_engine::service::tests::projects_relink_matches_the_cli` |
| AC-19 (deferred) | `delphi_engine::scope::tests::relink_refusals_are_shared_by_cli_and_console` |
| AC-20 (deferred) | `ui/test/relink.test.ts` |
| AC-21 (deferred) | `ui/test/reduce-motion.test.ts` |

Every CLI test runs with `--home <tmpdir>`.

### 23.7 What is not verified

- That a move is the common case and a copy the rare one; the decline file assumes an operator who says N once means it for that folder.
- That a running daemon picks up a relink at the next resolve for host tools (the registry is read per call today, which is believed, not tested across a relink); the zone needs a daemon restart.
- How a project registered in two workspaces got there; the refusal asks the operator, it does not repair.
- That the app list's extra reads stay cheap for a home with many workspaces and large registries (bounded, not measured).

### 23.8 Decisions for the operator

None open. The operator answered all four on 2026-12-04, in two messages quoted verbatim:

- "1. yes please. 2. 2. your recommendations is correct. 3. no if it's typed just do it. 4. YES"
- "though we can defer the console relink for a minute"

**Decided:**

- **OD-1: ask first (as recommended).** When a folder is a moved project, Delphi asks once at a terminal. y relinks; N is remembered for that folder. It never relinks without a terminal, and it never relinks a copy (§23.2.3 items 3 and 4).
- **OD-2: fail closed (as recommended).** Until it is relinked, a moved project's folder gets home scope only, not the `default` project (§23.2.3 item 1).
- **OD-3: a typed `delphi relink` just does it.** No prompt; it prints the workspace, the old path and the new path (§23.2.4).
- **OD-4: yes in principle, deferred.** The operator first answered "4. YES", against the recommendation of only showing the line, then deferred it: "though we can defer the console relink for a minute". A console `/relink` through a console-only daemon method is written as A11-S4 (§23.2.5) and marked DEFERRED, not in this cut. Until it is called in, the console shows the line naming `delphi relink`.

The questions as they were put:

| OD | Question | Recommendation given | Answer |
| :-- | :-- | :-- | :-- |
| OD-1 | When a folder is a moved project, should Delphi relink it automatically, or ask first? | Ask once on a terminal (y relinks, N is remembered for that folder); never relink without a terminal. A copy is never relinked. | as recommended |
| OD-2 | Until it is relinked, should a moved project's folder fail closed to home scope only, or keep falling to the `default` project as today? | Fail closed (home only), so its learning does not land in the default project's layer. | as recommended |
| OD-3 | Should `delphi relink` ask "relink? [y/N]" before it writes, or relink at once and print what it changed? | Relink at once and print workspace, old path and new path. | relink at once |
| OD-4 | Should the console offer the relink itself (a `/relink` command through a new console-only daemon method), or only show the line naming `delphi relink`? | Only the line in this cut. | yes in principle; deferred (A11-S4) |

### 23.9 Review

None yet. Before approval, per `specs/133` §2.3 rule 5: a Council or witnessed Panel with Strategist and Red-Team seats, cited in `reviewed_by`. The red-team question to put: can a marker placed in a folder (a cloned repository, a download) make Delphi bind a project's memory to that folder without the operator's keypress? The deferred A11-S4 adds a mutating daemon method (`projects.relink`), so before that slice is built it needs a red-team read of its own. The question to put: can any caller other than the operator's console reach it, or make it relink outside its workspace or relink a copy?
