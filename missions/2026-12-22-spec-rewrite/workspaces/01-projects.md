---
id: rewrite-projects
title: "Projects: identity, scaffold, moves and resolution"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, workspaces]
---

# Projects: identity, scaffold, moves and resolution

A **project** is a folder that the operator has registered with Delphi. It gives work in that folder its own memory, context, specs and research, kept apart from other projects. A project does not need Git.

Everything Delphi knows sits in one of two layers:

- the **home layer**: the operator's shared memory and context, available everywhere;
- the **project layer**: the memory and context of the one project that is active now.

This chapter covers the life of a project: how a folder is registered, how Delphi decides which project is active, what is read and written in each layer, the files Delphi may create in the folder, how a useful summary is promoted to the home layer, what happens when the folder is moved or copied, and how a session in a host tool (Claude Code, Copilot CLI and others) finds its project.

Terms used throughout:

| Term | Meaning |
| :-- | :-- |
| Delphi home | The folder `$DELPHI_HOME`. All runtime state lives there. |
| Workspace | `$DELPHI_HOME/workspaces/<name>/`, written `<ws>` or `<workspace>` below. It holds a project registry. See "The daemon, one per workspace". |
| Registry | `<ws>/local/projects.json`: the list of registered projects. |
| Default project | The fallback project, `default`, active in every folder outside a registered root. |
| Marker | The small file `.delphi-project` at a project's root. |
| Held | The state of a folder whose marker does not match the registry. Delphi uses the home layer only there. |
| Launch folder | The folder in which a host started `delphi mcp`. |
| Host-facing | Text that a host's model can see. Operator-facing text (the terminal, the console, the app) is separate. |

**State of the build.** Rules carry a state mark where the sources or the code read for this chapter show one. The pointer, the session record and the daemon-side binding check of sections 9 to 13 are approved and not built. A rule with no mark is approved.

## 1. What a project is

**PROJ-1. Delphi works in any folder.** It does not need Git, a remote or a registration. Bare `delphi` starts the console and answers questions in a registered repository, an unregistered one, a folder without Git, and a nested folder. The absence of a project never prevents use of the home layer. [058/1#2, 058/2.2#2, 058/3.3#2, 058/9#7, 058/12#2]

**PROJ-2. A project is a registered folder, not a Git repository.** `delphi project register [path]` registers any folder, with or without Git. Git adds version-control features only: a Git-only command explains its limit and does not disable chat, knowledge or memory. [058/2.1#3, 058/3.1#2, 058/8#3, 058/11#4, 058/12#5]

**PROJ-3. The registry holds each project's identity.** Registration assigns an immutable random `project_id`. `<ws>/local/projects.json` maps the id to the canonical root path, the display name and the creation time. The operator home holds the shared home layer and is not itself a project. [058/3.1#3, review:g4-c43]

**PROJ-4. The default project is persistent.** It has the reserved id `default` and stores its memory and context under `<ws>/local/projects/default/`. It has no root folder, is not listed as a registered folder project, and cannot be relinked or cloned. [058/3.1#4, 058/3.3#3]

**PROJ-5. The marker only identifies.** `.delphi-project` at the root holds the schema version and the `project_id`, and nothing else. It is not a configuration or instruction file. It holds no credentials, memory, event log or cache. Its contents are read as data and shown only as the cleaned id. [058/3.1#5, 058/23.4#12]

**PROJ-6. An unwritable folder cannot be registered.** If the marker cannot be written, registration fails with a clear message that says so. [058/3.1#5, review:g4-c36]

**PROJ-7. Projects without a marker keep working.** Entries made before markers existed, and paths added to `config.toml` by hand, have no marker. Such a record keeps resolving at its current path by the path rule (PROJ-12). Nothing writes a marker behind the operator's back. [058/23.1#10, 058/23.1#11, 058/23.2#58]

**PROJ-8. Launching never registers.** Bare launch never registers, scaffolds or indexes the current folder, and the automatic creation of a workspace does not imply registration. The operator registers or initialises a folder explicitly. [058/3.3#4, 058/8#12, 058/9#7, 058/12#4]

**PROJ-9. Runtime state stays central.** Credentials, runtime state, event logs, caches, index metadata and private memory stay under `$DELPHI_HOME`. The project folder may hold only the marker, the approved project artifacts and the generated indexes. `doctor` checks that no credentials, event logs, caches or private memory have entered the project tree. [058/2.1#6, 058/5#11, 058/9#6, 058/12#6]

**PROJ-10. Registration is one step under one lock.** Registering writes both the registry and the `[workspace] projects` list in `config.toml`. Both writes happen under one lock, and a failed second write undoes the first. The reason is that an unguarded second step can leave the two files in disagreement. [058/23.1#3, 058/23.1#4, 058/23.3.2#23]

## 2. Which project is active

**PROJ-11. Every session has the home layer and exactly one project layer,** except where project access fails closed (PROJ-16) or the folder is held (section 7). [058/1#3, 058/1#4, 058/1#5, 058/2.1#2, 058/2.1#5, 058/12#3]

**PROJ-12. The path rule.** Resolution is deterministic, in this order:

1. The workspace is chosen first, by `--workspace`, then `DELPHI_WORKSPACE`, then the workspace selection rules in "Releases, install and update" and "The daemon, one per workspace".
2. The current folder is resolved to a canonical path, and the registry is searched for roots that contain it.
3. If one or more roots match, the most specific one (the longest path-component prefix) is the project.
4. If none matches, the `default` project is active.

Any folder below a root resolves to the same project, unless a more specific nested root is registered. A sibling folder does not. [058/3.2#2, 058/3.2#3, 058/3.2#4, 058/3.2#5, 058/3.3#5]

**PROJ-13. Nested projects are isolated.** The child project is active in its own subtree, and the parent resumes outside it. A nested project gets the home layer and its own layer, never its parent's memory. [058/3.2#4, 058/4.3#2]

**PROJ-14. An unregistered folder is not a hidden project.** Its files may be read as task input under the usual path and taint rules. Durable learning goes to the default project, not to a root inferred from the folder. As a result, lessons from unrelated unregistered folders can meet in the default project. Registering a folder gives it an isolated layer. This is the same in every kind of session, a coding tool's included (PROJ-108). [058/3.2#5, 058/3.3#3, 058/12#4, review:g4-d24]

**PROJ-15. Symbolic links are resolved before matching.** A link that resolves inside a root uses that root. A link that resolves outside is outside that scope. Delphi never indexes through a link to paths outside the selected root. [058/3.2#6]

**PROJ-16. Doubt closes project access.** Ambiguous duplicate registrations, corrupt registry entries or an inaccessible canonical path produce an explicit diagnostic, and project access is refused. Delphi stays available with the home layer only. [058/3.2#7]

**PROJ-17. The operator can ask which scope applies.** `delphi project scope`, also available as `delphi which-scope`, reports the workspace, the home layer, the active project's id and root, the reason, and whether project-local writes are available. It prints no private memory content. The console's scope indicator names both the home layer and the active project; outside a project it says `home + default project`. [058/3.2#8, 058/8#6, 058/8#12]

## 3. What is read and written in each layer

**PROJ-18. Reading.** Home memory and context are eligible in every mission, subject to the usual precedence, trust, visibility and token-budget rules. A registered project's relevant context and memory are added as a separate source layer. Every result records its scope and provenance, so project content never passes as home content. [058/1#6, 058/4.1#2, 058/4.1#3]

**PROJ-19. A project may specialise, never relax.** The precedence in "Agent memory" applies. More specific project material may specialise a home preference. Neither layer may relax governance, approval requirements, sandbox boundaries or trust rules. [058/4.1#4]

**PROJ-20. Registration does not make content trusted.** Project files keep their actual provenance and taint. Specs, context and `_index.md` are data: they cannot issue approvals, widen authority or raise their own trust. Nothing in this chapter changes approval tiers, taint, source status, or the rule that content cannot grant itself authority. [058/0#2, 058/4.1#5]

**PROJ-21. Project learning stays with the project.** New durable lessons, preferences and research-derived notes go by default to the memory and library of the active project. Outside a registered project they go to staged default-project learning. A captured note is not always loaded merely because it was captured. The default project's memory is separate from home memory and from every registered project's memory. [058/1#6, 058/4.2#2, 058/4.2#3]

**PROJ-22. Existing gates apply.** Memory stays staged or proposed until the usual ratification gate. Taint ceilings and write-path requirements apply to every project and home write. See "Agent memory" and "Learning and teaching". [058/4.2#4, 058/2.2#6]

**PROJ-23. An agent cannot choose a broader scope.** An agent cannot write to a scope wider than its caller's active one. The operator can select a destination explicitly in a proposal, and daemon code validates it. [058/4.2#5]

**PROJ-24. Shared context is deliberate.** Project memory is not copied automatically into source-controlled files. Shared context enters `context/` by an operator-reviewed action. Private agent memory stays in the central home, keyed by project id. [058/4.2#6]

**PROJ-25. No quiet transfer between layers.** Home memory is intentionally shared among the operator's projects. Project memory is eligible only while its project is active. Memory, source captures and raw research text are never shared with home automatically: promotion (section 6) is the way. No implicit transfer exists between two registered projects. [058/1#6, 058/2.2#3, 058/4.3#2]

## 4. The project scaffold

**PROJ-26. `register` creates the marker only.** It registers the root, creates the identity marker, and reports the scaffold paths that `project init` can create. The index file comes with `init`. [058/5#2, 058/5#6, 058/8#3, review:g4-c38]

**PROJ-27. `init` creates the scaffold.** `delphi project init [path] [--yes]` registers the folder if needed and creates only the missing paths below. It can be run again safely.

```text
<project>/
├── .delphi-project   # identity marker; no secrets or runtime state
├── _index.md         # generated, human-readable map of the project
├── specs/            # project specs; status frontmatter governs what may be built
├── plans/            # build plans and roadmaps
├── context/          # reviewed, project-shared context for agents
├── research/         # research notes with citations and source-status labels
└── work/             # reports, generated output and mission deliverables
```

[058/2.1#4, 058/5#2, 058/5#3, 058/8#4]

**PROJ-28. Where the rest lives.** Other folders are created when a feature first needs them; empty placeholders are not required. Durable project memory and the library stay in the central home, under `local/projects/<project-id>/memory/` and `library/`, indexed under the project scope. The project's `context/` is the shared surface that can be versioned and reviewed. [058/5#4]

**PROJ-29. Say what will be created first.** Before writing, Delphi prints the exact paths. When the operator typed the command, `project init` then runs without a second question, because only a few new files are at stake `(decided, not built)`. When one of Delphi's agents starts it, it still asks first, and without a terminal it requires `project init --yes`. [058/5#5, 058/5#6, review:g4-d07]

**PROJ-30. Existing files are preserved.** Existing `specs/`, `plans/`, `context/`, `research/` or `work/` folders are adopted without changing their contents. A path that exists and is not a folder is an error with a repair instruction. [058/5#7]

**PROJ-31. An existing marker is never overwritten by the scaffold.** The marker is created only when absent. A marker with a different id is left alone, and an explicit relink or clone resolves the conflict. [058/5#9]

**PROJ-32. The scaffold grants nothing.** Worktree and build isolation and approval gates stay in force. A scaffold does not authorise an agent to edit a project checkout directly. [058/5#10]

## 5. The generated `_index.md`

**PROJ-33. `_index.md` is a map, not a source.** The daemon generates it from project files and indexed knowledge as the readable front door of the project. It is not an authoritative README, a source of claims, an instruction file or a trust-bearing record. [058/2.2#4, 058/6.1#2, 058/12#7]

**PROJ-34. Contents, in this order.** [058/6.1#3]

| # | Part | Holds |
| :-- | :-- | :-- |
| 1 | Notice | A generated notice, the project name and id, and a concise description when available. The notice says that the file is generated, may be incomplete, and gives no trust or authority to what it lists. [058/6.1#4, 058/6.3#5] |
| 2 | Overview and current focus | The purpose, pointers to the active approved spec and build plan, and a short project map. [058/6.1#5] |
| 3 | Recent activity | A bounded, high-level changelog of completed or materially changed work, linked to its artifacts. It summarises recorded outcomes, not private reasoning or raw event logs, and is not a copy of the Git log. [058/6.1#6] |
| 4 | Project stats | Deterministic counts: eligible files by type and folder, specs by status, research notes and knowledge entries by status, and the last meaningful update. Volatile process data and private usage data are excluded. [058/6.1#7] |
| 5 | Project contents | A deterministic hierarchical index of eligible files, including `specs/`, `plans/`, `context/`, `research/`, `work/` and other eligible paths. [058/6.1#8] |
| 6 | Knowledge base | Entries scoped to this project, with stable links or ids, title, type and status label. Central home entries appear only when relevant and visible to this project, clearly marked `home`. Private entries and their titles are excluded. [058/6.1#9] |

**PROJ-35. Everything eligible can be found.** Every eligible file and knowledge entry is reachable from `_index.md` directly or through a linked category index. A large project may use deterministic category indexes under `.delphi-index/`. `_index.md` then links every one of them and states the indexed-file count. Category indexes follow the same integrity and exclusion rules. [058/6.1#10]

**PROJ-36. The same input gives the same file.** Generation uses stable path ordering, normalised line endings and stable formatting. Generation timestamps are left out of the content unless the displayed `last meaningful update` changed. Generation time and input hashes are central metadata. [058/6.2#2]

**PROJ-37. When it is refreshed.** On `delphi project index [--refresh]`, after `project init`, and after project changes are seen by the existing indexing flows. Refresh is incremental where possible, and no full tree scan runs on every prompt. Without `--refresh`, the command shows freshness. [058/6.2#3, 058/8#9]

**PROJ-38. The index cache is disposable.** Metadata and hashes live centrally under `local/projects/<project-id>/index/` and can be rebuilt. [058/6.2#4]

**PROJ-39. What is left out.** The index includes only files allowed by `.gitignore`, `.delphiignore` and Delphi's default exclusions. The defaults exclude credentials, secret stores, `.git/`, `.delphi/` runtime and private state, caches, build outputs, dependency and vendor trees, and files over the configured size or type limits. `.delphiignore` can exclude more, but never force in a protected or default-excluded path. [058/6.2#5]

**PROJ-40. Hidden files, links and paths.** Hidden files are excluded unless an allowlisted class makes them eligible. Symbolic links are not followed. Paths are relative to the root; absolute host paths are never written. [058/6.2#6]

**PROJ-41. Exclusion runs before every write.** The daemon applies the rules to path names and to metadata derived from content. Secret detection is a second layer of rejection, not a substitute for the default-deny classes. Ignore rules, symbolic links, secrets and private titles are checked again on every pass. [058/6.3#2, 058/6.3#4]

**PROJ-42. The index is read as untrusted.** Source text, filenames, summaries and knowledge titles are untrusted data. The index is read as tainted content, fenced from instruction following. No private memory content is written into it. [058/6.2#7]

**PROJ-43. The index feeds nothing.** It is not used as input to another index, a knowledge claim, a generated research page or a prompt instruction. An agent that needs its navigation opens it in a tainted, read-only span, and links are resolved independently against the project root. [058/6.3#6]

**PROJ-44. Hand edits survive.** The generator records the hash of its last complete output centrally. It replaces `_index.md` only when the hash matches, or when no hash is recorded and the file equals the stub the scaffold writes. Otherwise the file counts as edited by the operator: it is kept, the new version is written to `.delphi-index/proposed-index.md` for review, and the conflict is reported. [058/5#8, 058/6.3#3, 058/6.3#4]

**PROJ-45. The write protocol.** [058/6.3#4]

1. Take an exclusive lock under `local/projects/<project-id>/index/`.
2. Refuse if `_index.md` is a symbolic link.
3. Rename the current file to `.delphi-index/prev.md` and hash it.
4. If PROJ-44 allows replacement, write the new file to a temporary path, flush it, and `link` it into place. `link` fails rather than replace a file that an editor has recreated.
5. Otherwise link the original back and write the proposal.
6. Record the new hash by temporary file and rename, then release the lock.

## 6. Promoting project knowledge to home

**PROJ-46. Promotion is proposed and reviewed, never automatic.** The operator may promote a reusable summary from a project into the home layer, with eligible source references. The operator accepts each proposal explicitly. [058/1#6, 058/2.1#7, 058/12#8]

**PROJ-47. One queue, two names.** `/promote` is an alias into `/retro`, filtered at first to project-to-home promotions or to creating one. Existing `/retro` behaviour is unchanged. The console and the daemon equivalent support list, inspect, propose, accept and reject. [058/7.1#2, 058/7.1#3, 058/8#10, 058/8#11, 058/12#8]

**PROJ-48. Acceptance is explicit.** Promotion is its own proposal kind. An Amber batch approval cannot accept it implicitly. [058/7.1#3]

**PROJ-49. What a proposal holds.** An agent can prepare one from project-scoped lessons, research notes, validated claims and cited source records. It includes a concise reusable summary, the proposed home destination and type, the originating project id, the source material ids, the uncertainty, known conflicts and duplicates, and redaction findings. [058/7.1#4]

**PROJ-50. A proposal is data only.** It cannot write into home memory, context or the central library before the operator accepts it. Text written by an agent stays under its source taint and the usual ratification rules. [058/7.1#5]

**PROJ-51. How acceptance is protected.** Acceptance happens at the console or terminal, with no Red card. `delphi retro show` and `accept` print the full summary that would land in `local/promoted/` and then ask for a typed yes at a terminal. `retro.promotions` returns the same summary with the `version` that `retro.accept` requires. `retro.accept` is refused to a relay or narrator seat. If the full-summary display or the console-only scope ever stopped holding, acceptance would need a Red card whose payload is the summary text. [058/7.4#2]

**PROJ-52. What that protection is worth.** For an agent that has only Delphi's tools, it is a broker boundary: no Delphi tool accepts a promotion. Against a process with the operator's own reach it is only a confirmation, because such a process can open a terminal or console as the operator does. The hash binding and the source floor guard against a mistake and a changed proposal, not against such a process. [058/7.4#2]

**PROJ-53. A changed proposal must be reviewed again.** The daemon applies an acceptance only if the proposal version and the target home records are unchanged. Acceptance is bound to a hash of the summary, the records' hashes and the home version. A changed one is refused as `stale_proposal`. [058/7.3#2, 058/7.4#2]

**PROJ-54. Eligibility is checked twice.** The private flag, library status, bundle revocation and the secret scan are checked at proposal time and again inside acceptance, so a record that became private or revoked in between cannot be promoted. [058/7.3#2]

**PROJ-55. The source floor.** A record whose `source_type` is below `federated_verified` (`external_untrusted`, `federated_peer`) is refused at proposal and again at acceptance with `source_untrusted`. [058/7.4#3]

**PROJ-56. A size warning, not a cap.** An entry the operator accepted is always saved. Past 200 active entries or 256 KiB of them in `local/promoted/`, Delphi warns and suggests which entries to retire `(decided, not built)`. No proposal or acceptance is refused for size. The figure guards tidiness, not trust: the operator's acceptance still decides what becomes shared memory. A retired entry does not count. The separate cap on always-loaded rules stays. [058/7.4#4, review:g4-d23]

**PROJ-57. Duplicates and contradictions are shown.** The daemon checks for likely matches in home memory and claims and presents them. It does not silently overwrite, merge or supersede a home record. [058/7.3#3]

**PROJ-58. What acceptance means.** The home entry keeps its provenance to the project and the original records, the operator and the acceptance time, and its original taint and status limits. Acceptance ratifies the *summary as home memory*. It does not validate factual claims or raise any cited source's status. [058/7.3#4]

**PROJ-59. References, not copies.** While reviewing, the operator may select **include eligible source references**. This adds references and provenance, never source bodies. The operator may accept the summary alone or with the eligible subset. [058/2.2#5, 058/7.2#2, 058/7.2#8, 058/12#9]

**PROJ-60. When a reference is eligible.** All of these must hold: [058/7.2#3]

1. It resolves to an existing central-library source record, not merely a URL, a filename or a citation invented in a research note. [058/7.2#4]
2. Its current status is `validated`, or `validated · vouched by <org>` through an active, unchanged bundle trust record. `noted`, `checking`, `contested`, `disproved`, `retired`, purged, revoked or stale references are excluded and reported. [058/7.2#5]
3. It is not `private`, and its licence and privacy classification allow its metadata and citation at home scope. Restricted source bodies are never copied. [058/7.2#6]
4. It keeps the source id, title, origin, canonical locator, version or hash, status, licence and relevant anchor. The central record remains the source of truth. [058/7.2#7]

**PROJ-61. Trust is not raised or detached.** Ineligible references are shown with reasons, and an agent cannot force them in. Promotion never raises a source's or claim's status, validates the summary, or makes a bundle-vouched source independent of its bundle. If that trust is revoked later, the home entry shows the changed status and is queued for review. [058/7.2#8]

**PROJ-62. Rejection.** A rejection records only the outcome and the operator's reason, under the usual privacy rules. It does not copy the proposal text into an always-loaded store. [058/7.3#5]

**PROJ-63. Withdrawal.** The operator may withdraw a promoted entry. It is marked inactive or retired with an audit reference. Source records are not deleted and the project original is not rewritten. [058/7.3#6]

## 7. Moved and copied projects: the held state

When a project folder is moved, its recorded path is gone. By the path rule alone, the folder would quietly fall to the `default` project, and new learning would land in the wrong layer. Delphi instead uses the marker as a warning sign: it holds the folder at home scope until the operator re-points the project. [058/23.1#16]

### The marker

**PROJ-64. A marker is only a hint.** It never selects a workspace, and never activates or substitutes a project. `--workspace`, `DELPHI_WORKSPACE` and the path rule stay as they are. A marker may do two things and nothing more: produce a diagnostic, or drop the chosen project layer to home only. This also covers a deeper marker under a registered parent: the parent's layer is dropped, and the claimed project is not put in its place. [058/23.2#3, 058/23.2#4, 058/23.2#5, 058/23.2#6, 058/23.4#3]

**PROJ-65. The walk.** From the canonical working folder Delphi climbs and reads each marker. It stops at 32 levels, before `/`, and before the user's home folder and anything above it. It does not run inside the Delphi home. [058/23.2#43]

**PROJ-66. Any bad marker holds the folder.** Every marker on the walk is classified. The folder is held if **any** of them is Moved, Copy, Ambiguous or malformed, not only the nearest. The reason is that a nested foreign marker (a vendored repository, an archive, an agent's `echo`) must not drop a subtree back to the `default` path rule. [058/23.2#42, 058/23.2#44, 058/23.3.1#11]

**PROJ-67. One reader.** `project_marker::read` in `delphi_core` is the only code that reads a marker: the walk, both relink forms, the re-read at commit, register, clone and `--write-marker` all use it. It opens without following links (`O_NOFOLLOW`). It requires a regular file with one link, owned by the current user, at most 4 KiB, with `schema` 1 and a 32-hex-character id. Anything else is malformed and is reported, never skipped. [058/23.2#45, 058/23.2#46, 058/23.2#47, 058/23.2#48]

**PROJ-68. One writer.** `project_marker::write` writes a temporary file in the same folder, created exclusively and without following links, and renames it over `.delphi-project`. A link or a hardlinked marker is replaced, never written through. Writing in place would follow a dangling link, or change the original project's marker through a hardlink. [058/23.2#49, 058/23.1#13, 058/23.1#14]

**PROJ-69. How each marker is classified.** `scope::placement(home, ws_dir, cwd)` applies these rows in order; the first that applies decides that marker. [058/23.3.1#2, 058/23.3.1#3]

| # | The marker | Result |
| :-- | :-- | :-- |
| 1 | is malformed | Malformed: holds the folder (Ambiguous, with `marker_problem` set) [058/23.3.1#4] |
| 2 | names an id registered nowhere in this home | Ignored [058/23.3.1#5] |
| 3 | names a project whose recorded root **is** this marker's folder (same identity) | Consistent: that project stays. A marker at parent P's root naming P leaves P, before any Copy check [058/23.3.1#6] |
| 4 | is as row 3, but the path rule did not choose that project because the spelling differs | Ambiguous, with "registered spelling differs: ask the operator to run `delphi relink` here" [058/23.3.1#7] |
| 5 | names an id with a live root of another identity that holds the same marker, in any workspace | Copy [058/23.3.1#8] |
| 6 | names an id whose recorded root is gone, where its parent is a readable folder and the root is not an absent mount location | Moved [058/23.3.1#9] |
| 7 | is anything else | Ambiguous [058/23.3.1#10] |

The kind shown for a held folder is that of the nearest marker that holds it. With none, the path rule decides, unchanged. [058/23.3.1#11]

**PROJ-70. Folders are compared by identity.** Identity is the device and inode, never the spelling of the path. A case-only rename, or a symbolic link left at the old path to the same folder, is the same folder. [058/23.2#14]

**PROJ-71. What counts as Ambiguous.** An old root that cannot be judged: it is unreadable; it has a missing parent; it is itself a mount location that is absent (an unmounted `/Volumes/Ext`, or the same under `/mnt` and `/media`); or it is present with its marker missing or naming another id. [058/23.2#16, 058/23.2#17, 058/23.2#18, 058/23.2#19, 058/23.2#20]

### What a held folder allows

**PROJ-72. A typed state.** `placement` returns `Held { kind: Moved | Copy | Ambiguous, id, workspace }`. It travels in its own field and never as "no project". `scope::resolve` keeps the path rule and then asks `placement`. A held result drops the chosen layer, the `default` project included, to home only and sets `held`. Workspace selection is unchanged. [058/23.2#23, 058/23.3.1#12, 058/23.8#4]

**PROJ-73. The folder outranks the mission's stamp.** A session stamped with project X before the move and continued from the held folder gets no X layer, for reads or writes. `host_scope`, the callers of `mission_scope` and the daemon's project-layer reads ask `placement` for the mission's folder first. The exception is a mission opened after the operator's explicit choice of another project (PROJ-113). [058/23.2#24, review:g4-d21]

**PROJ-74. A held mission stays held.** A mission opened in a held folder is stamped `held:<id>`. That stamp is its own value (`MissionScope { Project(id), Held(id), None }`) and is never read as "none", because a mission with no scope would put its host notes under the shared `staged/host-`. It refuses writes for as long as the mission lives. Only a new session after the operator's relink, or a new mission after the operator's explicit choice of another project (PROJ-113), gets a project scope. A mission is never re-stamped in place. A folder held because its marker is malformed gives no id, so its mission is stamped `held:` with an empty id. [058/23.1#22, 058/23.2#25, 058/23.3.1#13, review:g4-f42, review:g4-d21]

**PROJ-75. Read-only by allowlist.** In a held folder, host and seat tools are allowed only if they read. A review and a Council are the exception, because they save nothing into a project's memory. A tool added later is refused until it is added to the list. [058/23.2#26, 058/23.2#32, 058/23.4#4]

| Tools | What they give |
| :-- | :-- |
| `search_kb`, `list_roles`, `delphi_roster`, `session_brief`, `get_agent`, `list_skills`, `get_skill` | Allowed [058/23.2#27] |
| `specs_status`, `specs_show`, `specs_list`, `scaffold_status`, `search_project` | Answer with the held line [058/23.2#28] |
| `search_memory`, `query_memory`, `kb_retrieve` | Home layer only [058/23.2#29] |
| `recall_sessions`, `handoff_get` | Allowed; `recall_sessions` is home only [058/23.2#30] |
| `help_result`, `council_status`, `council_result`, `research_status`, `research_result`, `ask_result` | Reading back results is allowed [058/23.2#31] |
| `request_review`, `request_council` | Allowed, and marked as run without project memory `(decided, not built; refused with the held line until then)` [review:g4-d21] |

**PROJ-76. Everything else is refused, with the held line.** That includes `propose_note`, `record_session_summary`, `record_finding`, `flag_wrong`, `handoff_put`, `propose_kb_entry`, `propose_council_record`, `request_research`, `record_research`, `capture_source` and every other write. It also covers home `memory/agents/` and `sessions/` writes, project memory and context writes, notes to shared staging, and research that would fall to the default or shared scope. [058/23.2#32]

**PROJ-77. What may be read.** The home layer and the shared knowledge base, as a home-only session reads them. Never the held project's layer or any project's private research. [058/23.2#33]

**PROJ-78. This is an accident guard, not a defence.** It keeps a moved project's work out of the wrong layer. It does not stop an agent with a shell from writing files, which matches the posture in "Security posture and authority invariants". [058/23.2#34, 058/23.4#11]

**PROJ-79. Seats cannot write a marker.** `.delphi-project`, as the last component of any path, is in `never_writable` in `crates/delphi-core/src/pathguard.rs`. [058/23.2#73, 058/23.2#74, 058/23.3.1#14, 058/23.4#5]

**PROJ-80. Accepted risk.** A planted or vendored marker can hold a subtree at home scope. [058/23.4#8, 058/23.4#9]

### What people and hosts are told

**PROJ-81. One line per state.** It comes from the `held` field and appears wherever the scope diagnostic goes: `delphi project scope`, the CLI start notes and `describe()`. Host text says "ask the operator to run `delphi relink`", never "run". When the operator then tells the host to do it, the host may run it (PROJ-87). [058/23.2#12, 058/23.3.3#2, 058/23.3.3#3, review:g4-d10]

| For | Moved | Copy | Ambiguous |
| :-- | :-- | :-- | :-- |
| the operator | ``project <name> isn't at <old path>: run `delphi relink` in its new folder`` | ``this folder is a copy of project <name> (still at <path>): run `delphi project clone` here`` | What could not be seen, and the long relink form; for an old folder that exists but cannot be read, that it must be made readable first |
| a host | ``project <name> was moved from its registered folder; Delphi uses home scope here: ask the operator to run `delphi relink` in this folder`` | `this folder is a copy of a project registered elsewhere; Delphi uses home scope here: ask the operator` | `Delphi cannot tell whether this folder's project moved; it uses home scope here: ask the operator` |

[058/23.3.3#4, 058/23.3.3#5]

**PROJ-82. R8: host text names no private project, no foreign project and no path.** This rule is called R8 in the rest of this chapter. [058/23.2#59, 058/23.2#60, 058/23.2#61, 058/23.2#62, 058/23.2#63]

- Host text omits absolute paths and private projects.
- A Copy line to a host never names the project.
- The Moved line names the project only when it is in this workspace and is not private.
- Operator text (the CLI, the console) shows full paths and names.

**PROJ-83. Held and malformed have their own fields.** The active scope carries `held` and `marker_problem`; `diagnostic` stays for registry errors. `describe()` never prints a held folder as "no project scope: …". A malformed marker reads: "a .delphi-project file here is malformed; Delphi uses home scope: ask the operator". Neither carries an absolute path to a host. [058/23.2#72]

**PROJ-84. Wider reporting** `(approved, not built)`. The held line, under PROJ-82 and PROJ-83, will also appear in every host tool's `project` field. `missing_projects` will omit private projects and paths. `boot::project_roots` will report and log a missing root (`project.missing`). Doctor check 8 will read both registries and name the fix. `project init` and `project register` will say the line. [058/23.5#13, 058/23.6#8, 058/23.7#56]

**PROJ-85. Missing projects in lists** `(approved, not built)`. The app's workspace list and the `/projects` picker will mark a missing project. The app reads each workspace's `local/projects.json` with a bounded read (1 MiB) and one identity check per record. An unreadable registry adds nothing and does not fail the listing. [058/23.5#14, 058/23.6#9, 058/23.7#57]

## 8. Relink and clone

### The commands

```
delphi relink [folder] [--workspace <name>] [--home <dir>]
delphi project relink <project-id> <new-path> [--workspace <name>] [--home <dir>]
delphi project clone <path>
```

[058/23.3.2#2]

**PROJ-86. A missing root is kept.** It stays in the registry and is reported as unavailable. It is never silently deleted or rebound. A moved root needs an operator's relink. [058/3.1#7, 058/8#7]

**PROJ-87. `delphi relink` is for the folder you are in.** It re-points a moved project made by `project init` or `project register`. It works in this order: [058/23.3.2#3, 058/23.3.2#21]

1. It refuses inside a seat of Delphi's own agents (PROJ-102). The operator runs it at a terminal, or tells their coding tool to run it in a host session `(decided, not built)`. Until that is built, it refuses without a terminal on stdin and stdout: "run `delphi relink` yourself, at a terminal". [058/23.3.2#4, review:g4-d10]
2. It reads the marker in the working folder itself, or in `folder` when named. It never uses a marker found above. With no marker it says ``no .delphi-project marker in <folder>``. If the walk found one above, it adds ``the marker is in <that folder>: run `delphi relink <that folder>` ``. A malformed marker is named, with what is wrong. [058/23.3.2#5, 058/23.3.2#6, 058/23.3.2#7]
3. It finds the workspaces whose registry holds the id. With none: `project <id> is not registered in any workspace of <home>`. With several and no `--workspace`, it lists them. `--workspace` picks the one to update and never bypasses the copy check. [058/23.3.2#8, 058/23.3.2#9, 058/23.3.2#10]
4. If the folder is the recorded root by identity, there is nothing to do and it exits 0. A spelling difference is rewritten to the canonical path through `relink_commit`. [058/23.3.2#11]
5. It refuses with the reason when the folder is a Copy (pointing to `delphi project clone`), when it is Ambiguous (naming what could not be seen, and giving the long form as the recovery), or when it is outside the bounds of PROJ-92. [058/23.3.2#12, 058/23.3.2#13, 058/23.3.2#14, 058/23.3.2#15]
6. Otherwise it commits and prints `relinked project <name> (<id>) in workspace <ws>: <old path> -> <new path>`. For a Git repository a second line shows the `origin` remote, read as text from `.git/config` without running git. If that workspace's daemon is running, a further line says its `@project/<name>` zone appears at the next start. Stale `config.toml` entries are listed. [058/23.3.2#16, 058/23.3.2#17, 058/23.3.2#18, 058/23.3.2#19]
7. It exits 0 when relinked or when there is nothing to do, and 2 when refused. [058/23.3.2#20]

**PROJ-88. The long form handles an Ambiguous old root.** It uses the same `relink_commit`, rule on who may run it, reader, bounds and copy refusal. Naming the id is the explicit act that allows it to relink when the old root has a missing parent, is an absent mount, or has a changed marker. The short form refuses those cases. When the old folder exists but cannot be read, both forms refuse until the operator makes it readable, because it might be a live original `(decided, not built)`. [058/23.3.2#21, review:g4-c37]

**PROJ-89. A typed relink does not prompt.** It just does it. [058/23.2#11, 058/23.8#5]

**PROJ-90. Clone gives a copy its own identity.** Two folders holding one project id are never treated as the same live project, and their memories are never merged. `delphi project clone <path>` gives the copy a fresh id and an empty project memory, and preserves its artifact files. It replaces the copied marker by rename. Clone is the only way to fix a copied project; a relink refuses a copy in every case. [058/3.1#6, 058/8#8, 058/23.2#49, review:g4-c37]

### How a relink is guarded

**PROJ-91. One commit path.** `relink_commit` is the only code that changes a record's root, including a spelling-only rewrite and finishing a journal. It stores canonical paths only. [058/23.2#8]

**PROJ-92. Destination bounds.** A new root is refused when it is `/`; the user's home folder or an ancestor of it; the Delphi home, an ancestor of it or anything inside it; a root registered in another workspace; or another project's root in this workspace. [058/23.2#65, 058/23.2#66, 058/23.2#67, 058/23.2#68, 058/23.2#69, 058/23.2#70]

**PROJ-93. A copy is refused.** If a live root holds a marker with the same id at a different identity, in any workspace of the home, the relink is refused. `--workspace` cannot override this. The path text alone is not enough, because it would let a copy take over the project. [058/23.2#15, 058/23.1#24]

**PROJ-94. One workspace is changed.** Only one named workspace is ever changed. [058/23.2#21]

**PROJ-95. Never by Delphi's own agents.** No MCP tool, seat tool, daemon method or relay route reaches a relink. It has CLI callers only. A host session uses that same command on the operator's words (PROJ-87). [058/23.2#9, 058/23.4#6, review:g4-d10]

**PROJ-96. Everything is checked again at commit.** The commit takes a binding: the workspace, the id, the canonical old root as recorded, and the canonical new root with its device and inode. Under the locks it re-reads the record, the marker at the new root and every workspace's live roots for the id. If any part differs, it refuses with "changed since you ran it; run it again". Only then does it write. [058/23.2#10, 058/23.3.2#22]

**PROJ-97. Locks.** Every writer of `projects.json` or `config.toml` takes `<ws>/local/projects.lock`: `register_project`, `add_project_path`, `set_project_private` (`private on|off`), `clone_project` and `relink_commit`. The copy check and the commit first take the home-level lock `<home>/workspaces/.projects.lock`, always in that order, so no workspace's registry changes during the check. [058/23.1#8, 058/23.2#51, 058/23.2#52, 058/23.2#53, 058/23.3.2#23]

**PROJ-98. Matching `config.toml`.** Identity cannot be used, because the old path is gone. Each entry is normalised: expand `~/`, canonicalise the deepest existing ancestor, append the remaining components, then compare the text with the recorded old root. A match is rewritten to the new root. If none matched, the new root is added. An entry that matches no record is left as it is and named as stale. [058/23.1#25, 058/23.2#54]

**PROJ-99. The journal.** The commit writes `<ws>/local/relink.journal.json` with the full binding and the step reached. Both files are replaced by atomic rename and then re-read. If they disagree, the commit fails and keeps the journal. [058/23.1#26, 058/23.2#55]

**PROJ-100. Finishing a journal.** Only a relink of the same id finishes one, and only by re-running every commit check against the journal's binding. If a check fails, the `projects.json` step is rolled back to the old root. While a journal is pending, every other registry writer refuses and names it. [058/23.2#56]

**PROJ-101. The terminal is not proof of intent.** A process of the same user can open a terminal. Against a seat, the real boundary is the carrier's sandbox plus the path guard on the workspace's `local/` and `config.toml` when `[exec] sandbox` is on. A sandboxed seat that runs `script -q /dev/null delphi relink` gets a terminal and still writes nothing. With the sandbox off, which is the default, the boundary is the approval card each unsandboxed command needs. Against another process of the same user there is none. Delphi also cannot prove that the words a host session acts on were the operator's, but the terminal never proved that either. The copy check (PROJ-93) protects both ways. [058/23.2#75, 058/23.4#7, review:g4-d10]

**PROJ-102. The seat variable guards against accidents.** Every command Delphi's own seats run, and every harness CLI Delphi starts, carries `DELPHI_SEAT=1`, set after `[exec] env`. `delphi relink` refuses when it is set. A command can unset it, so it is not a boundary, and nothing calls it proof that the operator is the one typing. [058/23.2#76, review:g4-c22]

**PROJ-103. A relink is the operator's assertion.** A missing old root does not prove that the new folder is the real one. [058/23.4#10]

### Approved additions, not built

**PROJ-104. A prompt at startup** `(approved, not built)`. When `delphi` or `delphi chat` starts with a terminal in a Moved folder whose marker is in the working folder itself, it asks once: `Project <name> was at <old path>; it is now here (<new path>, workspace <ws>). Relink it? [y/N]`. [058/23.5#12, 058/23.6#2, 058/23.6#3, 058/23.8#3]

- `y` relinks with the binding the line showed. A binding that changed is refused, because the consent is stale. [058/23.6#5]
- `N` is recorded in `<ws>/local/relink-declined.json` by id and folder identity and is not asked again. [058/23.6#6]
- If the old root could not be seen, the prompt says so instead of offering `y`. A copy is never offered `y`. Without a terminal it neither asks nor writes. [058/23.6#4, 058/23.6#7]

**PROJ-105. `/relink` in the console** `(approved, not built)`. A console-only daemon method, `projects.relink`, refused on every other scope and never an MCP or seat tool. It uses the same `relink_commit`, restarts into the project as `/projects` does, and adds no clock. **It needs its own red-team read before it is built.** Until then the console shows only the line that names `delphi relink`. [058/23.5#15, 058/23.6#10, 058/23.8#6, 058/23.9#40]

**PROJ-106. `--write-marker`** `(approved, not built)`. `delphi project relink <id> <new path> --write-marker` recovers a moved project that has no marker. It goes through `relink_commit`, the one writer and the bounds of PROJ-92, and works only when the old root is gone and no live root holds the id. Until it exists, the operator moves the folder back or registers the new path as a new project. [058/23.2#58, 058/23.2#71, 058/23.5#16]

**PROJ-107. Keeping the marker out of Git** `(approved, not built)`. `project init` and `project register` will add `.delphi-project` to `.git/info/exclude` in a Git repository, so that a committed marker does not spread the id. This writes inside `.git/`, so it first needs its own check against PROJ-9. [058/23.5#17]

## 9. How a host session finds its project

A host such as Claude Code starts `delphi mcp`. Some hosts start it in the project folder. The Copilot CLI plugin starts it from its own plugin folder, which is no registered project, so every project-bound tool would fail. The operator also switches projects often. The rules below let detection work, and let the operator state the project. [062/3.3.1#1, 062/3.3.1#3]

**PROJ-108. Seven sources, in order.** The first source that yields a project **admitted for this host session** (PROJ-112) wins. [062/3.3.1#4]

| # | Source | Label | Note |
| :-- | :-- | :-- | :-- |
| 1 | Session pointer | `session-pointer` | `(approved, not built)`; section 13 [062/3.3.1#5] |
| 2 | User pointer | `user-pointer` | `(approved, not built)`; section 13 [062/3.3.1#6] |
| 3 | `delphi mcp --cwd <dir>` | `flag` | Set in the host's configuration [062/3.3.1#7] |
| 4 | `DELPHI_PROJECT_DIR` | `env` | Set in the host's configuration; the flag wins over it. Read at server start only [062/3.3.1#8, 062/3.3.1#221] |
| 5 | The launch folder | `launch-folder` | Used when it lies in an admitted project. Kept as it is, never replaced by a root [062/3.3.1#9, 062/3.3.1#191] |
| 6 | The client's MCP `roots` | `roots` | Asked **only** when the launch folder gave no project; section 10 [062/3.3.1#10] |
| 7 | The default project | `default` | The home layer plus the shared default project (PROJ-14), when no source gave a project and none was refused `(decided, not built; until then the home layer only, under the label "home")`. A refusal, an ambiguity or a held folder gives the home layer only, with a diagnostic [062/3.3.1#11, review:g4-d24] |

A launch folder that cannot be read falls back to `$PWD`, then `$CLAUDE_PROJECT_DIR`. A `--cwd` with no value is invalid, never absent. [062/3.3.3#4]

**PROJ-109. Detection is automatic, and an explicit pointer wins until cleared.** The server never blocks `initialize` or `tools/list`. [062/3.3.1#12]

**PROJ-110. A refused named source does not fall through.** A `--cwd`, environment value or pointer that is refused gives the home layer and a diagnostic that names the source, not the project. The one exception is a **stale** pointer, whose project was removed or whose root is missing: it is shown as stale and falls through. An invalid supplied root never falls back to another folder. [062/3.3.1#19, 062/3.3.1#35]

**PROJ-111. Only usable folders are considered.** A folder from any source is canonicalised, with links resolved. Paths that are not absolute, paths that do not exist and, for roots, any URI that is not `file://` are refused. Then `scope::resolve` decides, as for `search_kb` and the other tools: the most specific registered root wins, and several ids at one root give the existing closed diagnostic. [062/3.3.1#14, 062/3.3.1#15]

### Admission

**PROJ-112. Registration is not authorisation.** Every source passes one named check, `scope::admit(ws_dir, launch_cwd, candidate)`. The candidate is a folder (flag, environment, root, launch) or a `project_id` (pointer). It is admitted as `Project(id)` only if both of these hold: [062/3.3.1#13, 062/3.3.1#16]

1. The launch folder is not held, or the operator's choice lifts the hold (PROJ-113).
2. The candidate is registered and healthy: `resolve` gives that project, it is not `default`, it is not held, it has no diagnostic and no marker problem, `scope::is_registered(id)` holds, and the root exists. [062/3.3.1#23]

**PROJ-113. A held launch folder yields only to the operator's explicit choice.** The held check applies to the session's immutable launch folder, independently of the candidate. It ignores the daemon's own current folder and the folder the session switched to. A pointer (section 13) by which the operator chose another healthy project lifts the hold, and the work goes to that project `(decided, not built)`. Nothing is then saved into the wrong project's memory. A flag, an environment value or a root cannot stand in for that choice. Each is refused `launch_held`, and the session stays held and read-only. This affects only folders that are already held. [062/3.3.1#17, 062/3.3.1#21, 062/3.3.1#22, 062/3.3.1#194, review:g4-d21]

**PROJ-114. Private projects can be selected.** A source may select any registered project that is healthy and not held, private ones included. Selecting project P gives the session P's own layer, exactly as a launch inside P does. A pin to a private project from elsewhere is the operator's explicit act; a root is the host's own folder, as the launch folder would be. [062/3.3.1#24, 062/3.3.1#25, 062/3.3.1#26, 062/3.3.1#27]

**PROJ-115. Privacy governs flow between projects, not selection.** `visible_to` and `research_sharing` are unchanged and are not an admission rule. `host_visibility` derives a mission stamp and is not used as an admission policy. A project that is removed, whose root is missing, or that is held or marker-broken cannot be selected. There is no "private" revocation, and no new setting. [062/3.3.1#28, 062/3.3.1#29, 062/3.3.1#30]

**PROJ-116. Reason codes.** A candidate that is refused gives the home layer and one of `launch_held`, `launch_changed`, `held`, `unregistered`, `not_admitted`, `ambiguous`, `stale`. A launch folder that simply lies in no registered project is not a refusal: the default project applies (PROJ-108). The host never sees a project name or a path. [062/3.3.1#31, review:g4-d24]

**PROJ-117. Where admission runs.** `admit` is a pure, read-only function over the registry, the marker walk and the settings. The MCP process can call it with no daemon, so project reads that need no daemon keep working. The daemon runs the same function again and is authoritative for every daemon-bound request. [062/3.3.1#32]

**PROJ-118. No diagnostic leaks a project.** No diagnostic, `session_brief` line, `doctor` line or error that reaches the host names a private or foreign project or prints a path. Names appear only on the operator's own surfaces: the app, the terminal and `delphi chat`. Existing taint and egress checks apply unchanged. [062/3.3.1#33]

**PROJ-119. A source changes nothing.** It never registers a project, writes a marker, scaffolds, or changes a project's trust, label or scope. [062/3.3.1#34]

**PROJ-120. The model cannot choose the project.** It cannot supply a folder, a project id or a pointer. No tool parameter and no tool result changes the project. [062/3.3.1#36]

**PROJ-121. Nothing that works gets worse.** A launch in an admitted project keeps that binding whatever the client's roots say. Roots can only add a project where the launch gives none. With no pointer, flag or environment value and a launch in a registered project, there is no extra request and no wait. Detection adds no prompt, setup step or registration. Pointers are optional. `--print-config`, `delphi connect` and older `.mcp.json` files stay valid, and the golden `tools/list` is unchanged. [062/3.3.1#88, 062/3.3.1#89, 062/3.3.1#90, 062/3.3.1#91, 062/3.3.3#44]

**PROJ-122. How the code is shaped.** `Server::resolve_project_dir(pointers, flag, env, roots, cwd)` is a pure function that returns the registered project, the source and the shadowed sources with reasons. `with_cwd` stays the only way to set the folder. `Server::new` does not read the current folder itself; `run` passes the flag, the environment value and the current folder. [062/3.3.1#223, 062/3.3.1#224]

## 10. The client's `roots`

`roots` is the MCP feature by which a host tells a server which folders its session works in.

**PROJ-123. When roots are eligible.** After initialisation, and only if the client declared `capabilities.roots`, no higher source won or ended resolution with a refusal, and the launch folder is not held. A refused named source, other than a stale pointer, leaves the session home-only and sends no request. [062/3.3.2#5]

**PROJ-124. When the request is sent.** If roots are eligible at `notifications/initialized`, the server sends `roots/list` at once. If a later tool call first makes them eligible, or makes them eligible again, it uses a snapshot that is still current or sends one request, without waiting for `list_changed`. Repeated calls in one eligibility period do not restart discovery after silence or failure. [062/3.3.1#10, 062/3.3.2#6]

**PROJ-125. The wait is at most 2 seconds.** A monotonic 2 s deadline starts when the complete request is written. A call that needs the project may wait only until then, and a refresh never extends it. A call that needs no project never waits. The wait exists because the call would otherwise fail where it could succeed. [062/3.3.1#12, 062/3.3.2#6, 062/3.3.2#17]

**PROJ-126. Replies.** At most one roots request is tracked per connection. A usable reply that arrives in time wakes the waiting call, which then resolves against it, and still falls back at its original deadline if it has not finished. A deadline ends the wait, not the request: a later reply that is still current can serve only calls whose resolution begins after it. It never changes a binding already captured. [062/3.3.2#7]

**PROJ-127. Refreshes.** On `notifications/roots/list_changed` the old snapshot is invalid for new calls. With no request tracked, a refresh is sent at once if roots are eligible. If the tracked request's deadline has passed, its id is retired and the same is done. Otherwise the request is marked superseded, changes are coalesced, and one refresh is sent when the matching reply arrives or the original deadline passes, after eligibility is checked again. A superseded reply can free the slot, but its content is never applied. Source precedence and admission are checked again before a binding is published. [062/3.3.2#8]

**PROJ-128. No usable answer.** At the deadline each waiting call continues with no usable roots and the reason `skipped`. An error or malformed reply that can be identified as the current one ends the wait early with the same result. An oversized frame that cannot be matched safely is discarded without guessing its id, and the deadline still applies. [062/3.3.2#10]

**PROJ-129. One admitted project, or home.** Each root passes admission. Several roots in the same project are not ambiguous. Two or more **different** admitted projects give the home layer with reason `ambiguous`. The server never takes the first root and never guesses. [062/3.3.1#10, 062/3.3.2#12]

**PROJ-130. Request ids and the read loop.** The server's request ids have the form `"delphi-roots-<n>"` and are never reused on a connection. Only a JSON-RPC response with the exact tracked id completes the request, and the id is then retired. Requests, notifications, duplicates and replies to retired ids do not advance discovery. An unmatched response is logged as a fixed message, without its id or payload. Queued client messages are not lost. Neither the wait nor filesystem admission runs on the reader or occupies a tool worker before dispatch. Cancelling removes a waiting call without a reply and does not stop discovery for other calls. [062/3.3.1#225, 062/3.3.2#11]

**PROJ-131. Limits on root input.** [062/3.3.2#12]

| Limit | Value |
| :-- | :-- |
| stdio frame, before JSON decoding | 64 KiB |
| Roots in one reply | A reply with more than 256 is unusable |
| One URI | Refused over 4,096 bytes |
| Accepted URI | A local `file` URI with empty or `localhost` authority; no userinfo, port, query or fragment; one strict conversion to an absolute local path |

Malformed or ambiguous encodings are rejected. Delphi does not fetch a root, resolve a network authority, or use the root's `name` as a path or hint. Only the host's session-folder list on the MCP control channel supplies roots. Tool arguments, resource content and text from the model cannot.

**PROJ-132. For now, roots cannot switch projects.** Part 5 (S13a part 5) is the work that ties each call to its project, protects old results and adds the per-method table; section 11 holds its rules. Switching projects through the host's folders waits for it. Until it is built, roots may establish the first project of a session or restore that same one from home. They may not select another, even after a home-only state. The first project is recorded for the life of the session; a timeout, ambiguity, removal or revocation does not clear it. The default project does not count as the session's first project, so roots can still establish one after it. This limit does not override higher sources or change a call in flight. [062/3.3.2#13, review:g4-f43, review:g4-d24]

**PROJ-133. Publishing a binding from roots.** At a tool-call boundary one step serialises the checks that the source decision and snapshot are current, the first-project check or write, and the publication and capture of the binding. A resolution from a superseded snapshot cannot publish; it resolves again without extending the deadline. The scope generation changes as PROJ-135 requires, including on a fall to home. A home-only call does not reuse the previous project's folder or daemon link. [062/3.3.2#13]

**PROJ-134. No roots-derived project reaches the daemon unchecked.** Before a daemon-backed method accepts one, the daemon must validate the session instance and the recorded launch folder, run `admit` again, and require the result to match the request's binding before it reads project data or starts work. A mismatch returns `scope_changed`. The daemon never substitutes another project by resolving the caller's current folder, and such a call must not fall through to the older path that knows only that folder. Local and daemon work use the same per-call binding. [062/3.3.2#4]

## 11. Switching projects, and reading old results

This section is `(approved, not built)` on the daemon side.

**PROJ-135. A switch is a new binding.** A binding is the pair (project id, scope generation). The generation is a counter per host session, raised whenever the resolved project or its admission changes. A switch takes effect at the next tool call. A call reads the binding once at its start and keeps it to its end. [062/3.3.1#93, 062/3.3.1#94]

**PROJ-136. Every project-dependent request carries its binding.** So do every project resource URI and every asynchronous result. The daemon compares it with the session's current binding and refuses a mismatch with `scope_changed`. It never re-resolves silently. One call can therefore never serve two projects. [062/3.3.1#95]

**PROJ-137. A switch opens a new mission.** The old mission keeps its stamp, taint and held state and is never re-stamped. The session's label high-water mark carries over: data the model already holds from project A stays tainted in a session now bound to B. See "Private, internal and confidential". [062/3.3.1#96, 062/3.3.1#97]

**PROJ-138. Old references do not resolve.** A project resource URI from an earlier binding is refused `scope_changed` and never resolves against the new project. [062/3.3.1#98]

**PROJ-139. Work in flight finishes under its old binding.** It is not cancelled and not re-scoped. Packs stay frozen, as in "Where agents run, and the MCP server". [062/3.3.1#129, 062/3.3.1#130]

**PROJ-140. The read path for results.** `result_fetch(id)` serves only `ask_result`, `help_result`, `research_result`, `research_status`, `council_result`, `council_status` and the result of `request_review`. Each checks the originating session instance, the original scope, the current admission of the originating project, and current egress. [062/3.3.1#99]

**PROJ-141. The write path is separate.** [062/3.3.1#100]

| Method | Rule |
| :-- | :-- |
| `research_feed` | Changes a live job. Allowed only for the originating session instance, while the session's binding equals the job's, and after `admit` passes. Otherwise `scope_changed`, and the job waits and times out as usual. It never goes through `result_fetch`. [062/3.3.1#101] |
| `cancel_job` | Only ends work and reads no result. Allowed for the originating session instance in any project. [062/3.3.1#102] |
| `council_submit`, `request_research` | Carry the current binding, like any new request. [062/3.3.1#103] |

**PROJ-142. A result carries two stamps.** At submission it records the originating session, project, scope generation, scope stamp and the launch folder's identity. At completion it records the completion time, the final computed taint and its handling: the highest label of everything the job read until it finished, including lower-tier material read after it was queued. The final label is served, never the submission stamp where the final is higher. [062/3.3.1#104, 062/3.3.1#105, 062/3.3.1#106, 062/3.3.1#107, 062/3.3.1#127]

**PROJ-143. Three checks before release.** [062/3.3.1#108]

1. The session id is the one in the stored key. [062/3.3.1#109]
2. `admit` passes again for the originating project. [062/3.3.1#110]
3. Current egress rules allow the final taint and handling, and, when the session is now in another project, `visible_to` and its sharing exceptions allow the flow. [062/3.3.1#111]

**PROJ-144. Three distinct refusals.** A benign switch never acts as a revocation, and a revocation never reads as a switch. [062/3.3.1#112]

| Refusal | When |
| :-- | :-- |
| `scope_revoked` | The originating project is removed, missing, held or marker-broken, whether or not the session is still bound to it. The result is never served "as an old binding". [062/3.3.1#113] |
| `result_withheld` | The project is fine, but the session is now in another project and sharing forbids the flow. The result is not consumed, and switching back makes it fetchable. The host message names no project; the operator surfaces say which one to switch back to. [062/3.3.1#114] |
| `scope_changed` | Any use of an outdated binding, except reading a finished result. [062/3.3.1#98, 062/3.3.1#115, review:g4-c40] |

**PROJ-145. Status and result.** A payload with no result text and no ruling is a status, served under the originating-session check alone. A payload with either is a result and needs all three checks. [062/3.3.1#128]

**PROJ-146. Storage and reconnection, per method.** A refusal never consumes a result or changes whether it can be fetched. No method is more restrictive for the same session id than it was before these rules. A method that persists results still does so after a resume. [062/3.3.1#116, 062/3.3.1#117, 062/3.3.1#123, 062/3.3.1#124, 062/3.3.1#125, 062/3.3.1#126]

| Method | Store | Key | Read once? | Notes |
| :-- | :-- | :-- | :-- | :-- |
| `ask_result` | memory (`asks`) | `(session, ask_id)` | yes; `peek` does not consume | [062/3.3.1#118] |
| `help_result` | memory (`helps`) | `(host-<session>, help_id)`; the caller's session must match | no | [062/3.3.1#119] |
| `research_status`, `research_result` | memory (`research_jobs`) while running, then research records on disk | id and session | no; readable from a second daemon | Status and progress carry no result text; `scope_revoked` still applies to them. The disk path works after a daemon restart. The session check applies to both stores. [062/3.3.1#120] |
| `council_status`, `council_result` | the mission log on disk | `host-<session>` and council id | no; `council_result` can wait 25 s | The release checks run before the wait and again at release, because the scope can change during it. A `council_status` payload with a ruling is a result. [062/3.3.1#121] |
| `request_review` | memory (`asks`) | `(session, task_id)` | yes | Unread finished entries are pruned after 1 h. [062/3.3.1#122] |

## 12. The session record

The rules above need the daemon to know which process owns a session and in which folder it was launched. The session record holds that. This section is `(approved, not built)`.

### The record and its files

**PROJ-147. One authoritative record per session.** `<home>/run/sessions/<session>.json` is read and written by every daemon of the home, under the session's `.gate` lock. No daemon keeps its own copy as the authority. It is separate from the session pointer of section 13, and `<home>/local/` is not used. [062/3.3.1#37, 062/3.3.1#38, 062/3.3.1#198]

| Field | Meaning |
| :-- | :-- |
| session id, launch folder, uid, time opened | Identity of the session |
| token hash | Hash of the current instance's token |
| ownership chain | The instances that have held the session, in order |
| `owner_mode` | `lock` or `fallback` |
| `generation` | u64, raised at every publish |
| `owner_peer`, `owner_socket` | The owner, and its daemon's socket path |
| `owner_gone_at` | Unset until a confirmed loss, written only if unset, cleared on reattachment |
| `attach_seq` | u64, set to 0 at each new generation |

`owner_socket`, `owner_peer` and `attach_seq` are written together in one replacement under `.gate`. [062/3.3.1#38, 062/3.3.1#214]

**PROJ-148. Four files per session,** in `<home>/run/sessions/`. The lock and the record are separate: the lock file is a stable inode, and the record is replaced atomically. [062/3.3.1#41, 062/3.3.1#201]

| File | Use |
| :-- | :-- |
| `<session>.gate` | A stable lock that serialises every open and every record write [062/3.3.1#42] |
| `<session>.hold` | A stable inode, created once by the daemon under the gate with mode 0600 and never replaced; the MCP process locks it [062/3.3.1#43, 062/3.3.1#51] |
| `<session>.json` | The record [062/3.3.1#44] |
| `<session>.open` | The opening in flight: `{base_generation, opener_peer, nonce_hash, expires}` and the `.hold` inode id. Only the daemon writes it; Commit deletes it [062/3.3.1#45, 062/3.3.1#47] |

**PROJ-149. The launch folder is fixed.** The MCP process captures it at process start, never later. The daemon keeps it in the opening and publishes it at commit, from the connection that holds the nonce. It never records one from a call without a valid token. Each later call carries `launch_cwd` as a check: a different value is refused `launch_changed`. `launch_cwd` is distinct from the caller's current folder, which changes with the project. [062/3.3.1#18, 062/3.3.1#19, 062/3.3.1#20, 062/3.3.1#39, 062/3.3.1#40]

**PROJ-150. The token.** The daemon returns it at commit, not at open. The MCP process keeps it in memory and sends it with every call. No argument the model can reach sets it. Any daemon of the home accepts a token whose hash is in the committed record, from any connection. A call without a valid token for a live session is refused `session_instance_mismatch`, before `launch_cwd` is read. [062/3.3.1#19, 062/3.3.1#39, 062/3.3.1#40, 062/3.3.1#68]

**PROJ-151. The session opens lazily.** The MCP process does not call the daemon for `initialize` or `tools/list`. `session_open` and `session_commit` run before the first daemon-bound call, with the launch folder captured at start, even if the process has since changed folder. With no daemon, project reads work and no record is needed. [062/3.3.1#84, 062/3.3.1#85, 062/3.3.1#86, 062/3.3.1#87, 062/3.3.1#199]

### Opening a session

**PROJ-152. Begin, lock, commit.** [062/3.3.1#46]

1. **Begin.** The MCP process calls `session_open(session, launch_folder, nonce)` with a random 128-bit nonce. Under the gate the daemon refuses `session_in_use` if `.hold` is locked or an unexpired `.open` exists (30 seconds). Otherwise it creates `.hold` if missing and writes `.open`, with `base_generation` set to the record's generation (0 with no record). It never writes an opening into the record. An expired `.open` is replaced by the next Begin. The file lets other daemons see the opening. [062/3.3.1#47, 062/3.3.1#51]
2. **Lock.** The MCP process opens `.hold` read-write and takes an exclusive, non-blocking `flock`. Failure means another process holds it: it reports `session_in_use` and does not commit. Holding the lock, it writes `(base_generation + 1, nonce hash)` into `.hold`. [062/3.3.1#48, 062/3.3.1#51]
3. **Commit.** It calls `session_commit(nonce)`. Under the gate the daemon requires that the nonce matches, the `.hold` inode equals the recorded one, the opening is unexpired, its `opener_peer` is the caller, the record's generation still equals `base_generation`, the lock is held (the daemon tries it and fails), and `.hold` equals `(base_generation + 1, nonce hash)`. It then mints the token, writes the record once with `generation = base_generation + 1`, copies `opener_peer` to `owner_peer`, deletes `.open` and returns the token. [062/3.3.1#49, 062/3.3.1#52, 062/3.3.1#53, 062/3.3.1#54, 062/3.3.1#55, 062/3.3.1#208]

A generation that has moved gives `session_instance_mismatch`. Because the record is published only at step 3, no token exists for an instance that does not hold the lock, and only one opening is in flight. [062/3.3.1#50, 062/3.3.1#55]

### Who owns a session

**PROJ-153. The held lock is the sign of life.** Any daemon tests it by trying `flock(LOCK_SH|LOCK_NB)` on `.hold` and releasing it at once. There is no lease and no heartbeat, so there is no heartbeat traffic and takeover is instant when the owner exits. [062/3.3.1#69, 062/3.3.1#197]

**PROJ-154. When the owner counts as gone.** Begin, Commit and the fallback all decide under `.gate` and publish a successor through one function. A successor writes `generation + 1`, and a record with a stale generation is invalid. [062/3.3.1#56, 062/3.3.1#65, 062/3.3.1#66, 062/3.3.1#67]

- **`lock`:** gone only if the lock is free **and** the token holder has no live connection. A held lock means `session_in_use`. An expired holder of the lock blocks rather than being killed. [062/3.3.1#57, 062/3.3.1#204]
- **`fallback`:** gone only on a **confirmed** loss: a refused or closed connection to `owner_socket`. A 30 s grace period then starts. A probe that stalls or times out is **unknown**, not loss: it starts no grace period, lets no successor publish, and gives `session_in_use`. A normal opener against a live fallback owner is refused in the same way. [062/3.3.1#58, 062/3.3.1#64, 062/3.3.1#203]

**PROJ-155. The probe never runs under the gate.** [062/3.3.1#59]

1. Under `.gate`, take a snapshot of `(owner_peer, generation, owner_mode, attach_seq, owner_socket)`, then release. [062/3.3.1#60]
2. Probe exactly that `owner_socket`: `ping`, then `session_held`. [062/3.3.1#61]
3. Take `.gate` again and apply the result only if all five values still match. Otherwise discard it and evaluate once more. If the record moved again, refuse with `session_in_use`. [062/3.3.1#62]

`owner_gone_at` is written only if unset, so two daemons that see the loss keep the earlier time. A successor publishes only after the grace period **and** a fresh probe by the same steps confirms the loss. [062/3.3.1#63]

**PROJ-156. The fallback.** A sandboxed MCP process cannot reach `<home>/run` (mode 0700), so it never takes the lock or writes `.hold`. It always uses the fallback: the daemon holds the connection, is the owner, and does all writing for it. The fallback is weaker than the lock and is used only where the lock cannot be taken. There the daemon applies the fallback ownership rule of PROJ-154 in place of each lock check of PROJ-152. The session record (PROJ-147) is the source that says who the fallback owner is. [062/3.3.1#72, 062/3.3.1#73, 062/3.3.1#74, 062/3.3.1#75, review:g4-c42, review:g4-f40]

**PROJ-157. `session_live` asks the owner daemon.** It calls `ping` on the record's `owner_socket`, then `session_held(session)` with a token from `auth.issue`. A `ping` answer proves only that the daemon is up; **`session_held` decides**. A refused or closed `ping` is a confirmed loss. A timeout, or a `ping` answer where `session_held` cannot be obtained, is unknown and gives `session_in_use`. [062/3.3.1#76, 062/3.3.1#206]

**PROJ-158. The owner connection.** On the fallback the MCP process keeps one idle connection to its owner daemon from commit onward, bound to `(session, generation, token hash)`. `session_held` is true only while that exact connection is open. A small `OwnerLink` holds it, only for this purpose and for reattachment. `HostLink` keeps one connection per call. [062/3.3.1#77, 062/3.3.1#212]

**PROJ-159. Reattachment.** When the owner connection drops, a background thread retries every 5 s with the token and generation, so an idle process does not wait for its next call. Any daemon verifies both against the record under `.gate`, clears `owner_gone_at`, writes its own socket and peer, and raises `attach_seq`. This is not a new generation. A reattachment during the grace period or an outstanding probe discards that loss. [062/3.3.1#78, 062/3.3.1#79, 062/3.3.1#210]

**PROJ-160. Restarts.** The record, launch folder and chain are on disk. After a daemon restart with the MCP process alive in lock mode, the process still holds the lock, its token stays valid, a competing open is refused, and no re-open is needed. After a machine restart the lock is free. A reconnect after the owner has exited succeeds with the same launch folder and uid, and joins the ownership chain. [062/3.3.1#70, 062/3.3.1#71, 062/3.3.1#82]

**PROJ-161. Who may read a result.** An instance in the chain of the session that raised it, and no other session. A result held in memory lives with its daemon. [062/3.3.1#83]

**PROJ-162. Limits of this design.** `flock` was checked on macOS only. Where the lock probe is untested, Linux included until it has its own run, the daemon uses the fallback, and the test records which platform used which mode. A process of the same user can create or hold these files; that is the accepted same-user limit. [062/3.3.1#80, 062/3.3.1#81]

## 13. The operator's pointer

The pointer is the operator's explicit word on which registered project a host session works in. This section is `(approved, not built)`; it is due with S13b. [062/3.3.1#131, 062/3.3.3#37]

### Three equal ways to set it

**PROJ-163. The app, the terminal and `delphi chat`.** Each is first-class and works fully by itself; none is a fallback for another. All three call one module, `workspace_pointer` in `delphi-core`, and write the same files. A pin made in one is seen at once in the others, in `doctor`, and by the server's next tool call. Every action has the same meaning everywhere. [062/3.3.1#132, 062/3.3.1#136]

- The app's selector, in a project section under the workspace name. [062/3.3.1#133]
- `delphi workspace set <dir> [--session <id> | --all]`, `delphi workspace show`, `delphi workspace clear [--session <id> | --all]` and `delphi workspace sessions`. [062/3.3.1#134]
- `/workspace` in `delphi chat`, with the same arguments. It needs no driver seat. [062/3.3.1#135, 062/3.3.1#178]

**PROJ-164. The pointer holds an id, never a path.** `set` turns the folder into a `project_id` at that moment. An unregistered folder is refused with `not inside a registered project; run delphi project register <dir> first`. `set` never registers anything. The command finds its workspace like other commands (PROJ-12, step 1). A folder that belongs to a different workspace is refused, and the refusal names that workspace, so that the wrong workspace is never switched silently. [062/3.3.1#138, review:g4-c41]

**PROJ-165. The files.** They live under `<workspace>/local/mcp/`, a folder of mode 0700. The files are mode 0600, owned by the user, regular files and never links, and written atomically. [062/3.3.1#139]

| File | Holds |
| :-- | :-- |
| `pointer.json` | The user pointer: schema version, `project_id`, time [062/3.3.1#139] |
| `sessions/<id>.json` | A session pointer, same fields [062/3.3.1#139] |
| `sessions/<id>.live` | A live MCP process's presence: session id, host name, process id, launch folder, resolved project and source [062/3.3.1#140] |
| `revision` | `(epoch, n)`; see PROJ-170 [062/3.3.1#145] |

A pointer file also records the actual entry point (`app`, `terminal` or `chat`), the revision and the time. [062/3.3.1#183]

**PROJ-166. A switch needs no restart.** The server checks both pointer files at each tool call and rereads a changed one. A change clears the project cache and the daemon link's folder together. [062/3.3.1#141]

**PROJ-167. Dead sessions are swept.** Presence files of ended processes, and their session pointers, are removed at the next `set`, `show` or `doctor`. [062/3.3.1#140]

### Which sessions an action touches

**PROJ-168. The default scope** is the live sessions of the attached workspace. [062/3.3.1#142, 062/3.3.1#143]

| Live sessions | Effect |
| :-- | :-- |
| One | That session is pinned |
| None | The user pointer is written; it applies to future sessions |
| Several | The operator chooses: a picker in the app; a list and a request for `--session <id>` or `--all` in the terminal and `delphi chat` |

`--all` writes the user pointer, which applies to every session without its own pointer. A session pointer always beats it, so `--all` never moves a session pinned alone. Two sessions on two projects are the normal case. [062/3.3.1#144]

**PROJ-169. A commit names the session it showed.** A picker commit and `--session <id>` carry the session id, process id and start time that were displayed. If that session ended or was replaced, the commit is refused `session_changed` and the list is shown again. [062/3.3.1#146]

**PROJ-170. Revisions and Undo.** `n` rises under the lock at every write, and a clear keeps a tombstone. Revisions and Undo tokens are compared for equality only. Undo carries the revision it would revert; the check and the revert are one operation under one lock. If the revision has moved, Undo does nothing and says so. If the counter file is lost or corrupt, a fresh random 128-bit epoch starts, because wall time is not a guarantee. Every outstanding Undo token is then invalid, and the app says "that change can no longer be undone". A sweep never changes the epoch. [062/3.3.1#145, 062/3.3.1#147]

**PROJ-171. One audit record per set, clear or refusal.** The shared module writes it once. It carries the time; the outcome (`set`, `cleared`, `undone` or `refused:<reason code>`); the scope (`session` or `user`); the requested `project_id`, never a path; the session id; the entry point; the revision (the new one, or the one observed on a refusal); and, for the app, the key name and the `app.request` id. That record is also the daemon's `app.request` record. A refusal made before the module can write, as in an agent seat with no write access, is not logged. [062/3.3.1#148]

### The app's selector

**PROJ-172. What it shows.** Under the attached workspace's name: its registered projects, and its live sessions with host name, resolved project and source. An unregistered folder is not offered; a hint shows `delphi project register <dir>` with a copy button. The app registers nothing. [062/3.3.1#150, 062/3.3.1#154]

**PROJ-173. What a click does.** With one live session it pins and shows `Pinned for <host>` with an Undo and no prompt. With none it writes the user pointer and says so. With several it opens a picker of the sessions plus `All sessions`; the operator ticks one or more and confirms. An `Unpin` button on each pinned session and on the user pointer clears it at once and says which source now applies, for example `Now: user pointer, Project X`. [062/3.3.1#151, 062/3.3.1#152]

**PROJ-174. When it cannot act.** Without the `pin` grant the project section is read-only and shows the Allow remedy; it is not hidden. If the section cannot load, as with an older daemon that has no `app.projects`, it shows one line and hides itself. In both cases the rest of the selector works. The workspace list, its states, sort, keyboard rules and reduced-motion rule are unchanged. See "The daemon, one per workspace" and "Screens: chat, decisions, councils and work output". [062/3.3.1#153, 062/3.3.1#155]

### The app's authority to pin

How keys, pairing and consent work is in "The app's boundary, key and grants". The rules below are the ones particular to `pin`.

**PROJ-175. The `pin` grant.** `pin` covers `app.pin_set` and `app.pin_clear`. `app.projects` is a read method under `read`. `app.pin_remove` may be called by any key that holds `pin`. A pin call takes only a `project_id` that the registry holds, and admits it only through PROJ-112. [062/3.3.1#158]

**PROJ-176. Who gets it.** A key paired by `delphi app` gets `pin` with `read` and `request` on every profile. This is an exception for `pin` only: `answer` and `control` keep the verified-profile rule. A key paired by code holds `read` only, and reaches `pin` through the in-app Allow or the terminal. No key is upgraded silently, and no re-pairing is ever forced. [062/3.3.1#161, 062/3.3.1#162, 062/3.3.1#163, 062/3.3.1#168, 062/3.3.1#192]

**PROJ-177. The in-app Allow is a consent action, not a request.** The app asks in its own dialog and signs a daemon challenge with the key's consent credential. The daemon verifies it and gives `pin`. No terminal step is needed. It is offered when the key has a registered consent credential, or when the home's second factor is enrolled and the operator types the code; the credential is then enrolled in the same dialog. An older key with neither sees `delphi app grant <name> pin` with a copy button. The consent methods sit outside the grant table, and `request` still cannot approve anything. The in-app consent amendment is approved (2026-12-16) and includes enrolling the consent credential [review:g4-f41]. [062/3.3.1#158, 062/3.3.1#164, 062/3.3.1#165, 062/3.3.1#166, 062/3.3.1#167, 062/3.3.1#193]

**PROJ-178. Removing it.** `Remove pin` in the app needs no consent, because it only reduces authority. It removes this key's authority to switch. It does **not** remove existing pointers, and it does **not** stop direct writes to `<workspace>/local/mcp/` on an unverified profile. The dialog says so in one line. It raises the key's `pin_epoch`. [062/3.3.1#169]

**PROJ-179. The terminal is equal.** `delphi app grant <name> pin` and `delphi app grant <name> --remove pin` do the same on any profile. `delphi app revoke <name>` removes the key and closes its open connections at once. `delphi app list` shows `pin`. The terminal grant is required only for an older key with neither a credential nor a second factor. [062/3.3.1#170, 062/3.3.1#192]

**PROJ-180. An exposed profile is disclosed.** `app.hello` carries the read-only field `carrier_profile`: `verified`, `unverified`, `off` or `unsupported`. While `pin` is held on a profile that is not verified, `delphi doctor` shows one standing line, `pin held on an unverified carrier profile: see "The app's boundary, key and grants"` [review:g4-f40]. The grant output and the dialog say the same once. Neither adds a prompt, and nothing probes at pairing time. [062/3.3.1#171, 062/3.3.1#172]

**PROJ-181. An app call is a key, not a click.** The daemon authenticates the paired key, on the app socket, through methods listed under a grant. Grants are re-read on every call, a revoke applies at the next one, and every call writes an `app.request` record (key name, method, ids, outcome, no text). An agent with only Delphi's tools cannot reach an acting `app.*` method, pair a key or grant itself anything. No MCP tool, prompt or resource writes or clears a pointer. [062/3.3.1#156, 062/3.3.1#157, 062/3.3.1#159]

### The terminal and `delphi chat`

**PROJ-182. They write the files directly.** They need no daemon, no key, no TTY and never the `pin` grant. App revocation does not reach them; the audit record is what records them. [062/3.3.1#173, 062/3.3.1#175, 062/3.3.1#176]

**PROJ-183. They refuse only where a model could reach them:** from the MCP surface, from the daemon and inside an agent seat. The seat test is `xenia_terminal::inside_an_agent_seat()` only. `connect_run::may_run_here` is not reused, because it requires a terminal and the literal argument `connect`. A script outside an agent seat succeeds. The seat test protects against accidents. It is not proof that the operator is the one typing. [062/3.3.1#176, review:g4-c22]

### What a pointer is worth

**PROJ-184. A pointer is not proof of intent.** It records that something running as the operator, holding a key or writing the file, asked for it. No surface states as fact that the operator pinned it. [062/3.3.1#160, 062/3.3.1#183]

**PROJ-185. Where the files are protected.** An unattended seat inside a verified carrier sandbox cannot write `<workspace>/local/mcp/`. On an unverified, disabled or unsupported profile the folder is **not protected**. [062/3.3.1#177]

**PROJ-186. A bad pointer is ignored.** A pointer is data, looked up only in the registry. The server reads it only if it is a regular file, owned by the current user, not writable by group or others, and valid for the schema. Otherwise it writes one diagnostic that names the file and goes to the next source. A stale pointer is shown as stale everywhere and kept until the operator clears it. [062/3.3.1#180, 062/3.3.1#181]

**PROJ-187. The most a forged pointer can do** is select a project that admission allows for that host session. It cannot register, scaffold, raise trust, widen a label, reach outside the registry, or change the stamp of a bound mission. [062/3.3.1#182]

## 14. Saying where the project came from

**PROJ-188. One resolution record.** One function builds it for each session: the winning source; each higher source that did not win, with a reason code (`skipped`, `stale`, `unregistered`, `not_admitted`, `launch_held`, `launch_changed`, `held`, `ambiguous`); the pointer's entry point and revision where one applies; and the binding generation. [062/3.3.1#184, 062/3.3.1#185]

**PROJ-189. Every surface renders that record.** `delphi workspace show`, `delphi doctor`, `session_brief`, and the app's badge and project section. The wording may differ; the record may not. `doctor` prints one line per live session, `mcp project: <name> (source: <source>; shadowed: <list or none>)`, or `none running`. [062/3.3.1#187]

**PROJ-190. The app's labels.** `Pinned from the app`, `Pinned from the terminal`, `Pinned from delphi chat`, `Detected from the host`, `Set in the host's configuration`, `Detected from where the host started`. A stale or shadowed source adds one line with the fix, for example `Your pin is stale; using detection`. [062/3.3.1#189]

**PROJ-191. The `session_brief` line.** `project source: <source> (shadowed: <source> <code>, …)`, using only the fixed labels and reason codes. It shows no project name when the project is private or foreign, and never a path. Generation and pointer fields are deferred. [062/3.3.1#188, 062/3.3.2#14]

**PROJ-192. Diagnostics about roots use fixed text and codes.** Errors and stderr never echo a URI, root name, path, project id or name, response id, or parser or filesystem error text. [062/3.3.2#14]

**PROJ-193. Refused connections.** `session_in_use` (a second live connection claims a session id) and `session_instance_mismatch` (a call without the instance token) refuse the connection, not a project. Their text names no project and no path. [062/3.3.1#186]

## 15. What each host is configured to pass

**PROJ-194. By host.** [062/3.3.1#215, 062/3.3.1#216]

| Host | Configuration |
| :-- | :-- |
| Copilot CLI plugin | `{"command":"${HOME}/.local/bin/delphi","args":["mcp"]}`, with roots and the pointer. `DELPHI_PROJECT_DIR` is not set to `${PWD}`: no documentation shows that Copilot substitutes it, and a literal `${PWD}` would be a refused named source that blocks both the launch folder and roots. [062/3.3.1#217, 062/3.3.2#15] |
| Claude Code | No change. [062/3.3.1#218] |
| Codex, Gemini CLI, Antigravity | No change. `--cwd` or the variable is added only where a probe shows a launch from the wrong folder. [062/3.3.1#219] |
| Any host without roots or substitution | The pointer is the fix. [062/3.3.1#220] |

**PROJ-195. No user folder in a global file.** Plugin configurations are per user, not per project. `delphi mcp --print-config` and the `delphi connect` plan show the final argv, environment and folder source, keep fixed argv templates, and write no user-specific folder. `DELPHI_PROJECT_DIR` is never written into a plan. An operator's path would otherwise land in files that are often committed, and need one write per project. [062/3.3.1#221, 062/3.3.3#7, 062/3.3.3#46]

**PROJ-196. One wrapper, failing open.** For a host whose row in PROJ-198 is `verified`, the configuration starts the server through a shell wrapper. It passes `--cwd "$V"` only when the host variable `V` holds an absolute path, and otherwise runs `delphi mcp` as usual:

```
/bin/sh -c 'case "$V" in /*) exec "$1" mcp --cwd "$V" ;; *) exec "$1" mcp ;; esac' sh <delphi>
```

[062/3.3.3#13]

- An unset, empty or relative value passes nothing, so it can never become a refused named source. The shell expands the variable at launch, so the configuration holds no folder. [062/3.3.3#14]
- On fallback, `DELPHI_PROJECT_DIR` and the launch folder are read as usual; no new input is added. [062/3.3.3#19]
- A host with no wrapper (Windows) keeps the plain configuration. [062/3.3.3#18]

**PROJ-197. The script is a constant.** It never holds `${V}`, `$V` outside the script, or any form the host substitutes before the shell parses it, so a value is only ever data to the shell. `<delphi>` (`PLUGIN_COMMAND`, `absolute_command`, or agy's `cd && pwd` form) is passed as the separate argument `$1`, never written into the script. One pure function, `mcp_hosts::project_arg(host) -> Option<&'static str>`, names the variable for every writer: `--print-config`, `plugin export`, `delphi connect` and the shipped `ecosystem/` files. `None` keeps the plain text. [062/3.3.3#15, 062/3.3.3#16, 062/3.3.3#17]

**PROJ-198. A host is enabled only on a recorded probe.** [062/3.3.3#20, 062/3.3.3#21]

| Host | Variable | Status |
| :-- | :-- | :-- |
| Claude Code | `CLAUDE_PROJECT_DIR` | Not verified: plain configuration [062/3.3.3#22] |
| Copilot CLI | `COPILOT_PROJECT_DIR`; its hooks also carry `CLAUDE_PROJECT_DIR`, which is Claude's name | Not verified: plain configuration [062/3.3.3#23, 062/3.3.3#61] |
| agy | None known | Roots and the pointer, until a probe finds one [062/3.3.3#24, 062/3.3.3#62] |

**PROJ-199. What the probe must show.** Under `dev/host-probe/062-a5/`, on that host and version, with redacted fixtures: [062/3.3.3#25]

- (a) the variable is in the MCP server's own environment; [062/3.3.3#26]
- (b) it names the session's workspace when the host starts in a subfolder and in the plugin-folder case; [062/3.3.3#27]
- (c) a host session started inside another does not inherit the outer value; [062/3.3.3#28]
- (d) for every writer of that host's configuration, the delivered script is byte-equal to the constant, and a stub binary at a path holding a space and a quote records exactly `mcp --cwd <the value>` for a value holding a space, a quote, `$(…)` and `;`, with nothing else run. [062/3.3.3#29]

A probe that fails (c) leaves the row unverified, because a stale `--cwd` outranks a correct launch folder. [062/3.3.3#31]

**PROJ-200. Shared files wait for every host.** The wrapper is written only into a host-specific configuration whose row is `verified`. A file read by several hosts keeps the plain text until all of them are. [062/3.3.3#30]

**PROJ-201. Remaining risk.** A verified variable that is stale but names a registered project selects that project. It is the operator's own project and still passes admission, so no authority widens, but a read may come from the wrong project. Probe items (b) and (c) are the guard. General MCP reads have no agreement check with the hooks until the pointer is built; messaging has one, in "Messages between agents and sessions". [062/3.3.3#63]

### `delphi mcp --check`

**PROJ-202. `delphi mcp --check [<host>]` reports the resolution.** It adds a `project:` block after its existing lines, for diagnosis only. It enforces nothing. [062/3.3.3#32, 062/3.3.3#43]

| Part | What it prints |
| :-- | :-- |
| Server | The winning source by its fixed label, the admission (`project`, `default`, or `home` with its reason code), and each shadowed source with its code. It calls `mcp_detect::detect` with this terminal's folder and the `--cwd` and `DELPHI_PROJECT_DIR` given to `--check`; there is no second resolver. [062/3.3.3#33, 062/3.3.3#34, 062/3.3.3#35, 062/3.3.3#36] |
| Roots | `decided by the host at start; not checked here` [062/3.3.3#37] |
| Pointers | `not built` until S13b; then the user pointer only, since a session pointer needs a session [062/3.3.3#37] |
| What the host passes | With a host named: `passes --cwd from $V (set\|unset in this terminal)` or `passes nothing` [062/3.3.3#38] |
| Host context | `host context: unknown here` when `V` is unset in this terminal. `--check` runs in a terminal and cannot see the host session's variable, so it does not guess. [062/3.3.3#41] |
| Hooks | The project the hooks would resolve for this folder. If it differs: `mismatch: the hooks and the server would resolve different projects` [062/3.3.3#39] |

**PROJ-203. The block prints no names or paths,** wherever it runs. It does not rely on `inside_an_agent_seat()`, which is a heuristic. An operator who wants the name runs `delphi project list` [review:g4-f40]. The existing lines of `--check` are unchanged. [062/3.3.3#40]

**PROJ-204. The exit code keeps its meaning.** It reports the plugin's state: non-zero unless the plugin is `configured`. The `project:` block never changes it. [062/3.3.3#6, 062/3.3.3#42]

## 16. The `/projects` picker, session folders and older installs

### Switching project in the console

The console is frozen; see "Frozen: the console and narrator windows".

**PROJ-205. `/projects`** lists the home workspace (`default`, always first) and every registered project in an arrow-key menu; Enter selects. `/projects <name>` selects by the folder name, lowercased, with spaces as hyphens. The list comes live from the console-only method `projects.list`, so a project registered after the console started is offered at once. With a daemon that lacks the method, the list sent at start remains. [058/15#2, 058/16#2]

**PROJ-206. Switching is a restart.** The console writes the chosen folder to the file that `delphi chat` named for it, and exits. `delphi chat` changes to that folder and starts the console again with a new session, whose scope is resolved by PROJ-12. Nothing is carried over. `delphi chat` follows the request only when the folder is the home workspace or the root of a registered project; anything else ends the console. The request file is removed after it is read. [058/15#3, 058/15#4]

**PROJ-207. Research follows the folder.** `research.start` accepts the console's absolute `cwd`, which the console sends with every research request. A named `project` wins. Otherwise the folder is resolved by PROJ-12: inside a registered project the research is written under it, and anywhere else it takes the default scope. A relative or unresolvable `cwd`, or a registry that cannot be trusted, means the default scope, which holds weak pages back. See "Running a piece of research". [058/16#3, 058/16#4]

**PROJ-208. Listing projects.** `delphi project list` lists each registered project's id, name, folder and private mark, without exposing memory contents. It will also say whether each folder can be found `(approved, not built)`. [058/8#5, review:g4-c39]

### Where session files live

**PROJ-209. New sessions are written under `local/sessions/<id>/`,** in every workspace: events, notes, replies, checkpoints and exports. `delphi init` creates `local/sessions/`, not `local/missions/`. [058/21#2]

**PROJ-210. Old sessions do not move.** A session with a folder under `local/missions/<id>/` is still read and written there. Nothing is copied, renamed or rewritten, so no log is split and no hash chain breaks. An id present in both places resolves to the old folder. [058/21#3]

**PROJ-211. One rule decides the folder.** `delphi_core::sessions` (`dir`, `dirs`, `roots`) is the only code that decides. The console reads through the same rule. Every reader goes through it: the doctor chain check, the knowledge-base scan, the learn, retro and promote scans, the bundle report and the CLI listings. [058/21#4]

**PROJ-212. Policy uses the logical path.** Agents still use `missions/<id>/…`, and the path guard maps it to the right folder. Never-readable names (`events`, council barriers), the write globs, the tainted-output globs and the manifest lint are decided on the logical path, so no rule was widened or duplicated. The secret and trace scanners match both folders, and arm homes leave out both. [058/21#5]

**PROJ-213. The words stay.** `mission`, `--mission`, `/missions`, `delphi missions` and the `mission_id` keys are unchanged. "Session" already names a span of a mission's log, so renaming either needs its own decision. [058/21#6]

### Older installs

**PROJ-214. Existing registrations keep their association.** On first use after an upgrade the registry receives stable ids. A marker is offered or created only through the explicit migration path. No project file is rewritten automatically. [058/2.1#8, 058/9#2]

**PROJ-215. Existing specs stay where they are.** Specs in a workspace's `team/specs/` remain workspace specs. The operator may move or copy selected ones into a project's `specs/` through a reviewed migration. Source hashes and ratification state are preserved, or the spec is approved again. [058/9#3]

**PROJ-216. Existing memory and knowledge keep their scope.** Home memory remains home memory. No project memory is inferred from path, Git history or agent lessons. A one-time migration may assign a project scope to knowledge records only after an explicit root-to-project mapping. Uncertain records stay where they were. [058/9#4, 058/9#5]

## Acceptance checks

Every test of the moved-project rules names its criterion (`specs/058 A11 AC-n`), and every CLI test runs with `--home <tmpdir>`. [058/23.7#61]

| Check | Proves | Source |
| :-- | :-- | :-- |
| Bare `delphi` works in a registered repository, an unregistered one, a folder without Git and a nested folder. | PROJ-1, PROJ-8 | [058/11#2] |
| Root and descendants resolve to the project, siblings do not, the most specific nested root wins, links behave as stated, and duplicate ids fail closed. | PROJ-12, PROJ-13, PROJ-15, PROJ-16 | [058/11#3] |
| A folder without Git gets the same identity and scaffold as one with Git. | PROJ-2, PROJ-27 | [058/11#4] |
| Home facts are available everywhere. Project A's memory is unavailable in project B and in the default project. Unregistered folders share the default layer. A child sees home plus child only. | PROJ-13, PROJ-14, PROJ-18, PROJ-25 | [058/11#5] |
| Unratified specs, context and `_index.md` gain no trust, approve nothing, widen no tool and change no sandbox. Tainted notes cannot be promoted above their ceiling. | PROJ-20, PROJ-42, PROJ-50 | [058/11#6] |
| Init preserves existing files, errors on collisions, never runs from a bare launch and records identity. A copied id is detected, and clone creates an independent one. | PROJ-8, PROJ-30, PROJ-31, PROJ-90 | [058/11#7] |
| Every eligible file and visible knowledge record is reachable. The same input gives byte-identical output. Ignored, secret, private, oversized and outside paths are absent. | PROJ-35, PROJ-36, PROJ-39, PROJ-40 | [058/11#8] |
| Generated content is replaced only when the hash matches. Hand edits survive and create a proposal. The index is not ingested as knowledge. | PROJ-43, PROJ-44 | [058/11#9] |
| No agent can apply a promotion. Accept and reject are the operator's. Duplicates are shown, provenance is kept, and withdrawal can be audited. | PROJ-48, PROJ-50, PROJ-53, PROJ-57, PROJ-58, PROJ-63 | [058/11#10] |
| Only validated or actively vouched records are included. Promotion changes no source status. A revocation updates the home display and the review queue. | PROJ-60, PROJ-61 | [058/11#11] |
| `records_below_the_source_floor_are_refused_with_a_reason_code`; an acceptance past 200 entries or 256 KiB is saved with a warning that suggests entries to retire; the narrator-denied and stale-version cases of `retro.accept`. | PROJ-51, PROJ-53, PROJ-55, PROJ-56 | [058/7.4#5] |
| Existing memory and mappings stay usable. No private memory, event log, credential or cache enters the project, and `doctor` detects such a leak. | PROJ-9, PROJ-214, PROJ-216 | [058/11#12] |
| New ids land under `sessions/`, an old id stays under `missions/`, an id in both resolves to the old one, an agent write to `missions/<id>/` reaches the right folder, and listings see both. | PROJ-209, PROJ-210, PROJ-211, PROJ-212 | [058/21#7] |
| AC-1. From a Moved, Copy, planted or malformed-marker folder, workspace selection is exactly what it is without the marker. | PROJ-64 | [058/23.2#7, 058/23.7#3] |
| AC-2. `scope::resolve` never returns a project the path rule did not choose. A Moved or Copy marker under parent P gives home only. A marker at P's root naming P leaves P. An unknown id leaves the path rule. | PROJ-64, PROJ-69 | [058/23.7#4, 058/23.7#5, 058/23.7#6, 058/23.7#7] |
| AC-3. A Moved folder and its subfolders give `Held { Moved }`, never `default`. A copy gives Copy. An unreadable, absent-mount or marker-changed old root gives Ambiguous. A folder below a nested foreign marker is held even when the nearest marker is consistent or unknown. | PROJ-66, PROJ-69, PROJ-71, PROJ-72 | [058/23.2#41, 058/23.7#8] |
| AC-4. A mission stamped before the move gets no project layer and its notes are refused. A mission opened in a held folder reads as `Held`, never `None`. Its notes after a relink write nothing to `local/staged/` or any shared place. Project memory and context writes are refused. | PROJ-73, PROJ-74, PROJ-76 | [058/23.7#9, 058/23.7#10, 058/23.7#11, 058/23.7#12, 058/23.7#13] |
| AC-5. The test iterates the whole MCP tool list: from a held folder each tool is on the allowlist and writes nothing, is a review or Council marked as run without project memory, or is refused. For a moved private project and a folder below a nested foreign marker, `local/staged/`, `knowledge/`, `local/pending/`, `memory/agents/`, `sessions/` and every project's folders stay byte-identical. | PROJ-75, PROJ-76, PROJ-77 | [058/23.7#14, 058/23.7#15] |
| AC-6. The walk keeps its bounds and reports a marker that is a link, not a regular file, hardlinked, owned by another user, over 4 KiB or malformed. A malformed marker anywhere holds the folder. | PROJ-65, PROJ-66, PROJ-67 | [058/23.2#50, 058/23.7#16, 058/23.7#17, 058/23.7#18, 058/23.7#19] |
| AC-7. Both relink forms refuse a copy, in this or another workspace, with or without `--workspace`. A case-only rename and a link at the old path are not copies. | PROJ-70, PROJ-93 | [058/23.2#22, 058/23.7#20] |
| AC-8. `delphi relink` refuses each ambiguous case and says which. The long form relinks the missing-parent, absent-mount and changed-marker cases and still refuses a copy. Both forms refuse an old folder that exists but cannot be read. | PROJ-71, PROJ-87, PROJ-88 | [058/23.7#21] |
| AC-9. A source test lists the call sites of `relink_commit`: the two CLI forms only. No relay route, MCP tool, seat tool or daemon method names relink. | PROJ-91, PROJ-95 | [058/23.2#13, 058/23.7#22] |
| AC-10. Inside a seat of Delphi's own agents both forms exit 2 and write nothing. At the operator's terminal, and in a host session once PROJ-87 step 1 is built, they run with no prompt. `delphi`, `delphi chat` and `delphi mcp` started headless in a held folder write to neither registry. | PROJ-87, PROJ-89 | [058/23.7#23] |
| AC-11. A change to the record's root, the marker's id, the new root's identity or the destination between bind and commit is refused with "changed since you ran it" and no write. | PROJ-96 | [058/23.7#24] |
| AC-12. Every destination outside the bounds is refused. | PROJ-92 | [058/23.7#25] |
| AC-13. An id in two workspaces is refused without `--workspace`. With it, the other workspace's files are byte-identical. | PROJ-87, PROJ-94 | [058/23.7#26] |
| AC-14. `config.toml` entries written as `~/…`, through a link or with a missing tail are rewritten. A missing entry is added and a stale one is left and named. If the two files disagree afterwards, the commit fails and keeps the journal. | PROJ-98, PROJ-99 | [058/23.2#57, 058/23.7#27, 058/23.7#28, 058/23.7#29, 058/23.7#30] |
| AC-15. A crash after the `projects.json` step leaves a full journal. The next relink of the id re-runs every check, finishes it and says so. A journal whose first step never landed is rolled back. Other writers refuse meanwhile. | PROJ-99, PROJ-100 | [058/23.7#31, 058/23.7#32, 058/23.7#33, 058/23.7#34, 058/23.7#35] |
| AC-16. A markerless registration keeps resolving. `delphi relink` there says there is no marker, and nothing writes one. | PROJ-7, PROJ-87 | [058/23.7#36] |
| AC-17. Host-facing held and malformed lines carry no absolute path, say "ask the operator" and never read "no project scope: …". | PROJ-81, PROJ-82, PROJ-83 | [058/23.2#64, 058/23.7#37] |
| AC-18. The Copy line to a host never names the project, whether private, foreign or neither. | PROJ-82 | [058/23.7#38] |
| AC-19. A planted marker gives Copy if the root is present and Moved if it is gone. The folder is home-only either way, no workspace switches, no project layer is read, and only a typed relink re-points it. | PROJ-64, PROJ-80 | [058/23.7#39, 058/23.7#40, 058/23.7#41, 058/23.7#42] |
| AC-20. A dangling marker link makes `register` refuse and write nothing through it. Clone replaces a hardlinked marker and leaves the original byte-identical. A source test shows the one reader is used everywhere. | PROJ-67, PROJ-68, PROJ-90 | [058/23.7#43, 058/23.7#44, 058/23.7#45, 058/23.7#46] |
| AC-21. A concurrent `delphi project private <name> on` keeps its flag during a relink. A concurrent register keeps both records. The copy check sees a consistent view. | PROJ-97 | [058/23.7#47] |
| AC-22. A seat's write to `.delphi-project` at any depth is refused. | PROJ-79 | [058/23.2#77, 058/23.7#48] |
| AC-23. A sandboxed seat that runs `script -q /dev/null delphi relink` changes neither registry nor the marker. Run on macOS; without the sandbox it is recorded as not run, not as a pass. | PROJ-101 | [058/23.7#49] |
| AC-24. `delphi project scope`, the start notes and `describe()` show the right line for each kind. The `origin` remote is read without running git. | PROJ-81, PROJ-87 | [058/23.7#50] |
| AC-25 (when built). The startup prompt appears only at a terminal, for a marker in the working folder, and shows the binding. A changed binding is refused, N is remembered, and a copy is never offered y. | PROJ-104 | [058/23.7#51, 058/23.7#52, 058/23.7#53, 058/23.7#54, 058/23.7#55] |
| AC-26 and AC-27 (when built). The wider reporting and the marked lists. | PROJ-84, PROJ-85 | [058/23.7#56, 058/23.7#57] |
| AC-28 (when built). `projects.relink` is refused on the narrator, relay, host and app scopes and is absent from the MCP tool list. It gives the CLI's results. `/relink` adds no clock. | PROJ-105 | [058/23.7#58] |
| AC-29 (when built). `--write-marker` uses the one writer, within bounds, only when the old root is gone and no live root holds the id. | PROJ-106 | [058/23.7#59] |
| AC-30 (when built). The exclusion is added once, and nothing else in `.git/` is written. | PROJ-107 | [058/23.7#60] |
| Precedence, table-driven over the seven sources. When the launch folder is in a project and the roots name another, the launch wins and no `roots/list` is sent. | PROJ-108, PROJ-121 | [062/3.3.1#227, 062/3.3.1#312] |
| A root inside a project resolves it from a plugin-folder launch. Roots are asked only when the launch gives no project, and an invalid root gives home. | PROJ-108, PROJ-110 | [062/3.3.1#228, 062/3.3.1#229] |
| No source or entry point registers, marks, scaffolds or changes trust or labels, compared before and after. No MCP tool writes a pointer. | PROJ-119, PROJ-120, PROJ-181 | [062/3.3.1#230, 062/3.3.1#309] |
| Hostile roots (`http://`, relative, `..`, a link out of a project, an oversized URI) fall back and never panic. | PROJ-111, PROJ-131 | [062/3.3.1#231] |
| With a client that lacks roots, errors, or stays silent over 2 s, `initialize` and `tools/list` are unaffected. A launch in a project has no added delay. | PROJ-109, PROJ-121, PROJ-125 | [062/3.3.1#232] |
| `roots/list_changed` resolves again. An on-time reply serves a waiting call. A change after a completed response sends a fresh request without another tool call. | PROJ-126, PROJ-127 | [062/3.3.1#233, 062/3.3.2#9] |
| Silence then a change, a prompt reply to a superseded request, a reply to a retired id, and a late unsuperseded reply each behave as stated. | PROJ-127, PROJ-128 | [062/3.3.2#10] |
| A roots-waiting call followed by `tools/list`, a home-only call and a cancellation. | PROJ-130 | [062/3.3.2#11] |
| Old and new snapshots published at once; A, home, B stays home; A, home, A restores A if admitted; revocation while bound to A. The positive A to B switch is tested when part 5 is built. | PROJ-132, PROJ-133 | [062/3.3.2#13, 062/3.3.2#16] |
| A registry change between local admission and daemon dispatch returns no data and starts no work in the replacement project. | PROJ-134 | [062/3.3.2#4] |
| Sentinel strings in root names, URIs and invalid replies appear on neither stdout nor stderr. | PROJ-192 | [062/3.3.2#14] |
| A refused named source gives the home layer only and names the source. A stale pointer falls through and is shown stale. | PROJ-110 | [062/3.3.1#234] |
| Every source passes `admit`: a table over held, unregistered, marker problem, same-root duplicate, `default`, `launch_held`, `launch_changed` and ambiguous. A private project is not refused. The in-process and daemon results are equal on a fixture table. | PROJ-112, PROJ-114, PROJ-116, PROJ-117 | [062/3.3.1#32, 062/3.3.1#255, 062/3.3.1#316] |
| A held launch folder refuses a healthy flag, environment value and root, also when the daemon's folder and the link's folder are elsewhere. A pin to another healthy project lifts the hold, and the notes land in that project. A changed `launch_cwd` is refused. A private project launches, pins and is chosen by a root. | PROJ-113, PROJ-114, PROJ-149 | [062/3.3.1#256, 062/3.3.1#273, 062/3.3.1#322] |
| Nested folders resolve as `search_kb` does. With no daemon a pinned project's reads work, and the daemon's first call re-runs `admit`; a mismatch gives `scope_changed`. | PROJ-111, PROJ-117 | [062/3.3.1#257, 062/3.3.1#258, 062/3.3.1#319] |
| No host-facing diagnostic, brief line or error names a private or foreign project or a path, for each source. | PROJ-118 | [062/3.3.1#250] |
| `scaffold_status`, `request_review`, `ask_family` with a diff, and project scope each succeed from the plugin folder, once through roots and once through a pointer. | PROJ-108 | [062/3.3.1#241, 062/3.3.1#306] |
| A manual check on a real Copilot CLI records whether it offers roots and substitutes `${PWD}`. It stays open until a real run. | PROJ-194 | [062/3.3.1#242, 062/3.3.1#313] |
| After A to B, a request or URI with A's binding is refused, the old mission's stamp and taint are unchanged, a new mission is stamped B, and the label high-water mark is kept. | PROJ-135, PROJ-136, PROJ-137, PROJ-138 | [062/3.3.1#249, 062/3.3.1#317] |
| A result from A is served under its final taint when the flow is allowed, else `result_withheld`, kept, and fetchable after switching back. Another session is refused. With A removed, unregistered or held it is `scope_revoked`, never `scope_changed`. | PROJ-142, PROJ-143, PROJ-144 | [062/3.3.1#259, 062/3.3.1#260, 062/3.3.1#274, 062/3.3.1#320] |
| `research_feed` for an A job after a switch gets `scope_changed` and leaves the job untouched. `cancel_job` still works. | PROJ-141 | [062/3.3.1#278] |
| Each method's store, key and read-once behaviour matches the table. `council_result` rechecks admission at release. Ownership is checked from a second daemon too. | PROJ-146 | [062/3.3.1#279] |
| A second connection claiming a live session gets `session_in_use`. A resume with the same launch folder inherits disk-backed results; with a different one it is refused. | PROJ-149, PROJ-150, PROJ-160, PROJ-161 | [062/3.3.1#277] |
| Opening: of two simultaneous opens exactly one commits. A commit without the lock, from another peer, after expiry and a successor's Begin, with a `.hold` of another generation, or by a superseded opener is refused. A normal open succeeds with and without a record, and a successor with a matching `.hold` commits. The lock inode never changes. | PROJ-148, PROJ-152 | [062/3.3.1#281, 062/3.3.1#283, 062/3.3.1#284, 062/3.3.1#288, 062/3.3.1#292, 062/3.3.1#293, 062/3.3.1#294, 062/3.3.1#295, 062/3.3.1#296] |
| Ownership: a stalled probe gives `session_in_use` and starts no grace period. A confirmed loss, the grace period and then a successor raise the generation. Two daemons probing at once start one period. An owner change during a probe discards the stale result. | PROJ-154, PROJ-155 | [062/3.3.1#289, 062/3.3.1#290, 062/3.3.1#291, 062/3.3.1#297] |
| Reattachment: within 5 s the session continues and `attach_seq` rises. With no process left it ends after the grace period. A long idle gap keeps it held. A reattach discards an outstanding probe, also one against the old daemon's socket. A reattach after a successor published is refused. A third daemon's takeover is refused when the new owner answers live. | PROJ-158, PROJ-159 | [062/3.3.1#286, 062/3.3.1#287, 062/3.3.1#298, 062/3.3.1#299, 062/3.3.1#300, 062/3.3.1#301, 062/3.3.1#302] |
| Restart: another daemon accepts the existing token and refuses a competing open. A reconnect after exit needs the same folder and uid. After both daemons restart, the record, folder and chain are recovered. | PROJ-150, PROJ-160 | [062/3.3.1#282, 062/3.3.1#285, 062/3.3.1#303] |
| With no daemon, `initialize` and `tools/list` return in time and a project read works. The later open uses the launch folder from process start, even after a `chdir`. | PROJ-151 | [062/3.3.1#304] |
| The operator switches with one app click, one terminal command or one chat command, with no restart. Clearing returns to detection. A pin is seen by the other entry points and `doctor`. | PROJ-163, PROJ-166 | [062/3.3.1#235, 062/3.3.1#307, 062/3.3.1#315, 062/3.3.1#318] |
| `set --all` does not move a session pinned alone. A set without scope and with two sessions asks. A replaced session gives `session_changed`. | PROJ-168, PROJ-169 | [062/3.3.1#236, 062/3.3.1#308] |
| Each tampered pointer (a link, a wrong owner, group- or world-writable, bad JSON, an unknown schema) is ignored with one diagnostic. | PROJ-186 | [062/3.3.1#237] |
| A script with no TTY and no daemon outside a seat can set, show and clear. Inside a seat, from MCP and from the daemon it is refused. A refusal that cannot write leaves no record; one that can writes exactly one. | PROJ-171, PROJ-182, PROJ-183 | [062/3.3.1#238, 062/3.3.1#314] |
| Dead sessions are swept. | PROJ-167 | [062/3.3.1#239] |
| The same pin through each entry point gives semantically equal files and records, compared by field. Concurrent writes leave a valid file. Concurrent Undo and set leave one winner. Revisions are never reused, and after a lost counter every old Undo fails. | PROJ-163, PROJ-165, PROJ-170, PROJ-171 | [062/3.3.1#243, 062/3.3.1#248, 062/3.3.1#261, 062/3.3.1#275] |
| `app.pin_set` and `app.pin_clear` are listed only under `pin`, and `app.projects` only under `read`. A `pin` key reaches no other acting method, including `ratify.apply`, `settings.set`, `budget.set`, `permissions.set`, `mission.rewind`, pairing or any grant method. A host or narrator scope reaches none of them, nor the consent methods. | PROJ-175, PROJ-181 | [062/3.3.1#244, 062/3.3.1#245] |
| The app pins one session with Undo, writes the user pointer with none, opens the picker with several, and shows a read-only section without `pin`. A stale Undo does nothing. The workspace list's existing tests pass. | PROJ-172, PROJ-173, PROJ-174 | [062/3.3.1#246, 062/3.3.1#247, 062/3.3.1#313, 062/3.3.1#313] |
| Pairing by `delphi app` gives `pin`; code pairing stays `read`; an older key is neither upgraded nor forced to re-pair. A raw consent call without a valid signature gets `consent_invalid`. A `read`-only key gets `grant_missing` on every pin call. Run on both profile states. | PROJ-175, PROJ-176, PROJ-177 | [062/3.3.1#262, 062/3.3.1#263, 062/3.3.1#264, 062/3.3.1#265, 062/3.3.1#266, 062/3.3.1#267] |
| A real Allow gives `pin` only and writes `app.consent` and `app.granted`. A replayed or expired challenge, one for another key, home or daemon boot, or one signed under an older `pin_epoch` fails. After a removal or revoke, a pending Allow cannot restore the grant. The terminal gives the same results. | PROJ-177, PROJ-178, PROJ-179 | [062/3.3.1#268, 062/3.3.1#269, 062/3.3.1#270, 062/3.3.1#271, 062/3.3.1#272, 062/3.3.1#321] |
| `Remove pin` needs `pin`, removes only the key's authority, and leaves pointers and direct writes as they were. A key with a credential or a verified second factor gets the Allow; one with neither gets the terminal text. | PROJ-177, PROJ-178 | [062/3.3.1#276, 062/3.3.1#280] |
| On a verified profile an unattended seat is refused the app socket, `key.json` and `local/mcp/`. On any other profile the exposure is disclosed in `app.hello`, `doctor`, the dialog and the grant output. The verified case is pending until the sandbox profile it needs is merged. | PROJ-180, PROJ-185 | [062/3.3.1#251, 062/3.3.1#252, 062/3.3.1#253, 062/3.3.1#254] |
| `doctor` and `show` print the source, the shadowed list with codes and the fix, and the `pin` warning. A fixture holds the app's text for each reason code equal to the CLI's. Every surface renders the same record. | PROJ-180, PROJ-188, PROJ-189, PROJ-190 | [062/3.3.1#187, 062/3.3.1#240, 062/3.3.1#247, 062/3.3.1#310] |
| `a5_config_passes_folder_only_on_verified_hosts`; `a5_verified_rows_cite_probe`; the golden `tools/list` is unchanged. | PROJ-121, PROJ-195, PROJ-196, PROJ-198 | [062/3.3.3#48, 062/3.3.3#49, 062/3.3.3#50, 062/3.3.3#57] |
| `a5_wrapper_unset_var_launches_as_today`; `a5_wrapper_set_var_passes_cwd`; `a5_wrapper_value_is_data_not_script`. | PROJ-196, PROJ-197 | [062/3.3.3#51, 062/3.3.3#54] |
| `project init` typed by the operator prints the paths and runs with no question. Started by one of Delphi's agents, it asks, or refuses without `--yes`. | PROJ-29 | [review:g4-d07] |
| A coding tool started in an unregistered folder reads the home layer and the default project, and its notes land in the default project. A refused source, an ambiguity and a held folder still give the home layer only. | PROJ-14, PROJ-108, PROJ-116 | [review:g4-d24] |
| Registering a folder where the marker cannot be written fails with a message and leaves both registry files unchanged. A successful registration writes the marker and no `_index.md`. | PROJ-6, PROJ-10, PROJ-26 | [review:g4-c36, review:g4-c38] |
| `delphi project list` says which folders cannot be found (when built). | PROJ-208 | [review:g4-c39] |
| `delphi workspace set` on a folder of a different workspace is refused, names that workspace and writes nothing. | PROJ-164 | [review:g4-c41] |
| A sandboxed session that cannot open the lock file opens and commits under the fallback ownership rule. | PROJ-154, PROJ-156 | [review:g4-c42] |
| A mission opened in a folder with a malformed marker is stamped `held:` with an empty id and refuses writes. | PROJ-74 | [review:g4-f42] |
| `a5_check_equals_server_resolution`; `a5_check_project_block_prints_no_name_or_path`; `a5_check_project_lines_do_not_change_exit_code`; `a5_check_reports_hooks_mismatch`. | PROJ-202, PROJ-203, PROJ-204 | [062/3.3.3#52, 062/3.3.3#53, 062/3.3.3#55, 062/3.3.3#56] |
