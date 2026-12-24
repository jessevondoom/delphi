---
id: spec-159
title: "159: Working on one project together: join a shared project, see what teammates added, and use the org bundle in the coding tool"
author: architect
timestamp: "2026-12-23T00:00:00Z"
status: approved
approved_by: operator (2026-12-23)  # at 1291d28e8, PR #1436, "Approve all three, merge 1429, 1437, 1436 and 1435"; the open decisions of section 10 as recommended
release: "0.7.8"
source_type: internal_generated
confidence: medium
source_mission: 2026-10-23-foundational-design
tags: [collaboration, projects, bundles, onboarding, host-tools, 0.7.8]
---

# Spec 159: Working on one project together

> **Release:** `0.7.8`. **Author:** `architect`. **Status:** approved by the operator on 2026-12-23, at `1291d28e8`: "Approve all three, merge 1429, 1437, 1436 and 1435". An earlier approval the same day (PR #1436, at `39b5c4d74`: "Approve both, merge 1430, 1429, 1432, 1427, 1436 and 1437") covered an earlier text and OD-1 to OD-4 of §10 as recommended. What changed since: new projects go into the existing workspace (§4.1 item 11, AC-5c, OD-5), the restart sentence of §4.1 item 8, and `specs/138b`-A10 in 0.7.6 as a precondition (§4.1 item 10, OD-3). Its four cross-family red-team reads are recorded in §11.

## 1. Scope

A small group of close colleagues works on one real project from January 4, 2027. They share it through git. Each person has their own Delphi install and works mostly in their coding tool.

What goes wrong for the second person today, in their words:

1. "I cloned the project and Delphi will not let me register it. It says the marker is not in my registry."
2. "I pulled. What did the others add? My agent does not know either."
3. "Our bundle has a skill and our goals. My coding tool cannot find the skill, and the strategist does not know the goals."
4. "The bundle in our repository changed. `update` refuses and tells me to add it again, and I cannot see what changed."

This spec fixes those four. It also fixes a fault that a committed marker brings (git worktrees are held as copies), keeps raw research out of git, puts a new project into the workspace that is already there, and fixes one small claim defect.

**Decided by the operator, 2026-12-23, and not open here:** syncing through git is fine; pointers over full research; no agent-to-agent channel; terminal-only add and edit is fine; the coding-tool plugin may be the main surface; one project is what the operator sees, never a daemon; no Xenia in this test; onboarding must not be a poor experience.

### Non-goals

- No sync, fetch, pull, commit or push by Delphi. People use git.
- No messages between agents of different people, and no Xenia.
- No app or console screen. The app is later work (§8).
- **No change to which project the app works in.** Today work started in the app carries no project (`crates/delphi-engine/src/app_requests.rs`). `specs/138b`-A10 fixes it in 0.7.6, before this release (§4.1 item 10).
- No signing requirement and no change to what a signature means.
- No shared research notes, and no import of a teammate's claims or sources (§8, later work).
- No news of branches other than the shared one.
- No merge of existing workspaces, and no moving of a project from one to another (§8, later work).

## 2. Premises

Checked by reading the files on 2026-12-23, unless marked **unverified**. Each slice confirms its premises at its own base. A premise that fails comes back in the pull request body.

1. `register` refuses a marker whose id this workspace does not hold (`crates/delphi/src/home.rs:291-299`). It suggests `relink` or `project clone`, and neither helps: both need the id registered (`home.rs:354-367`; `specs/058` §23.3.2).
2. `workspace_for_registration` runs before that refusal. For a git repository it does not know, it makes a new workspace (`crates/delphi/src/project.rs:77-102`, `159-168`). Endpoints, bundles and settings belong to a workspace, so a new one has no model access.
3. `init` on a folder with the whole scaffold prints "already present; no files will be changed" and does not register it (`project.rs:273-288`). `init --yes` exists.
4. A marker id registered nowhere is ignored in silence (`crates/delphi-engine/src/scope.rs:230-231`; `specs/058` §23.3.1 row 2). The host is told to run `delphi project init` (`crates/delphi-engine/src/mcp_project.rs:467-496`), which premise 3 makes useless.
5. The host tools list and read `_index.md` and the Markdown under `specs/`, `plans/`, `context/` and `research/` (`mcp_project.rs:18`, `94-107`). Mission findings are written to the workspace, not the project (`crates/delphi-engine/src/finding_record.rs:424-441`).
6. A project's research is written to `<project>/research/topics/<id>/`, answer and record included. The claims it lists live in the library of the install that ran it (`crates/delphi-engine/src/research_record.rs:649-655`).
7. A topic is hidden from host tools when a source it read cannot be read here (`research_index.rs:353-371`; `evidence_pack.rs:255-292`), so a teammate's topics should be hidden. **Read from the code; not run.**
8. A private topic is written in the same project folder with `private: true`. Nothing found keeps it out of a commit.
9. `get_agent` packs already carry a bundle's guidance, rules and skills for the role (`crates/delphi-engine/src/mcp_packs.rs:743-746`; `specs/024` §10.2). Skill bodies over 3 KiB, or past 6 KiB in all, are named only (`bundle_load.rs`).
10. `list_skills` and `get_skill` read the release's skills only (`mcp_packs.rs:496-532`). A bundle skill that is only named in the pack cannot be opened.
11. The org-context slice reaches Delphi's own spans only (`specs/026` §11.1). `org_context::build` is public, deterministic and needs no daemon (`org_context.rs:163`).
12. The pack fingerprint behind `list_roles` leaves out `local/bundles.lock` (`mcp_packs.rs:300-325`), so its hashes can be stale after a bundle change.
13. An unsigned bundle has no publisher to continue, so `update` refuses a later version and `add` accepts it (`bundle_add.rs:324-328`; `specs/024` §2.3). A re-add keeps the order and the skill-role narrowing, and resets a one-off trust raise (`bundle_add.rs:461-475`). `apply` can already be bound to one expected hash.
14. A remote claim is renewed when `by` matches, and released on the same test (`crates/delphi/src/claim_refs.rs:323`, `380`). `by` defaults to the branch name (`:355`). `machine` is stored but not compared.
15. **Unverified:** the `repo_*` tools of `specs/157` §4 are not built. Nothing here depends on them.
16. Seats of a host-run Council get their brief by calling `get_agent`: `specs/106` §4 item 2 describes seat files that way. **Unverified** in the generated files.
17. **A git worktree is held as a copy.** Any other folder with the same marker is a `Copy` when the registered root is live (`scope.rs:241-244`), and the text has no exception for worktrees. A committed marker is in every worktree, inside the project folder or beside it. Delphi's own build worktrees are not affected: they are inside the Delphi home, where the walk does not run (`scope.rs:169-172`).
18. `git_facts` in `crates/delphi/src/slice_claims.rs:102-146` reads a checkout's top folder and common git directory from files, with no git process.
19. The undo of a failed registration removes the marker when that call made the record (`home.rs:261-280`). Today such a call always wrote the marker too. A join makes a record for a marker it did not write, so the same undo would delete a committed file.
20. A daemon reads its project list at start (`crates/delphi-engine/src/boot.rs:31-47`), so building in a project joined later needs a restart. **Unverified:** whether a configuration reload also refreshes the list.
21. `crates/delphi-engine/src/worktree.rs:42-88` already starts git with fixed settings, a cleared environment and no user configuration. It has no time limit.
22. `specs_status` reports any project spec with `status: approved` as `buildable`, from the file alone (`mcp_project.rs:404-409`). A build Delphi runs itself does not go by that. It needs a spec ratified in that person's own workspace, or, when no spec is named, their yes on the card "build without a ratified spec" for a small build (`crates/delphi-engine/src/engine.rs:3658-3673`, `finalize.rs:22-35`). The same is checked before a merge (`gates.rs:166-182`).
23. An added bundle's rules, guidance and skills load for the whole workspace, not for one project (`bundle_load.rs:65`, `90`, `141`).
24. `bundle add` already refuses links, text that is not UTF-8, control characters (NUL and terminal escapes included) and direction-changing characters, in every text file of a bundle (`crates/delphi-bundle/src/tree.rs:162-179`, `195-247`).
25. The coding tool's Delphi server holds the workspace it was started with (`mcp_host.rs:1074-1110`). **Unverified:** how it picks that workspace at start.
26. `workspace_for_registration` has one caller, `register`, and is the only caller of `free_workspace_name` (`project.rs:53-102`, `159-168`). `register` serves `project register` and `project init`. Bare `delphi` and `delphi setup` register no project: outside every registered project they use the workspace `default`, and make it when it is not there (`start.rs:18-40`, `setup.rs:652-670`). The host tools only suggest a command (`mcp_project.rs:467-496`). `delphi init` makes the workspace it is told to make (`main.rs:933-960`). **Unverified:** that no other code makes a workspace; S1 confirms it with a text search.
27. A project outside git goes to `default` today, also when other workspaces exist (`project.rs:91`). No `delphi project` command moves or removes a registration (`project.rs:486-530`).
28. `--workspace` or `DELPHI_WORKSPACE` with a name that does not exist is refused today, and makes nothing (`home.rs:586-594`, `project.rs:88-90`). `project register` and `project init` do not look at `DELPHI_SEAT`; `delphi relink` refuses with it set (`specs/058` §23.2 R11).
29. A private project shares none of its research, and its own sessions still read what the others share (`project.rs:350-354`).

## 3. What this amends

| Approved text | Change |
| :-- | :-- |
| `specs/058` §23.2 R3, §23.3.1 rows 5 and 7 | A linked git worktree of the registered checkout is not a copy (§4.1 item 1). A second full clone still is. |
| `specs/058` §23.3.1 row 2 | An id registered nowhere is still not a project and still not held. When §4.1 item 2's conditions hold, the folder is also reported as joinable. |
| `specs/058` §23.3.2 | Adds `project join`. `relink_commit` stays the only code that changes an existing record's root (R2). |
| `specs/058` §23.5 D6 and AC-30 | **Withdrawn.** Keeping the marker out of git would stop every teammate from joining. The marker is committed on purpose. |
| `specs/006` §3.1 and §3.5, `specs/058` §3.1 | Registering a project no longer makes a workspace named after its folder. It uses the one that is there (§4.1 item 11). |
| `specs/105` §3 | Adds at most one collaboration line to the brief (§4.6). |
| `specs/062` §4.1 | Adds one read-only tool, `project_news`. `list_skills` and `get_skill` cover added bundles. |
| `specs/106` §3 item 4 | The pack fingerprint includes the bundle lock. |
| `specs/026` §3.1 | The same roles get the slice through `get_agent` too. |
| `specs/024` §2.3, §4.3, AC-2 | Adds `bundle review`. `update` still refuses an unsigned later version, and its message names `review`. |
| `specs/112` §2 | Raw topics in a project are kept out of git (§4.5). |
| `specs/135` §14.11 items 4 and 6 | The holder is `by` and `machine` together. |

## 4. Design

### 4.1 Join a shared project

`delphi project join [path]` joins a clone under the project's own id.

1. **Worktrees first.** A folder with the project's marker is not a copy when it and the registered root are checkouts of one repository. That means: both have the same common git directory; each is that repository's main checkout or is listed in its worktree records; and the folder has the same place inside its checkout as the root has inside its own. Paths are resolved before they are compared. This is read from files, with no git process. Whether the root holds a marker at that moment does not matter.
   - Such a folder then works as it does today with no marker in git. Inside the project's root it is the project. Elsewhere it is an unregistered folder. The marker still selects nothing (R1).
   - The rule is checked before rows 5 and 7.
   - Anything that cannot be read stays held, as today.
2. **Conditions to join**, all checked before anything is written: the folder is the top of a git checkout; its marker is well formed (read by `project_marker.rs`); the id is in no registry of this Delphi home; the folder is not held; it is inside the bounds of `specs/058` §23.2 R9. A linked worktree of a repository not joined yet is refused, and the message names the main checkout.
3. **One question, at a terminal:** `Join this shared project? Folder: <path>. Shared from: <origin address>. Workspace: <name>. [y/N]`. The address is shown without anything before an `@` in its host part and without a query, or reads `no origin remote`. A session without a terminal, or a seat (`DELPHI_SEAT=1`), is refused with the command to run. There is no `--yes`.
4. **The workspace.** The one named by `--workspace` or `DELPHI_WORKSPACE`; else the only one; else, with several, the person picks from a list that shows the projects each holds. With none, `default` is made after the yes. Joining never makes a workspace for one repository, because that one would have no model access and no bundles (premise 2).
5. **On yes**, both registries are written by `register_and_list` under the existing locks, with every condition checked again. Joining never writes, changes or deletes the marker, also when a failed write is undone (premise 19).
6. **One route in.** `project register` and `project init` in a joinable folder ask the same question. With `--yes`, with no terminal, or in a seat (`DELPHI_SEAT=1`), they are refused and name `delphi project join`. `register` checks the marker before it picks a workspace. When it refuses a folder, joinable or not, it leaves no new workspace, and a marker that was already there stays.
7. **A second full clone** stays held. Its message says: `This is a second copy of <name>, registered at <path>. Work there, or run delphi project clone to make this a separate project. That changes the committed .delphi-project file: do not push it to the shared project.`
   - **A fork** joins under the original id when it is the only copy on the machine. Ids matter only inside one home. When both are on one machine, `project clone` gives the fork its own id.
8. **What it prints next**, in this order: that the project is joined; that a coding-tool session already open in this folder must be started again; that a build asked for in the terminal needs a running Delphi restarted first, while the app only needs the project picked; the `delphi bundle add '<full path>'` command for each folder that holds a `bundle.toml`, at most five, with the sentence `An added bundle applies to every project in workspace <name>.`; how to connect the coding tool if it is not connected; and the project's name as the app shows it.
   - The full path makes the command work from any folder. The search follows no links. A command is printed only when the part of the path inside the project uses `A-Z a-z 0-9 . _ / -` with no part starting with `-`, and the rest holds no `'` or control character. Others are counted: `2 more bundles have folder names Delphi will not print as a command.`
9. **In the coding tool**, a joinable folder is reported in fixed words: `This folder is a shared Delphi project that is not joined on this machine. Ask the operator to run delphi project join, then start a new session here.` No text from the marker or the repository is included. This replaces the wrong `project init` advice. A session that was open before the join keeps saying this and works as in an unregistered folder until it is started again.
10. **Where joining ends.** S1 makes the coding tool work in the joined project, by its folder, in the workspace that was picked. The app does so through `specs/138b`-A10, which ships in 0.7.6. That is a precondition of this release: this spec does not build it, and 0.7.8 is not tagged without it.
11. **A new project goes into the existing workspace.** This is for `project register` and `project init` in a folder that no registered project contains, that is not held, and that has no `.delphi-project` in it or above it (on the walk of `specs/058` §23.2 R5), in git or not. Any other folder that no registered project contains is never registered as new: a joinable one gets item 6's question, and the rest are refused as items 1, 2 and 7 and `specs/058` §23.3.1 say, or are told where the marker is. A seat (`DELPHI_SEAT=1`) is refused, as `delphi relink` refuses one. A folder inside a registered project, `--workspace` and `DELPHI_WORKSPACE` work as today; a workspace name that does not exist is refused, as today (premise 28).
    - **One workspace:** it is used, with no question, also without a terminal. **Several:** the person picks from item 4's list. Without a terminal the command is refused, names `--workspace` and changes nothing; `init --yes` answers the question about the folders to create, not this one. **None:** `default` is chosen, and made only when the registration is written. `free_workspace_name` goes, and one function chooses for joining and registering.
    - **What it costs.** Projects in one workspace share its model access, its settings and what was ratified in it, its bundles (guidance, rules and skills), its knowledge and its general lessons. By default they also read each other's research. `delphi project private <name> on` hides that project's research from the others; it still reads theirs (premise 29). They share one running Delphi, so stopping or restarting it touches them all. Goals, and lessons kept for one project, stay with that project.
    - **What it says,** before the registration is written.
      - With one workspace or none: `Adding <project> to workspace <name>; no command moves it later. Projects there share model access, settings, lessons, and bundle rules and skills, and read each other's research, except that of a project marked private. To keep another project apart, first run delphi init --workspace <new name> in its folder.`
      - With several, the list ends with the second sentence and `To keep this project apart, cancel and run delphi init --workspace <new name> here.` After the pick it prints the first sentence. Picking none changes nothing. Item 4's list for joining has neither text.
      - Afterwards it prints item 8's sentences on open sessions and a running Delphi.
    - **A separate workspace** is always the person's choice: `delphi init --workspace <new name>`, then `delphi project register <folder> --workspace <new name>`. It starts with no model access and no bundles. When the home already has a workspace, `delphi init` first prints what the projects of one workspace share, and that `delphi project register` adds a project to the one that is there. With `--non-interactive` it prints the same and goes on. The choice comes first, because no command moves a registered project later. The guide says so.
    - **Nothing registers by itself.** Bare `delphi`, `delphi setup` and the host tools go on registering no project (premise 26). Outside every project, bare `delphi` and `delphi setup` still use `default`, and make it when it is missing.
    - **Existing workspaces** and their projects stay as they are. Nothing is merged or moved.

**R1 holds.** A marker never joins, selects or activates anything. The operator's answer does.

**Files:** `crates/delphi/src/project.rs`, `home.rs`, `slice_claims.rs` (`git_facts` moves to `crates/delphi-core`), `main.rs` (`CMDS`), `crates/delphi-engine/src/scope.rs`, `mcp_project.rs`, `docs/guides/joining-a-shared-project.md` (new).

### 4.2 The bundle's skills and goals in the coding tool

1. **`list_skills`** also lists the skills of added, active bundles, each as `bundle:<org>/<bundle>/<skill>`, with its description, version, provenance and roles.
   - The prefix means a bundle skill can never replace a release skill of the same name.
   - The rules of `bundle_load::skills` decide what is listed: operator narrowing, team shadowing, higher order wins. A skill narrowed to no role is not listed.
2. **`get_skill`** takes that name and serves the body after the same verified read and no-relaxation check, with one provenance line. It serves only a skill that `list_skills` lists, by the same rules; a narrowed, shadowed or inactive one is `unknown skill`. The existing size limit and `section` argument apply. Scripts are never served.
3. **Goals.** For a role whose manifest lists `org-context`, `get_agent` ends with the slice from `org_context::build`, for the active project only. Goals come from added bundles, never from a folder that was not added.
   - It keeps its own 4 KiB cap and its fixed sentence that it informs and authorizes nothing. It is fenced as data.
   - It is outside the pack: it does not count toward the pack's size limits and does not change `pack_hash`.
   - An `unchanged` answer carries it too. One server serves several workers, so it cannot know which of them has the goals.
   - It is added in the tool's answer, not in `Packs::pack_for`, so prompts built from packs do not change. `get_agent` takes `goals: false`, and the Council skill and the generated seat files tell a seat to pass it.
4. **Fingerprint.** `sources_fingerprint` includes `local/bundles.lock`.

**Files:** `crates/delphi-engine/src/mcp_packs.rs`, `mcp_host.rs`, `bundle_load.rs`, `org_context.rs`, the plugin's Council skill and the generator of its seat files.

### 4.3 Review a bundle that changed after a pull

`delphi bundle review [name]` is for an unsigned bundle whose recorded source is a folder.

1. It compares the added copy in the cache with the folder, offline. If nothing changed, it says so and exits 0.
2. It first runs every check that `bundle add` runs (premise 24). If one fails, it shows the failures and asks nothing. So no text it shows can use an escape or a direction-changing character to hide a line. Then it shows the version, the changelog, and the text of **every** file added, removed or changed: skills, rules, guidance, roles, deny lists, knowledge and `bundle.toml`. An added file is shown whole.
   - Scripts are shown too, marked `never run or served by Delphi`. Only pictures, PDFs and vector caches, which `add` allows as binary, are listed by name and size.
   - A file with more than 400 added or changed lines is cut, with a line that says how many are left. `--full` shows all. While anything is cut, the question says so.
3. It asks once, at a terminal: `Use this version? [y/N]`. There is no `--yes`. A seat is refused.
4. On yes, it re-adds through the existing `apply`, bound to the hash it showed. If the folder changed in between, nothing is added.
5. Order and skill-role narrowing are kept. A one-off trust raise ends, as today.
6. It accepts only unsigned to unsigned, from the same recorded folder and with the same org and name. Anything else is sent to `update` or `add` with today's rules.
7. If the bundle's file list does not match its files, it refuses, and says the author must rebuild the bundle's manifest and commit it.

**Files:** `crates/delphi/src/bundle_cmd.rs`, `bundle_life.rs`, `bundle_add.rs`, `main.rs`; `crates/delphi-engine/src/host_hooks.rs` (the brief line).

### 4.4 What teammates added

One read, three places: `delphi project news`, the read-only tool `project_news`, and one brief line.

1. **The shared branch.** `origin/HEAD`, else `origin/main`, else `origin/master`. With no `origin` and exactly one other remote, the same on that one. Otherwise the answer is `No shared branch found`, and nothing is listed. The reader's own branch may have no upstream, and `HEAD` may be detached. In a fork, `origin` is the fork, so every answer names the branch it read.
2. **Range.** From the mark to the newest commit of the shared branch, as last fetched. Delphi never fetches, and every answer says `as last fetched <time>`, or `fetch time unknown`. An item the reader's checkout does not have is marked `not pulled yet`.
3. **The mark** is the last commit both looked at and pulled. A look moves it to the newest commit that the checkout and the shared branch have in common. It never moves backward while the old mark is still in the shared branch. So an item seen before pulling is listed again after the pull.
4. **First look, a mark no longer in the shared branch, or no common commit:** the newest 30 items, whatever their date, and the answer says so. That look sets the mark afresh, so the next one is normal again. With no common commit there is no mark yet.
5. **Whose.** Commits by the reader's own configured `user.email` and merge commits are left out, and the answer says how many carry that address. With no email set, all are shown and the answer says so.
6. **What.** Added and changed files, grouped as specs, plans, context, research, and added bundles that live in this project. `research/topics/` is skipped. All other files are one number. At most 30 items, newest first, then `and N more`. `--all`, or `all` on the tool, shows up to 500, the reader's own included.
7. **An item** is a path, `added` or `changed`, the short commit, the date and the author name. A file `mcp_project` already serves also has a one-line title. No file body, difference or commit message is returned. The agent opens the file with the tools it has. Items are fenced as data (§5 rule 1).
8. **Where the mark is kept.** In the workspace's private layer for the project (`local/projects/<id>/`), never in the repository. The previous mark is kept, and `--previous`, or `previous` on the tool, shows that list again. It is replaced only when the mark moves. The brief never moves it (OD-1 says what does).
9. **Git rules.** The launcher in `worktree.rs` is shared, not copied. Every call has fixed arguments and no shell, a cleared environment, hooks and external commands off, no pager, prompt or credential helper, no external diff or text conversion, no replaced objects, no fetching of missing objects, a 10 s limit and capped output. The reader's email is read by one `git config --get` call, the only one that sees user configuration. A git error is one plain sentence and an empty list, and the mark does not move.
10. **Who is offered it:** a host session whose folder resolves to the active project. A guest or a narrower key gets `not_offered`.

**Files:** `crates/delphi-engine/src/worktree.rs`, `project_news.rs` (new), `mcp_host.rs`, `crates/delphi/src/project.rs`, `crates/delphi/tests/spawn_sites.toml`. **The last one is gate-changing, so the operator merges S4 at a terminal.**

### 4.5 Raw research stays out of git

1. **The ignore file.** `<project>/research/topics/` gets a `.gitignore` holding `*`. The file ignores itself too, so nobody sees a change. It works the same in new, existing and joined projects, also when older topics are already in the folder.
2. **The order, before a run starts or continues a topic:**
   1. If `research/`, `research/topics/` or the topic's folder is a link, the run is refused.
   2. In a git checkout, Delphi asks git whether it tracks anything in the topic's folder. If it does, or git gives no answer in 10 s, the run is refused. Nothing has been written yet.
   3. If `research/topics/` has no `.gitignore`, Delphi writes it. One that is already there is never changed.
   4. In a git checkout, Delphi asks git whether the topic's folder itself is ignored, which covers every file in it. If it is not, or git gives no answer in 10 s, the run is refused. No topic file is written. An ignore file written in the step before stays, and does no harm.

   Every refusal says why. Outside a git checkout only the first and third steps apply.
3. **Topics git already tracks** stay tracked: an ignore file does not remove them. For such a topic the message offers a new topic first. It then names the command that stops the tracking (`git rm -r --cached research/topics/<id>`), with this warning: `After you push this, the next pull deletes the topic from every teammate's folder. Older commits still hold it.` (OD-2).
4. **How people share a pointer on January 4.** They, or their agent when asked, put the link and one line on why it matters in a Markdown file under `plans/`, `context/` or `research/`, and commit it. Search and `project_news` find it with no new code. The guide shows an example.
5. The ignore file arrives with the first research run after the update. Until then, older topics that nobody committed can still be committed. The guide has each project add `research/topics/` to its own `.gitignore` before January 4. That also passes the check of item 2.

**Files:** `crates/delphi-engine/src/research_record.rs`, `worktree.rs` (the question to git, with its time limit; it needs nothing from S4), `docs/guides/joining-a-shared-project.md`.

### 4.6 The brief line

At most one line, from fixed words and numbers, first match wins:

1. joinable: the sentence of §4.1 item 9;
2. an added bundle in this project changed: `An org bundle in this project changed. Ask the operator to run delphi bundle review.`;
3. news, counting only what is already pulled: `Teammates added 3 specs and 1 plan since you last looked. Call project_news.`

It has 500 ms of the hook's 2 s. Past that, or on any error, it is left out. The 1,500 character limit does not change. Each slice adds its own case.

**Files:** `crates/delphi-engine/src/host_hooks.rs`.

### 4.7 Two people, one slice

A remote claim is renewed or released only when `by` and `machine` both match. Otherwise it is refused, and the message names the machine. `--take` works as today, and its message names the machine it took from. One person with two machines, or two Delphi homes, uses `--take`; the message says so.

**Files:** `crates/delphi/src/claim_refs.rs`, `claim_refs_tests.rs`.

## 5. Security and trust rules

1. **Everything from a teammate is data.** Files, titles, paths, branch and author names, commit dates, the holder and machine of a claim, and the origin address are `external_untrusted`. Each is one line, at most 120 characters (a path at most 200), with control and direction-changing characters removed. Text that reaches an agent is fenced. None is ever an instruction, and none approves a build Delphi runs itself. One thing is weaker: coding tools are told that a spec marked approved in the repository is buildable (item 3).
2. **Names can be forged.** Anyone who can push can write any author name. The answer says `author names are as written in git`. One rule reads the address: §4.4 item 5 leaves out the reader's own commits. So a forged address can hide a commit from the list. The count and `--all` show it. Nothing else reads them.
3. **Joining ratifies nothing, adds no bundle, raises no tier and runs nothing.** But a spec that says `status: approved` in the shared repository is then shown as approved, and as buildable, to the coding-tool agents of everyone who joined (premise 22, OD-4). A build Delphi runs itself still needs that person's own ratification or yes. The guide says both.
4. **Delphi offers no other way in.** No host tool, daemon method, relay route or `--yes` joins a project or accepts a changed bundle, and both commands refuse a seat and a session without a terminal. The typed yes confirms what the person meant. It is no defence against a process that has the person's own shell (`GOVERNANCE.md` §5.13); there the coding tool's own permissions decide.
5. **A bundle's skills and goals reach agents only after the operator added that exact content.** A pull changes the folder, not the added copy. Once added, its rules, guidance and skills apply to every project in that workspace (premise 23); only its goals follow the active project.
6. **No new outbound path.** Nothing here uses the network.
7. **Stated residual.** A teammate who can push can change a skill that a colleague then accepts in a hurry. The text difference in §4.3 is the control. A signature would prove who made the change, not that it is good.

## 6. Acceptance criteria and verification

Every slice runs the three repository gates (`AGENTS.md`). All tests use temporary homes and local bare remotes.

| AC | Slice | Criterion | Test |
| :-- | :-- | :-- | :-- |
| AC-1 | S1 | In a clone with an unknown id, `join` answered yes registers it under the same id; the work tree has no change, also when a write fails and is undone | `cargo test -p delphi project_join` |
| AC-2 | S1 | Answered no, without a terminal, or with `DELPHI_SEAT=1`: refused, and the home is byte-for-byte unchanged | same |
| AC-3 | S1 | With the marker committed, a worktree inside the root works in the project and one beside it is an unregistered folder; neither is held, also when the root's branch has no marker. A folder with forged worktree records and a second full clone are held | `cargo test -p delphi-engine scope` |
| AC-4 | S1 | `register` and `init` in a joinable clone ask the same question; `init --yes` is refused; a `register` refused in a joinable clone, a second clone or a folder with a malformed marker leaves no new workspace and leaves the marker as it was | `cargo test -p delphi project_join` |
| AC-5 | S1 | With no, one and several workspaces, the project lands where §4.1 item 4 says. A tool server started in the clone before the join still gives the fixed sentence after it and stamps nothing with the project; one started after it uses that workspace and project | same |
| AC-5a | S1 | The host line is the fixed sentence, also when the folder name and marker hold instruction-like text; credentials are not printed, a lone token before `@` included; a bundle folder named `-x; rm` or reached through a link is not printed; a printed command works from another folder and with a space in the home path | same |
| AC-5b | S1 | After a join, a new session in the clone is stamped with the joined id without a daemon restart, and so is a mission started in the app after the project is chosen there | `cargo test -p delphi --test shared_project` |
| AC-5c | S1 | `register` and `init` of a new project, once in git and once outside it: with one workspace, whatever its name, the project lands there and no workspace is made, also without a terminal; with several, the list is shown, and without a terminal the command is refused, names `--workspace`, and leaves the home and the folder byte-for-byte unchanged, also with `init --yes`; a pick lands in the picked workspace, and no pick changes nothing; with none, only `default` is made, and not even that when `init` is declined. `--workspace` and `DELPHI_WORKSPACE` still decide, and an unknown name is refused. Each of these leaves the home unchanged: a second clone, a damaged marker, a subfolder of a joinable clone, and `DELPHI_SEAT=1`. The text of §4.1 item 11 is on the screen before the registry is written, and item 8's two sentences after it. `delphi init --workspace <new name>`, with and without `--non-interactive`, prints what is shared when the home already has a workspace, and a project registered with that name lands in it. Projects already registered in other workspaces are unchanged. Bare `delphi` in an unregistered folder registers nothing | `cargo test -p delphi project_register` |
| AC-6 | S2 | `list_skills` shows a bundle skill with its prefix; `get_skill` serves a body over 3 KiB; a changed cache file is refused; a release skill of the same name is unaffected; a script is never served; a skill narrowed to no role, a shadowed one and one of a removed bundle are neither listed nor served | `cargo test -p delphi-engine mcp_packs` |
| AC-7 | S2 | Each `org-context` role gets the active project's goals from `get_agent`; an `unchanged` answer carries them too, also to a second worker on the same server; `builder` never gets them; `goals: false` leaves them out; `pack_hash` is the same with and without; with a second project in the same workspace, neither project gets the other's goals, also in an `unchanged` answer | same |
| AC-8 | S2 | After a bundle is added, `list_roles` in a running server shows the new pack hashes | same |
| AC-9 | S3 | `review` shows the whole text of an added skill, the text difference of a changed skill, knowledge file and `bundle.toml`, and says when a file is cut; yes re-adds and keeps order and narrowing; no changes nothing | `cargo test -p delphi bundle_review` |
| AC-10 | S3 | A folder changed after it was shown, a signed bundle, another org or name, a stale file list, a link, and a skill, knowledge file or `bundle.toml` with a NUL byte, a terminal escape, a direction-changing character or text that is not UTF-8 are each refused, with nothing added; all but the first are refused before the question. A trust raise is reset. `update` still refuses an unsigned later version and names `review` | same |
| AC-10a | S3 | After a pull changes an added bundle in this project, the brief has the fixed line of §4.6 item 2; after `review` and yes it is gone | `cargo test -p delphi-engine host_hooks` |
| AC-11 | S4 | With two authors, the list has only the other's files. An unpulled item is marked, does not move the mark, and is listed again after the pull. A detached `HEAD`, no upstream, a remote with another name, no remote and a rewritten history each give the answer of §4.4. After a rewritten history is pulled and looked at, the next look lists only what is new. A commit that carries the reader's address is counted, and shown by `--all`. `previous` and `all` give the same lists on the tool as on the command, and a look that does not move the mark leaves the previous list as it was | `cargo test -p delphi-engine project_news` |
| AC-12 | S4 | Planted hooks, pagers, filters and helpers never run; nothing is fetched; a file name or author holding control characters or instructions appears only as fenced one-line data | same |
| AC-13 | S4 | The brief has one line of fixed words and numbers, stays under 1,500 characters, and is printed in time when git hangs. A changed bundle comes before news; once it is reviewed, the news line shows | `cargo test -p delphi-engine host_hooks` |
| AC-14 | S5 | After a research run in a new project, in a joined one and in one that already holds an untracked older topic, `git status` shows nothing. With a tracked file of any name in the topic's folder, with a link at `research/`, `research/topics/` or the topic's folder, and with a git that fails or hangs at the first question, the run is refused and no file is written or changed. With an existing `.gitignore` that does not ignore the topic's whole folder, and with a git that fails at the second question, the run is refused and no topic file is written or changed | `cargo test -p delphi-engine research_record` |
| AC-15 | S6 | Two homes with the same `by` and different `machine`: the second claim and the second release are refused, naming the first machine; `--take` works; a renewal from the same machine works. A claim with no `machine` is unreadable and counts as expired, as today. A holder or machine name with control or direction-changing characters is printed without them | `cargo test -p delphi claim_refs` |
| AC-16 | S1 to S5 | End to end, below | `cargo test -p delphi --test shared_project` |

**AC-16, end to end.** Two throwaway homes, A and B, and one bare git remote.

1. A registers a project, adds a spec and an unsigned bundle in a subfolder (one skill over 3 KiB, one goal), commits and pushes.
2. B clones and joins. B's project id is A's. B makes a worktree inside the clone, and it is not held.
3. B adds the bundle with the command `join` printed. B's host tools list and open the skill, and `get_agent` for `strategist` shows the goal.
4. A adds a plan that holds a link, changes the skill, runs a research topic, and pushes. The topic is not in the push. B fetches: `project_news` lists A's plan and skill as not pulled yet.
5. B pulls. `project_news` lists them again, now as pulled. The brief names the changed bundle. The old skill text is still served until B runs `bundle review` and says yes. Then the new text is served.
6. B's `search_project` finds A's plan, and B's library holds none of A's claims.
7. B starts work in the app with no pointer typed. A build for a spec that is approved only in the repository is refused. After B says yes to the card for a small build with no spec, a build uses the joined project's folder. A handoff left by B's coding tool is listed in B's app.

Each slice adds its own part of this test: S1 steps 1, 2 and 7; S2 step 3; S3 the changed skill, the review and the new text in steps 4 and 5; S4 every use of `project_news`; S5 the research topic in step 4, and step 6.

**By hand, before January 4:** one colleague on their own machine follows the new guide from a fresh install to the first `project_news`. Every place they stop or ask is written down and fixed, or listed.

## 7. Slices

In order of use. Each branches from `origin/main` after this spec and the slices it depends on have merged, and is useful without the later ones. Each slice adds its own section to the guide, so the guide never describes something that is not built.

| Slice | What | Files | Depends on |
| :-- | :-- | :-- | :-- |
| S1 | Worktrees not held, join, new projects into the existing workspace, the brief line for joining, the guide's first part | §4.1, §4.6 | `specs/138b` A10-S1 to A10-S4, in 0.7.6 (AC-5b, AC-16 step 7) |
| S2 | Bundle skills and goals in the coding tool, the fingerprint fix | §4.2 | S1, for its part of AC-16 |
| S3 | `bundle review`, its brief line | §4.3, §4.6 | S2: AC-16 step 5 reads the new skill text through it |
| S4 | `project news`, the tool, its brief line (gate-changing) | §4.4, §4.6 | S3: AC-13 tests the order of their brief lines |
| S5 | Raw research kept out of git | §4.5 | S1, for the joined project in AC-14 and its part of AC-16 |
| S6 | The claim holder is `by` and `machine` | §4.7 | none |

## 8. Simpler Alternative Considered

**A guide and no code:** each person runs `project clone` or deletes the marker, reads `git log`, and re-adds the bundle after each pull.

Rejected. `project clone` does not work here (premise 1). Deleting the marker gives every person a different project id and a change to commit by accident. The agents would still not know the team's skills and goals, which is the point of the test.

**Left for later:** short shared research notes (the claims and links of a topic, with no private material), a news view in the app, news from other branches, a teammate's claims in the reader's library, signing for a small team, and one workspace for a whole install. That last one means merging the workspaces people have, whose settings, model access, bundles, memory and conversations may conflict, and choosing bundles for each project. It needs its own spec.

## 9. Options considered (`specs/124` §7)

The question is how a second person gets the project, its news and its bundle on their own machine.

1. **Conventional: a shared server** that holds the project registry, an activity feed and the bundles.
   - **Test:** two homes signed in to one server see the same project and feed.
   - **Why not chosen:** it adds accounts, hosting and an outbound path for a handful of people who already share a git remote. The operator decided that git is enough.
2. **Removes a named constraint ("a project id must first be known to this install"): accept any well-formed marker without asking.**
   - **Test:** a clone is active on first use, with no command.
   - **Why not chosen:** a repository's own file would then activate a project. That breaks R1 of `specs/058` §23.2, and any cloned repository could do it. One question costs seconds.
3. **By a named method, local-first design (each install keeps its own state, and the shared medium only carries files): explicit join, a local read of git history, and explicit acceptance of bundle changes.**
   - **Test:** AC-16, with no network beyond a local bare remote.
   - **Chosen.** It uses what people already do, adds no authority, and every shared thing stays data until its reader accepts it.

## 10. Open decisions (answered by the operator, 2026-12-23: all as recommended)

1. **OD-1: does reading the news in the coding tool count as "looked"?** Recommendation: yes, for items already pulled. `--previous` brings the last list back. Otherwise the brief repeats old news to anyone who never opens a terminal. The cost: an agent may read the list and not mention it.
2. **OD-2: may Delphi go on writing to a research topic that git already tracks?** Recommendation: no, as in §4.5 item 3. Such a topic can take in private material later, and the next commit would share it. The cost: a team that commits its topics today must start a new topic to go on, which is the safe way, or stop tracking the old one. Stopping has a price: after the push, the next pull deletes that topic from every teammate's folder, so anyone who wants it copies it first. Older commits still hold it, so this does not take back what was shared.
3. **OD-3: what must be in 0.7.8 for January 4?** Recommendation: S1 to S5 hold the release. The app's part, `specs/138b`-A10, was in this list when the operator answered; on 2026-12-23 they moved it forward to 0.7.6, so it is now a precondition (§4.1 item 10). S1 to S4 are the three things the operator named on 2026-12-23: joining, seeing what teammates added, and the bundle in the coding tool. S5 holds it too, because private research that was pushed once cannot be taken back. S6 goes in if it is ready and does not delay it. Until S6, each person uses their own branch name and does not pass the same `--by` as someone else: a claim's holder is the branch name unless `--by` is given (premise 14).
4. **OD-4: does `status: approved` in the shared repository count for everyone who joined?** In coding tools it does today: `specs_status` says `buildable` from the file alone. The real cost: a teammate who can push can lead a colleague's agent to write code, with that colleague's tokens, for a spec the colleague never read. Only the coding tool's own permissions stand in between. For builds Delphi runs itself it does not count. A build for a spec that is not ratified in that person's own workspace is refused. A build that names no spec asks that person first, on a card, and only for a small build (`crates/delphi-engine/src/engine.rs:3658-3673`, `finalize.rs:22-35`). The merge is checked again (`gates.rs:166-182`). `specs/070` AC-9 asks for the same. Recommendation: accept this for coding-tool sessions in this group. The change is in git with its author, and the news lists it. January 4 needs no new check, only the sentence in the guide and AC-16 step 7. The other choice is that each person approves specs on their own machine for their coding tool too, which needs its own spec.
5. **OD-5: does a new project go into the workspace that is already there, unless the person chooses a separate one?** Answered by the operator on 2026-12-23, after the approval named in the Status line: "yes please". The cost is in §4.1 item 11. This answers the decision; it does not approve the changed text.

## 11. Review

**Cross-family red-team read, 2026-12-23** (task t_0007), of the text at commit `1e22a8d96`. Verdict: changes. The reader had no access to the repository. Its prompt was cut inside §4.5, so it did not see the rest of §4.5, §4.6 onward, the criteria or the slices. The author checked each P0 and P1 finding against the code. The list below is what changed after it.

**Changed:**
- Worktrees of a joined project are no longer held as copies. Second clones and forks have an answer (§4.1 items 1 and 7).
- The workspace a project joins is stated, and is never a new one for each repository (§4.1 item 4).
- `init --yes`, unsafe folder names, and the undo that could delete the marker are covered (§4.1 items 5, 6 and 8).
- Shared research notes are cut. Raw topics stay out of git, tracked ones included (§4.5).
- News reads the shared branch, does not mark unpulled work as seen, and has no 14-day limit (§4.4).
- `bundle review` shows every changed text file, knowledge included (§4.3).
- The git rules are written here instead of cited from `specs/157` (§4.4 item 9).

**Answered without a change:**
- *A fork has no way to a new id.* `project clone` gives one when both copies are on the machine. Alone, a fork can share the id safely, because ids matter only inside one home.
- *Delphi's own build worktrees would be held.* They are inside the Delphi home, where the marker walk does not run.
- *No criteria, slices or simpler alternative.* They were in the part the reader did not see.

**Second cross-family red-team read, 2026-12-23** (task t_0009), of the text at commit `82cebf756`. Verdict: changes. The prompt was cut inside AC-16 step 2. That reader did not see the rest of AC-16 or §7 to §11. The third read did.

**Changed:**
- `bundle review` shows added files whole and runs `add`'s checks first (§4.3).
- The typed yes is no longer called a defence, and what an approved spec and an added bundle reach is said plainly (§5 items 3 to 5, OD-4).
- The worktree rule no longer needs a marker in the root (§4.1 item 1). A refused `register` leaves nothing behind (item 6). Open sessions and the printed command are covered (items 8 and 9).
- Goals are always sent, and `get_skill` follows `list_skills` (§4.2).
- The news mark recovers after a rewritten history, and commits left out are counted (§4.4).
- The research check covers the topic's own files and refuses when git cannot answer (§4.5).

**Answered without a new mechanism:**
- *A NUL byte or a link hides a skill from review.* `bundle add` already refuses both (premise 24). A test now holds it.
- *`register`'s undo can delete a marker that was there.* Today it removes only one it wrote (premise 19). The rule is stated for joining, and tested for both.
- *A running tool server should reload after a join.* It asks for a new session instead.

**Third cross-family red-team read, 2026-12-23** (task t_0010), of the text at commit `a0cf2cf86`. Verdict: changes. The reader was given §3 and §4.5 to §11, and saw all of them. It had no access to the repository. Between them, the three outside reads have now covered every section, but at different revisions: §4.1 to §4.4 were not read again after the second read. **The corrections made after this third read have not been read again. §4.1 item 11, AC-5c and the new restart sentence in item 8 came later still; the fourth read covered them.**

**Changed:**
- What an approved spec in the shared repository reaches is corrected against the code. An earlier version of this spec said that Delphi's own builds had no check; they do (premise 22, §5 items 1 and 3, OD-4, AC-16 step 7).
- The order of the research check is written out, covers links and the topic's whole folder, and agrees with AC-14 (§4.5).
- The price of `git rm -r --cached` is stated, and a new topic is offered first (§4.5 item 3, OD-2).
- S5 holds the release (OD-3). The slices state what they depend on, and each brings its own part of the guide (§7).
- `previous` and `all` are on the tool too (§4.4), and the tests cover a second project, a claim with no machine and unsafe characters (§6).

**Answered without a new mechanism:**
- *A spec approved in the repository starts Delphi's own builds.* It does not (premise 22).
- *Escape and direction-changing characters can hide a line in a bundle.* `bundle add` already refuses them, and `review` runs the same checks (premise 24). A test now holds it.
- *Separate branch names do not prevent a claim collision.* They do, unless two people pass the same `--by` (premise 14).

**Fourth cross-family red-team read, 2026-12-23** (task t_0012), of an extract at commit `0add6183c`: §4.1 with item 11, AC-5c and the decisions. Verdict: changes. The reader had no access to the repository. The author checked its findings against the code. **The corrections made after this read have not been read again.**

**Changed:**
- What counts as a new project no longer takes in second clones, damaged markers or other folders that must be refused, and a seat is refused (§4.1 items 6 and 11, premise 28).
- The printed text names a workspace only once it is known, says that no command moves a project later, names bundle rules and skills, and is right about which way a private project is private (§4.1 item 11, premise 29).
- `default` is made only when the registration is written.
- Items 8 and 10 no longer disagree: the app's part ships first, in 0.7.6 (§4.1 item 10, OD-3, §7).
- AC-5c covers the pick, a declined `init`, an unknown workspace name, the refused folders, the order of the printed text, and `delphi init`.

**Answered without a change:**
- *Every shared thing should be on the screen.* §4.1 item 11 and the guide list them; the printed text stays at three sentences.
- *New projects should obey the folder limits of `specs/058` §23.2 R9.* `project register` has no such limits today, and this spec does not add them.
- *An unknown workspace name may be made on the way.* It is refused today (premise 28).
