---
id: rewrite-app-settings
title: "Settings and ratification in the app"
author: architect
timestamp: 2026-12-22T21:00:00Z
source_type: internal_generated
confidence: low
status: draft
source_mission: 2026-12-22-spec-rewrite
tags: [spec-rewrite, app]
---

# Settings and ratification in the app

Delphi is configured by one file per workspace, `config.toml`, and by a set of governed files such as the charter, the heuristics and the agent manifests. The Settings screen of the desktop app lets the operator see that configuration and change all of it in place, except a short list of guarded kinds of setting (SET-36). This chapter says which keys the app may read and change, how a change is previewed and applied, what the daemon may send to the window, and how the write stays whole through an error, a crash or a power loss.

The parts fit together like this. The app asks the daemon for a **preview** of a change. The daemon computes it, writes nothing, and returns the diff. The operator reads the diff and clicks Apply. The daemon checks that nothing moved, then writes the change through the **one writer**, the single code path that may change `config.toml`. Every value the app shows comes from a read that cuts each value down before it leaves the daemon.

Terms used throughout:

- **Ratified key**: a key the daemon trusts only from a separate, pinned copy of the configuration (the **ratified copy**), whose hash is held in `ratified.lock`. An edit to the live file has no effect until it is ratified.
- **Live key**: any other key of `config.toml`. It is read from the file and never ratified.
- **Governed file**: a file whose content is pinned in `ratified.lock`, such as `GOVERNANCE.md`, a skill or an agent manifest.
- **Red**: the class of change that widens what agents can reach. It gets a stronger display, not an extra step.
- **Projection**: the cut-down form of a value that the daemon is allowed to send.
- **Inventory**: the one table in code that lists every key, its class and its edit rule.
- **Writer locks**: the two registry locks and then the ratify scope lock, always taken in that order.
- **Fence**: the state in which every app write is refused with `ratify_busy` because an earlier change is still being settled.

Rules marked *(approved, not built)* are approved, but the code read for this chapter does not have them yet.

## 1. Who may change settings from the app

**SET-1. Changes need the `ratify` grant.** Its two methods are `app.ratify_preview` and `app.ratify_apply`. The grant is given only by `delphi app grant <name> ratify` at a terminal: never at pairing (by terminal or by code), never by an upgrade, never by default. [138b/19.9#1, 138b/19.9#2, 138b/20.8#4]

**SET-2. `delphi doctor` warns about an exposed key.** It warns when a host carrier on the machine cannot deny an agent `<home>/app/**`, because that is where the app's key lives. [138b/19.9#2]

**SET-3. Only the operator's own user on this machine.** A `ratify` method that arrives from a connection not on this machine as the operator's own OS user is refused. The same check applies to `app.pending_ratify` and `app.pending_discard` of a staged change (an `sp-` id), where the refusal carries `reason: "ratify_not_local"`. [138b/19.16#4, 138b/20.7#7]

**SET-4. Every act is recorded.** An app ratification, a grant and the removal of a grant are each written to the daemon's audit log. [138b/19.16#4]

**SET-5. The operator's `deny` hooks run first.** They run before `app.ratify_apply`, as they do before `/ratify`. [138b/19.16#4]

**SET-6. These are confirmations, not boundaries.** The grant, the preview, the hash and the Red display confirm what the operator means. They do not defend against a process with the operator's reach, which can read and edit `config.toml` itself. The operator can already change a live key by editing the file, with no ratification at all. The reads exist so that the operator sees the values. [138b/20.8#5, 138b/20.8#19]

**SET-7. The boundary is the broker's.** No Delphi tool, bridge method or token reaches `app.config_get`, `app.quota_get` or any `app.ratify_*` method. [138b/20.8#6]

**SET-8. What stays at a terminal.** Pairing, grants and gate-path merges stay at a terminal. So does every kind of setting that SET-36 keeps out of the app, such as entering a secret (SET-37). Files under `specs/` are not editable in the app, because they follow the spec flow. [138b/19.9#7]

**SET-9. There is no second way to write `config.toml`.** The separate `settings` grant is not built. As specified, it writes only the overrides store `local/settings.toml`: `reduce_motion`, and `pace` only toward `frugal`. It has no `config.toml` route, and no `config.toml` key moves into the overrides store. A move that widens goes through `ratify`, as a Red change: the `settings` grant never carries a widening change of `pace` or solo mode, nor any change of a role's tier. Reason: `settings` is given at terminal pairing without a question, so a key paired for the cautious moves would otherwise gain the widening ones silently. With `ratify`, `pace` and solo mode can be changed in both directions from the app, and a role's tier can be changed too, as a Red change *(decided, not built)*. Two write paths for one file would double the tests; letting plain live keys go through `settings` was considered and answered "not now". [138b/19.9#5, 138b/20#16, 138b/20.5#25, 138b/20.5#160, 138b/20.11#6, 138b/20.12#5, review:g7-d07]

**SET-10. What Settings does not cover.** These are outside this part of the app: the operator's own file `$DELPHI_HOME/operator/config.toml` (`logging.*`), which no agent reads or changes; `context/sources/trusted.toml` and `operator/trusted-sources.toml`; environment variables; running `delphi doctor` from the app; and refreshing a quota meter from the app. [138b/20#18, 138b/20#19, 138b/20#20, 138b/20#21, 138b/20#22, 138b/20#23]

## 2. Previewing and applying a change

**SET-11. Every edit is made in place.** Each row of Settings that has a `setting` or `file` preview is editable. The operator changes the value, sees the daemon's diff and the lines "What changes if you apply this", and clicks Apply. [138b/19.9#5]

**SET-12. The preview.** `app.ratify_preview {kind, target, proposed}` takes one of three kinds:

| `kind` | Target |
| :-- | :-- |
| `setting` | a key of `config.toml`; also `pace`, solo mode or a role's tier *(decided, not built)* |
| `file` | an in-place edit of a governed file: `GOVERNANCE.md`, `REVIEW.md`, `SPEC.md`, the heuristics, or an agent, skill or theme manifest |
| `rewind` | a mission, back to an event *(approved, not built)* |

The daemon computes the change and returns the whole diff, the lines "What changes if you apply this", whether the change is Red, a `preview_id` and a hash. [138b/19.9#3]

**SET-13. A preview writes nothing, lasts ten minutes and is used once.** A second `app.ratify_apply` with the same `preview_id` is refused. [138b/19.9#3, 138b/19.16#4, 138b/20.5#27]

**SET-14. What the hash binds.** It binds the home, the workspace, the method, the kind, the target, the base, the state after the change and the `preview_id`. The base is the `ratified.lock` hash for settings and files, with the live bytes of `config.toml` included for a setting, and the mission's last event for a rewind. [138b/19.9#3, 138b/20.5#31]

**SET-15. The apply.** `app.ratify_apply {preview_id, hash}` recomputes the base. If anything moved, it is refused `ratify_stale` and the app shows the new preview. Otherwise the change goes through the console's own engine path (`/ratify`, `settings.set`, `mission.rewind`), recorded with `by: "app:<key name>"`, and through the app's normal dispatch and nonce. [138b/19.9#4]

**SET-16. The app sends nothing else.** It sends only `{kind, target, proposed}` and `{preview_id, hash}`. It does not judge Red itself: it shows the daemon's flag, and offers Apply only when the daemon's `apply` is true. [138b/20.16#26]

**SET-17. A setting is one plain value.** A target that is a whole table, or a value that is or holds a table, is refused `ratify_unsupported`. That refusal ends for settings in table form, such as `[[endpoints]]` or `[[hooks.*]]`, once the app can change them as a Red change that shows every changed key *(decided, not built)*. The write keeps the file's own layout and comments (`toml_edit`). [138b/20.1#7, 138b/20.1#9, 138b/20.1#10, 138b/20.1#13, 138b/20.9#28, review:g7-d07]

**SET-18. A change that would not load has no Apply.** The preview also says whether the change takes effect now or at the next daemon start. A key that is read only at start says so; no key is made to reload just for this. [138b/20.5#159, 138b/20.13#2]

**SET-19. An unratified edit blocks every apply.** An apply is refused `ratify_pending` while the ratified blocks hold an edit nobody has ratified. A `[validator]` block held by migration (SET-76) does not count as such an edit. [138b/20.5#89]

**SET-20. A preview belongs to its workspace.** An apply that arrives after the asking connection has switched workspace is refused `ratify_stale`. The app drops its rows and previews on a switch. [138b/20.5#158]

**SET-21. A `/retro` batch is applied whole or not at all.** [138b/19.16#4]

**SET-22. The words a reply can carry.** Every refusal is a code, plus at most the projected key path and a line number (SET-52).

| Word | Meaning |
| :-- | :-- |
| `ratify_refused` | the change is not allowed here |
| `ratify_unsupported` | this key, value or transition cannot be changed from the app |
| `ratify_terminal` | set at a terminal; the reply gives the line that sets it |
| `ratify_stale` | something moved since the preview |
| `ratify_busy` | an earlier change, or a relink, is not settled; the reply names the journal |
| `ratify_pending` | the ratified blocks hold an edit nobody ratified |
| `ratify_commit_failed` | the commit failed, and the files are as they were before |
| `ratify_rollback_failed` | the commit failed and the restore failed too |
| `ratify_not_local` | the call did not come from this machine as the operator's user |
| `ratify_core_repo` | a staged change in Delphi's own repository (SET-114) |
| `config_invalid` | the configuration does not load |
| `ratify_indeterminate` | **not a refusal**: the change may or may not be in effect, and Delphi is settling it |

[138b/20.2#41, 138b/20.5#20, 138b/20.5#21, 138b/20.5#30, 138b/20.5#38, 138b/20.5#39, 138b/20.5#61, 138b/20.7#7, 138b/20.7#9]

## 3. Red changes

**SET-23. Red is a closed list in code, `RED_TARGETS`.** It covers the charter-class files (`GOVERNANCE.md`, `REVIEW.md`, `SPEC.md`, the heuristics) and every key or file that widens what agents can reach:

- the daemon's environment and `PATH`;
- `[harness.*]` `path`, `env_allow` and native sandbox keys;
- endpoints and any `base_url`;
- hooks;
- the relay's allowlists and its step-up setting, `[relay] step_up` (the app itself may not change `step_up`: SET-36);
- `[seats]` caps;
- the write scopes and tools of an agent or skill manifest;
- every file of a skill, its scripts included.

A governed file that the list does not name is treated as Red. [138b/19.9#6, 138b/19.16#3, 138b/20.6#28, 138b/20.6#31]

**SET-24. Red never shrinks.** Nothing is removed from `RED_TARGETS`. It keeps `harness.*.command`, `permissions` and `permissions.**` as reserved names, with a comment saying that no such key exists today, so that a future key of that name is Red from its first day. Delphi starts a CLI by its name or by `[harness.<cli>] path`. [138b/20.6#26, 138b/20.6#27, 138b/20.6#30, 138b/20.6#31, 138b/20.8#13]

**SET-25. How Red looks.** A Red preview shows the full, unshortened diff and a Red banner, "Widens what agents can reach". Apply has a 500 ms guard after the diff is drawn and no default focus. It is **the same single click** as any other change: no second dialog, no daemon dialog and no extra confirmation of any kind. The diff says plainly what a change does when the key name does not show it: a new search engine changes who sees the operator's queries, and session hooks run commands *(decided, not built)*. [138b/19.9#6, review:g7-d07]

**SET-121. The half-second guard is on every button.** Routine acts have it as well as approvals, so there is one rule. During that time the button is drawn as not ready, so that an early click is not lost without a sign *(the not-ready look: decided, not built)*. The guard is described only as protection against misclicks: it stops a click from landing on the wrong item when the screen moves, and does not prove that a person clicked. [review:g7-d14]

**SET-26. Which settings are Red.** Every ratified key is Red. A live key is Red only for the transitions its edit rule marks Red: widening is Red and narrowing is plain, so an edit that can only lower reach or spend adds no confirmation *(live keys: approved, not built)*. A live key that SET-35 does not name is Red both ways *(decided, not built)*. [138b/20.5#17, 138b/20.8#13, 138b/20.15#6, review:g7-d07]

## 4. Which keys the app may change

### 4.1 Ratified and live keys

**SET-27. The ratified set.** It is the 14 tables in `ACCESS_KEYS`: `endpoints`, `access`, `auth`, `harness`, `connectors`, `exec`, `relay`, `hooks`, `update`, `search`, `library`, `grades`, `daemon` and `bridge`. To these are added the three single keys in `PINNED_KEYS`: `seats.spread`, `routing.max_cost_class` and `forge.ask_family_tools`. The `[validator]` table joins them *(approved, not built)*. Every other key is live. [138b/20.1#2, 138b/20.1#3, 138b/20.1#4, 138b/20.1#5, 138b/20.6#3, 138b/20.6#10, review:g7-f49]

**SET-28. `[library]` stays ratified as a whole.** `private_to_models`, `pages.external`, the handover caps and the token budgets each widen reach or spend. Taking `[library.pages]` out of the set was rejected because it would widen. [138b/20.6#9]

**SET-29. Live keys are edited, not pinned.** They were not added to the ratified set to make them editable, because every terminal edit of a key such as `theme.name` would then wait for `/ratify`. That would narrow the terminal to widen the app. [138b/20.11#3]

### 4.2 The inventory *(approved, not built)*

**SET-30. One table decides.** `settings_class::INVENTORY` holds, for each key, its path pattern, projection, class, `edit` rule and `takes_effect`. It is backed by the parsers. [138b/20.5#10, 138b/20.15#8]

| Class | Meaning |
| :-- | :-- |
| `editable` | the app may preview and apply it |
| `shown` | drawn, never previewed |
| `terminal` | drawn with the one line that sets it |
| `hidden` | removed or ignored |
| `inert` | read by no code |

[138b/20.5#11, 138b/20.5#12, 138b/20.5#13, 138b/20.5#14, 138b/20.5#15, 138b/20.5#16]

**SET-31. The edit rule is the authorization; Red is only confirmation.** An `editable` entry names its allowed values and says, for each transition, whether it is `plain` or `red`. A key of a kind that SET-36 keeps out of the app is refused, and so is every key added later that touches one of those kinds, from its first day. Every other key, and every other key added later, is editable; where its entry names no rule for a transition, that transition is `red` *(decided, not built)*. A path that is not in the table is refused, because the daemon does not know what it does. [138b/20.5#17, 138b/20.5#18, 138b/20.8#14, review:g7-d07]

**SET-32. The daemon enforces it on every call.** Whichever screen or caller sent the preview or the apply, `setting_target` looks the key up and refuses:

- `ratify_terminal`, with the line that sets it, for a `terminal` key and for any transition sent to a terminal;
- `ratify_unsupported` for `shown`, `hidden`, `inert` and unknown paths;
- a secret-named key by giving it no Apply.

The apply checks the transition again against the value it reads under the locks. [138b/20.5#19, 138b/20.5#20, 138b/20.5#21, 138b/20.5#22, 138b/20.5#23, 138b/20.8#15]

**SET-33. Nothing the app could already edit is lost.** Every ratified key the inventory names stays editable and Red, except `relay.step_up` (SET-36). Each key that the earlier rule accepted must be one of: editable with the same effect; reached by a named guarded flow with the same effect (today only the Copilot probe); or listed in `PARITY_EXCEPTIONS` in code, with a reason. That list holds `relay.step_up`, because remote access and its second factor are kept out of the app *(decided, not built)*. A key the earlier rule accepts and this one refuses, with no entry in either place, fails the build. A key the parser never read had no effect, so it is not a capability lost. [138b/20.5#24, 138b/20.5#153, 138b/20.5#154, 138b/20.5#155, 138b/20.5#156, 138b/20.5#157, 138b/20.15#2]

**SET-34. A live-key apply never advances the pin.** The ratified blocks stay byte-identical. [138b/20.5#88]

### 4.3 What each key allows

**SET-35. The edit rule of each key** *(approved, not built)*. The app may edit every key except those in SET-36. This table gives the rule for the keys it names; any other key is Red both ways *(decided, not built)*. "↓" is narrowing and "↑" is widening. "Red" alone means Red both ways. The `private` grant is needed only where a value must be seen: an edit under `ratify` alone shows the old value as `withheld`.

| Key | Values | Edit |
| :-- | :-- | :-- |
| `theme.name` | installed packs | plain |
| `theme.persona` | `off`, `core`, `theme` | plain |
| `privacy.default_mode` | the parser's closed set | plain |
| `privacy.identifiers` | list (personal) | Red |
| `tui.frame_rate_hz`, `tui.hide_bibliographies` | parser's range, bool | plain (`inert` if no code reads them) |
| `events.thinking_retention_days` | parser's range | plain |
| `hitl.approval_timeout_sec`, `away.approval_park_max_sec` | parser's range | plain (an unanswered card is still denied) |
| `agents.interactive`, `agents.fleet` | roles, parser's set | plain (`agents.interactive` goes when the interactive list is removed: decided, not built `[review:g2-d01]`) |
| `agents.enabled` | roles | Red (removing a reviewer lowers review) |
| `models.<family>.<tier>` | `ident` | plain |
| `models.catalog.<id>.*` | typed | Red |
| `routing.assignment` | `static`, `discovered` | plain |
| `routing.pool.order`, `routing.targets.<role>` | `ident` | plain (under `max_cost_class` and the caps) |
| `routing.reserve.<role>` | number | Red (a removed or lowered share is Red too) |
| `routing.single_call_harness`, `_timeout_secs`, `_parallel` | typed | ↓ plain, ↑ Red |
| `routing.emergency_endpoint`, `routing.emergency_model` | a local endpoint, `ident` | Red, only when both are set |
| `budget.council_budget_tokens`, `budget.per_watch_max_wakes_per_day` | number | ↓ plain, ↑ Red |
| `mcp.badge_style`, `badge_mode`, `badge_ascii`, `max_packs_per_task`, `max_packs_per_session`, `command_skills` | typed | plain |
| `mcp.enabled` | bool | Red |
| `mcp.session_hooks` | bool | Red (the diff says that session hooks run commands) |
| `mcp.allow_remote` | bool | `false` plain; `true` refused (`ratify_terminal`) |
| `retrieval.auto`, `start_passages`, `start_chars`, `turn_chars`, `use_boost`, `dispute_penalty`, `confidence_weight`, `eval_every_days` | parser's range | plain |
| `rag.max_pointer_results` | number | plain |
| `rag.exclude_untrusted_by_default` | bool | `true` plain; `false` Red |
| `projects.own_project_boost` | number | plain |
| `projects.research_sharing` | `workspace`, `project` | `project` plain; `workspace` Red |
| `memory.digest_daily` | number | plain |
| `memory.provisional`, `memory.consolidate`, `memory.consolidate_tokens` | typed | Red |
| `quota.routing`, `quota.avoid_above`, `quota.max_age_secs` | typed | plain |
| `learning.capture`, `max_notes`, `triggers`, `retro_min_tasks` | typed | plain (the engine clamps them) |
| `learning.exposure_randomization` | bool | Red, until the setting is removed (decided, not built `[review:g8-d22]`) |
| `history.paste_chars`, `budget_mb`, `retention_days`, `timeline` | typed | plain |
| `history.to_models` | parser's set | Red |
| `history.enabled` | bool | Red |
| `handling.org_domains`, `list_addresses`, `company_wide_recipients`, `internal_remotes` | personal | Red |
| `forge.review_commands`, `forge.tools.<harness>.read` | typed | Red |
| `workspace.isolated` | bool | Red |
| the named Red keys of `[research]` | typed | Red |
| `bridge.copilot.probed` | `probe`, `clear` | Red (section 5) |
| every ratified key except `relay.step_up`, including `[validator]`, `seats.spread`, `routing.max_cost_class`, `forge.ask_family_tools` and `harness.<cli>.quota_source` | as today | Red |
| `exec.env.<VAR>` | `opaque` | Red; write-only: the value is never read back |

[138b/20.5#161, 138b/20.5#162, 138b/20.5#163, 138b/20.5#164, 138b/20.5#165, 138b/20.5#166, 138b/20.5#167, 138b/20.5#168, 138b/20.5#169, 138b/20.5#170, 138b/20.5#171, 138b/20.5#172, 138b/20.5#173, 138b/20.5#174, 138b/20.5#175, 138b/20.5#176, 138b/20.5#177, 138b/20.5#178, 138b/20.5#179, 138b/20.5#180, 138b/20.5#181, 138b/20.5#182, 138b/20.5#183, 138b/20.5#184, 138b/20.5#185, 138b/20.5#186, 138b/20.5#187, 138b/20.5#188, 138b/20.5#189, 138b/20.5#190, 138b/20.5#191, 138b/20.5#192, 138b/20.5#193, 138b/20.5#194, 138b/20.5#195, 138b/20.5#196, 138b/20.5#197, 138b/20.5#198, 138b/20.5#199, 138b/20.5#200, 138b/20.5#201, 138b/20.5#202, 138b/20.5#203, 138b/20.9#31, 138b/20.13#7, 138b/20.2#46, review:g7-d07, review:g7-f49]

Reasons for some of these: `theme.name` is display only. `privacy.default_mode` is the session's default mode and widens no reach, trust or cap. `routing.assignment` always stays under `max_cost_class` and the caps. Turning `routing.single_call_harness` on lets a harness CLI serve a single call, so only that direction is Red. [138b/20.3#4, 138b/20.3#5, 138b/20.3#6, 138b/20.3#7]

**SET-36. The keys the app may not edit** *(approved, not built)*.

| Class | Keys |
| :-- | :-- |
| `terminal` | any secret value; remote access and its second factor: `mcp.allow_remote = true`, `[federation]` and `relay.step_up`; untrusted folders: `workspace.untrusted_paths` |
| `shown` | the dollar budget: `budget.mission_budget_usd`, and `budget.council_budget_usd` |
| `hidden` | a removed or ignored key |
| `inert` | `routing.enable_dynamic_scaling`, `routing.cross_provider_builder_critic`, and any other key the inventory test finds read by nothing |

The app blocks by kind of setting, not by a list of names: secrets, remote access and its second factor, untrusted folders, and the dollar budget. So a new setting that touches one of these kinds is blocked from the start. Reason: credentials and access from off the machine stay guarded. Every other setting can be changed in the app, among them `workspace.name`, `workspace.projects`, `agents.forbidden`, `budget.on_budget_exhausted`, `rag.engine`, `[[endpoints]]`, `[[hooks.*]]`, `[[handling.path]]`, `[grades]`, `[council]`, `[loop]`, `[forge]`, `[session]`, `[research]`, `[host.models.*]` and `routing.*` *(decided, not built)*. [138b/20.5#204, 138b/20.5#205, 138b/20.5#206, 138b/20.5#207, 138b/20.5#208, 138b/20.15#11, review:g7-d07]

**SET-37. Secrets never pass through the app.** A key whose name, or any part of its path, marks a secret is shown masked and has no Apply. A proposed value that the redactor's credential patterns match also gets no Apply, whatever its key is called *(the check on the value's shape is approved here; the name check is built)*. The reply names the key and says "enter this at the terminal", without repeating the value. A credential reference (`keychain:`, `env:`, `command:`) is a reference, not a secret, and stays editable. [138b/19.9#7, 138b/20.1#12, 138b/20.2#45, 138b/20.2#47]

**SET-38. The emergency endpoint is Red and changed one key at a time.** `routing.emergency_endpoint` and `routing.emergency_model` are Red because they name where the emergency record goes. The app may change one of them when both are set. The parser refuses one without the other, so a one-key preview from nothing has no Apply. Setting or clearing the pair in the app therefore needs one Red change that holds both keys *(decided, not built)*; until then it is done at a terminal. [138b/20.3#8, review:g7-d07]

**SET-39. The dollar budget is shown only.** `budget.mission_budget_usd` is shown until a mission budget counted in tokens exists. A direct preview of it is refused `ratify_terminal`. `budget.council_budget_usd` is of the same kind and is treated the same *(decided, not built)*. [138b/20#2, 138b/20.3#11, 138b/20.12#4, review:g7-d07]

**SET-40. Keys that nothing reads say so.** The rows for `routing.enable_dynamic_scaling` and `routing.cross_provider_builder_critic` read "this daemon does not read this key". Rule `[H-007]` is enforced elsewhere, not by the second key. [138b/20.3#9, 138b/20.3#10]

**SET-41. A settings change does not register or move a project.** No settings write from the app touches `projects.json`, a `.delphi-project` marker or a session's project pin. The key `workspace.projects` can be changed as a Red change like any other key *(decided, not built)*. Registering or relinking a project folder is done with `delphi project register` and `delphi project relink`. A guarded registration from the app would need its own amendment and its own red-team read. [138b/20.5#90, 138b/20.12#6, review:g7-d07]

**SET-42. Named rows for common ratified keys** *(approved, not built)*. Settings offers:

| Row | Tab | Values |
| :-- | :-- | :-- |
| `harness.claude.quota_source` | Connectors & CLIs | `oauth`, `off` |
| `harness.copilot.quota_source` | Connectors & CLIs | `gh`, `off` |
| `bridge.limits.daily_calls`, `bridge.limits.daily_tokens` | Routing & Quotas | a number |
| `bridge.jobs.pages` | Routing & Quotas | `auto`, `manual`, `off` |

The rows are grouped per tab. Until the configuration read is served, no row shows a current value; each says "current value in the preview". [138b/20.16#5, 138b/20.16#7, 138b/20.16#21, 138b/20.16#22, 138b/20.16#23, 138b/20.16#24, 138b/20.16#27]

**SET-43. Connector rows are picked, not typed** *(approved, not built)*. The rows for `connectors.<name>.*` are drawn from the configuration read's connector list, so the operator picks a connector instead of typing its name. Every other ratified key in the inventory also gets a row: `exec.*`, `update.*`, `daemon.*`, `search.*`, `library.*`, `grades.*`, `access.*`, `auth.*` except secrets, `harness.*` and `relay.*`. [138b/20.16#9, 138b/20.16#10]

## 5. Turning on Copilot: the probe *(approved, not built)*

`bridge.copilot.probed` makes Copilot eligible for single calls. It holds the fingerprint of a Copilot program that passed a check. The app runs that check instead of taking a typed fingerprint.

**SET-44. Two values only.** `probe` runs the check and, on a pass, writes the fingerprint. `clear` removes the key, which makes Copilot ineligible. A typed fingerprint is refused `ratify_unsupported`, with a pointer to `probe`. Both values are Red and use the ordinary preview and apply under `ratify`, with no new method and no grant change. [138b/20.5#91, 138b/20.5#147, 138b/20.5#152, 138b/20.5#201, 138b/20.9#151, 138b/20.12#8]

**SET-45. The preview says what it spends.** It reads: "runs the Copilot probe: three calls through the bridge, a few of your plan's requests. On a pass, `[bridge.copilot] probed` is set to this program's fingerprint." [138b/20.5#92]

**SET-46. It is the same probe the CLI runs.** The apply runs the three-call probe of `delphi bridge setup copilot` (`harness_single::probe`, with a limit of 120 s) with the bridge's launch recipe and no lock held. The inputs are resolved as the CLI resolves them:

- the program is the installed Copilot program the bridge launches;
- the model is the first model of an allowed `copilot` harness endpoint;
- the token is `[bridge.copilot] credential`, a reference resolved inside the daemon and placed only in the child's environment, so that no secret is typed in the app.

The one-call Council probe (`capabilities::probe_copilot_l1`) is not used here. The report is saved for the doctor, as the CLI saves it. [138b/20.5#93, 138b/20.5#94, 138b/20.5#95, 138b/20.5#96, 138b/20.5#97, 138b/20.5#98, 138b/20.5#100, 138b/20.12#13]

**SET-47. One verdict.** `ProbeReport::verdict()` gives a fingerprint only when every check passed and a fingerprint was taken. The CLI and the daemon share both the probe and the verdict. [138b/20.5#99]

**SET-48. Pass and fail.** On a pass, the daemon commits the fingerprint through the one writer into a fresh read of the file, and changes only `[bridge.copilot] probed`. On a fail it writes nothing. A probe with no credential reference, or with one that names no readable token, fails with `probe_no_token` before any call is made. [138b/20.5#101, 138b/20.5#102, 138b/20.5#103]

**SET-49. What the operator is told.** The apply replies at once with `{accepted: <id>, state: "probing"}`. It never says `applied`, because that word is sent only after a commit point. The outcome arrives as one notice:

| Notice | Meaning |
| :-- | :-- |
| `probe.applied` | the fingerprint is written |
| `probe.failed {reason}` | nothing written; `reason` is a probe check's code, `probe_no_token` or `ratify_pending` |
| `probe.superseded` | something newer wrote to the same setting |
| `probe.inputs_changed` | the credential or the program changed |

The row's `in_effect` changes on the next read. [138b/20.5#104, 138b/20.5#105, 138b/20.5#106, 138b/20.5#107, 138b/20.5#108, 138b/20.5#144]

**SET-50. Unratified edits stop a probe.** If one is present at acceptance, the probe is refused `ratify_pending` before any call. If one arrives during the probe, the notice is `probe.failed {reason: "ratify_pending"}`, nothing is written, and it says "ratify the pending change, then probe again". [138b/20.5#145, 138b/20.5#146]

**SET-51. A probe commits only if nothing newer touched it.** At acceptance the daemon keeps a ticket in memory, never sent: a ticket number, the probe generation, the bytes of `[bridge.copilot]` `credential` and `probed`, the resolved program with its fingerprint, and the model. At commit, under the locks and against a fresh read, the fingerprint is written only when all of these hold:

- the ticket is still current, and the generation read from disk equals the ticket's;
- `config.toml` is the file the last tracked write left, by its recorded identity;
- `credential` and `probed` are byte-equal to what was kept;
- the installed program's fingerprint equals the probe's.

Otherwise nothing is written and the notice says why. A second probe supersedes the first, because the latest click wins. A tracked edit to an unrelated key does not stop the commit. A `probe.generation` that can't be read or parsed gives `probe.superseded` and a doctor problem. [138b/20.5#109, 138b/20.5#110, 138b/20.5#111, 138b/20.5#112, 138b/20.5#113, 138b/20.5#114, 138b/20.5#139, 138b/20.5#140, 138b/20.5#141, 138b/20.5#142, 138b/20.5#143, 138b/20.5#144, 138b/20.12#11, 138b/20.12#12]

### 5.1 The probe generation

**SET-51a. A counter on disk.** `local/probe.generation` (mode 0600, never served) holds `{generation, config_identity}`. The identity is the `(device, inode, ctime in nanoseconds, size, BLAKE3)` of the `config.toml` that the last tracked write left. A missing file reads as `{0, none}`. Because the counter is on disk and every writer advances it, it works across processes, unlike a ticket in memory. [138b/20.5#115, 138b/20.5#134]

**SET-51b. The baseline at acceptance.** Under the writer locks, before the ticket is made, the daemon:

1. reads the counter. If the identity is `none`, there is nothing to reconcile. If it differs from the current file, an untracked write happened before this probe, so the counter advances by one. That supersedes older tickets, not this one;
2. advances the counter for this acceptance;
3. records the counter and the current file's identity durably (temporary file, fsync, rename, fsync of `local/`);
4. keeps the recorded generation in the ticket.

If step 3 fails, the probe is refused `probe_generation_unwritable` before any call, and a doctor problem is raised. So a probe starts from the file as it is, and only a later write can supersede it. [138b/20.5#116, 138b/20.5#117, 138b/20.5#118, 138b/20.5#119, 138b/20.5#120, 138b/20.5#121, 138b/20.5#122, 138b/20.5#123]

**SET-51c. Every tracked write keeps the counter.** `registry_lock::write_config` is the only code that changes the counter, apart from the case in SET-51d. Under the locks, in order, it: compares the file with the recorded identity and advances the counter if they differ; advances it if its own write is one of the cases below; writes the configuration; records the new identity. The cases are accepting an app probe, an app `clear`, a CLI `delphi bridge setup copilot`, and any other write to `[bridge.copilot]` `probed` or `credential`. The counter advances before the configuration write, durably, and even when the value written equals the one already there. So a crash in between can only supersede a probe, never let a stale one commit. [138b/20.5#124, 138b/20.5#125, 138b/20.5#126, 138b/20.5#127, 138b/20.5#128, 138b/20.5#129, 138b/20.5#130, 138b/20.5#131, 138b/20.5#132, 138b/20.5#133, 138b/20.5#134]

**SET-51d. The operation says what it is.** The locked update path takes an intent: `copilot` for the cases above, and `other` for everything else. A `copilot` operation advances the counter durably even when its text equals the file's and the write is skipped. An `other` operation that changes nothing leaves the counter, the identity and any ticket alone. [138b/20.5#135, 138b/20.5#136, 138b/20.5#137]

**SET-51e. Untracked writers are caught by identity.** An older binary or an editor that changes the file, even to identical bytes, changes its identity and is caught at the next check. One that changes nothing on disk leaves no trace and can't be detected. Every writer of `config.toml` must go through `registry_lock::write_config`; one that can't, and every older binary, is covered by the identity check, and no version check is relied on. The probe does not merge without the test of an older CLI. [138b/20.5#138, 138b/20.5#148, 138b/20.5#149, 138b/20.5#150, 138b/20.5#151]

## 6. What the daemon may send to the app *(approved, not built)*

**SET-52. One policy for every byte.** The daemon applies the projections below before a reply leaves for the bridge; nothing in the app removes anything. The policy covers the configuration rows, `app.quota_get`, and every part of a `setting` preview or apply: targets, diffs, summaries, errors, warnings, notices and receipts.

- **Target.** The key path, with operator-named parts as ordinals (SET-57).
- **Diff.** One line per changed key: the key path, then the old and new values, each projected. A withheld old value reads `withheld`; an opaque value reads `set`, `not set` or `changed`. Unchanged lines appear only as "N other lines unchanged". A change that touches another key as a side effect lists that key too. This is the whole diff: every changed key appears and none is collapsed.
- **Summary.** Built from the same projected lines.
- **Errors.** A code, plus at most the projected key path and the line number. The parser's message is never sent, not even masked or shortened; it goes only to the daemon's local log.
- **Warnings and notices.** Fixed templates in code, filled only with codes, projected key paths and counts. Free text from a parser, a file or a subprocess is not sent.
- **Receipt.** `app.ratify_apply` returns `{applied, red, reply_hash, warnings}`. The raw `ratified.lock` pin is not sent.

[138b/20.2#34, 138b/20.2#35, 138b/20.2#36, 138b/20.2#37, 138b/20.2#38, 138b/20.2#39, 138b/20.2#40, 138b/20.2#41, 138b/20.2#42, 138b/20.2#43, 138b/20.8#7, 138b/20.8#9, 138b/20.12#7]

**SET-53. The typed value is never sent back.** The app draws its own field's contents beside the daemon's projection, labelled "you typed". The daemon's lines are the only authority for what will change. [138b/20.2#39]

**SET-54. Projections are an allowlist.** Every inventory entry names one projection; an entry without one is `opaque`. The redactor still runs last, over every string a projection returns.

| Projection | What is sent |
| :-- | :-- |
| `bool`, `number` | the value |
| `enum` | the value when it is in the closed set in code; otherwise `invalid`, with none of its bytes |
| `ident` (model ids, role, family and harness names) | the value when it is 1 to 128 characters of `[A-Za-z0-9._:/@-]` and the redactor leaves it unchanged; otherwise `set` |
| `url` | scheme, host and port; a path, query, fragment or user-info becomes `…` |
| `credential_ref` | the scheme only, cut before any masking. With `private`, the variable name of an `env:` reference is added. A `command:` argument is never shown |
| `personal` | `withheld` and an item count under `read`. With `private`, the items after the redactor; an item the redactor changes reads `masked` |
| `count` | the number of entries |
| `opaque` | `set` or `not set`, under every grant |

[138b/20.2#14, 138b/20.2#15, 138b/20.2#16, 138b/20.2#17, 138b/20.2#18, 138b/20.2#19, 138b/20.2#20, 138b/20.2#21, 138b/20.2#22, 138b/20.2#28, 138b/20.8#8, 138b/20.13#3]

**SET-55. What is opaque.** Every secret-named key; every `exec.env.<VAR>` value and every `daemon` environment value; every `endpoints[].headers.<name>` and `auth.<name>.authorization_params.<k>` value; every free-text string the inventory does not type; and every unknown key. [138b/20.2#23, 138b/20.2#24, 138b/20.2#25, 138b/20.2#26, 138b/20.2#27]

**SET-56. Hashes can't be used to guess a value.** The preview's binding hash and `reply_hash` are keyed with a key the daemon draws at start (BLAKE3 keyed mode), so neither can be tested against a guess. Two files that differ only in an opaque value give the same `reply_hash`. [138b/20.2#44, 138b/20.8#10]

**SET-57. The operator's own names are personal.** The parts of a key path that the operator chose appear as an ordinal, such as `connector 1`, unless the key holds `private`. They are `connectors.<name>`, `auth.<name>`, `endpoints[].name`, `exec.env.<VAR>`, `headers.<name>`, `authorization_params.<k>`, `models.catalog.<id>` and `host.models.<host>`. A part taken from a closed set in code (`harness.<cli>`, `search.<engine>`, `models.<family>`) is shown as it is. Personal values also include `handling.company_wide_recipients`, every field of `[[handling.path]]` (`kind`, `under`, `traits`), a connector's `account` and `identity`, and any path form of `workspace.isolated`. [138b/20.2#29, 138b/20.2#30, 138b/20.2#31, 138b/20.2#32, 138b/20.8#17, 138b/20.16#9]

**SET-58. The app checks that the daemon projects.** The daemon lists the feature `ratify_preview.projected` in `app.hello`. A daemon that lists it promises SET-52 for every `setting` preview and apply. Without it the app sends no `setting` preview from any field, and shows a notice of the same size: "This daemon must be updated to change settings from the app: `delphi update`, then restart it". The bridge refuses such a call on its own, before sending anything, so the window can't get around it. A `file` preview is not affected: it diffs a governed file, not `config.toml`, and fencing it would take away something that works on today's daemons. The default update path keeps the app and the daemon level, so this adds no step. [138b/20.2#48, 138b/20.2#49, 138b/20.2#50, 138b/20.2#51, 138b/20.12#9, 138b/20.12#10]

**SET-59. Configuration text is drawn inert.** Anyone who can write the file, an agent included, can choose a value in it. So every value, plan label and key name from these reads is drawn as plain text and never becomes a control or a link. [138b/20.8#18]

## 7. Reading the configuration: `app.config_get` *(approved, not built)*

**SET-60. A plain read.** `app.config_get {}` is a method of the `read` grant. It takes no parameter and writes nothing, not even an `app.request` record. It starts no model call, job or process. It reads the calling key's grants again at each call. [138b/20.2#1, 138b/20.2#2, 138b/20.2#3, 138b/20.2#4, 138b/20.2#33, 138b/20.8#3]

**SET-61. Why it is under `read`.** `read` already shows the daemon's state, and the personal values are held back by `private`. A new grant would add a step and no protection. If the whole read were under `private`, a key without that grant would see no setting at all. Pairing by code offers `private` as terminal pairing does, but the operator may decline it, and where the sandbox is off it is not offered *(decided, not built)*. [138b/20.11#4, 138b/20.11#5, review:g7-d04]

**SET-62. Where it is listed.** Both new reads are added to `app_keys.rs`, to `app_grants.toml` (a gate path, so the change merges at the operator's terminal), and to the bridge's method table and read words. A new window command for them is listed in `egress::APP_COMMANDS`; a change to `app/src-tauri/capabilities/**` is a gate path too. [138b/20.2#5, 138b/20.4#2, 138b/20.10#2, 138b/20.10#21]

**SET-63. What it returns.** One row per inventory entry, plus the set entries of each list of tables:

| Field | Meaning |
| :-- | :-- |
| `key`, `section` | the dotted key, with ordinals for operator-named parts, and its section |
| `value`, `in_effect`, `default` | each projected the same way |
| `held_by` | present when the effective value differs from the file's: `ratify`, `migration`, `latch` or `promote` |
| `pending` | whether the projected file value differs from the projected ratified value |
| `class`, `edit`, `takes_effect` | from the inventory |

`in_effect` is the value the engine is actually using, from the merged policy the daemon loaded. It is never the ratified copy's text alone. [138b/20.2#6, 138b/20.2#7, 138b/20.2#8, 138b/20.2#9, 138b/20.2#10, 138b/20.2#11, 138b/20.13#2]

**SET-64. What the reply says about the whole file.** `ratified_pending` is one boolean: the ratified blocks hold an unratified edit. `reply_hash` is a hash of the projected reply only. A change that lies entirely beneath a projection changes neither the hash nor any `pending`; `ratified_pending` is the only signal of it. [138b/20.2#10, 138b/20.2#12, 138b/20.9#6]

**SET-65. Unknown keys.** A set key that is not in the inventory goes under `unknown`: a count with `read`, the names with `private`, never the values. [138b/20.2#13]

**SET-66. Never the raw file.** The raw file would send secrets and personal values, comments included, across the bridge. The TOML view of the `config.toml` tab is built by the app from the projected rows, is labelled "masked view, not the file" and has no comments. [138b/20.2#52, 138b/20.11#7, 138b/20.16#8]

## 8. Quota meters in the app: `app.quota_get` *(approved, not built)*

How the meters are filled is in "Quota meters and session spend". This section covers only what the app reads.

**SET-67. What it returns.** `app.quota_get {}`, under `read`, returns:

- each carrier's last meter from `local/quota.json`: the carrier, its windows (name, scope, used fraction or `unknown`, `resets_at`, `reached`), `read_at`, its age, and `stale` when it is older than `[quota] max_age_secs`;
- the source: `oauth`, `gh`, `agy usage`, `codex app-server` or `from last run`;
- the plan label, which is vendor text: drawn inert, never branched on, and sent as `ident` or `set`;
- each CLI's `quota_source` from the ratified copy, where it takes effect, with the file's value and `pending`;
- `[quota] routing`, `avoid_above` and `max_age_secs`, in effect;
- the use of each `[bridge.limits]` cap, from `bridge/ledger.jsonl`, as counts only: calls and tokens for the day, and for the window with the window's end when the ledger can give them.

[138b/20.4#1, 138b/20.4#2, 138b/20.4#3, 138b/20.4#4, 138b/20.4#5, 138b/20.4#6, 138b/20.4#7, 138b/20.4#8, 138b/20.4#9, 138b/20.4#13]

**SET-68. Unknown is never zero.** A missing or unreadable meter is `unknown`, never empty. When the ledger can't give the window's use without a scan over a size limit, the window fields are `unavailable`, never `0`, and the reply says `window: "unavailable"`. [138b/20.4#9, 138b/20.4#11, 138b/20.13#5, 138b/20.15#9]

**SET-69. It reads only the cache and the ledger.** It never refreshes a meter, starts a process, touches the network or reads a credential store. The daemon's own ten-minute refresh is unchanged. A field outside the meter's defined shape is dropped. [138b/20.4#10, 138b/20.4#12]

**SET-70. `quota_source` is a row in both places.** It appears in the `[harness.<cli>]` group and beside the meters in Routing & Quotas; `claude` takes `oauth` or `off`, and `copilot` takes `gh` or `off`. It is a ratified key, so it is Red. The row says what turning it on does: it reads the CLI's own login token for one request, to one host. [138b/20.4#14, 138b/20.4#15, 138b/20.4#16]

## 9. The Settings screen

The visual language is in "Screens: chat, decisions, councils and work output". The rules here decide what is drawn and where. The new layout is *(approved, not built)*.

**SET-71. Five tabs, in this order.** Connectors & CLIs (Settings opens here), Routing & Quotas, Workspace & Appearance, config.toml, and Terminal-Only & Charter. This text decides the layout. The pinned prototype, `specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html` at blob `48ab5c973a6a1041773e0e891e0dca4a2b10196a`, decides only what the text leaves open. [138b/20.5#2, 138b/20.15#10]

**SET-72. Every visible row is drawn exactly once.**

- The visible rows are every row that is neither `hidden` nor `inert`, every `inert` row whose key is set, and every `hidden` row whose key is set. The last group sits under a folded "Removed keys" line in the config.toml tab.
- Each is drawn once on the whole screen: in the tab the prototype gives it, otherwise in the config.toml tab.
- The config.toml tab follows the section order of `crates/delphi/config.example.toml`.
- Its filter searches every visible row. A hit drawn in another tab shows as a one-line pointer, never as a second row.
- Every tab uses the same row component, so a key looks and acts the same wherever it appears.

[138b/20.5#3, 138b/20.5#4, 138b/20.5#5, 138b/20.5#6, 138b/20.5#8, 138b/20.5#207, 138b/20.5#209]

**SET-73. Terminal-Only & Charter.** It lists each terminal line with a Copy button. Its charter edit is drawn disabled ("not in this build") until the charter's branch path (SET-113) is built. [138b/20.5#7]

**SET-74. An older daemon.** When `app.config_get` or `app.quota_get` is not served (`method_not_found`), the screen keeps what the older read gives: role tiers, the pace, token use, the Council's token ceiling, the proposal count, Appearance and reduce motion. In place of values it shows one line, "this daemon does not serve configuration values yet". It never draws a blank tab and never a zero. [138b/20.5#9]

**SET-75. The words on the screen match what it does.**

- A row shows its projected value. "Set at a terminal" goes wherever an edit exists. The text no longer says that the app "never changes" settings, nor "Access: read-only (narrator scope)".
- The Access fact lists the grants this key really holds, and reads "set by this key's grants (`delphi app grant`)". `[review:g7-c03]`
- The footer reads "◆ keys change here through a Red preview when this key holds `ratify`". Until editing of ordinary settings ships, it also ends with "; other keys are set in config.toml". `[review:g7-f50]`
- The second `max_cost_class ◆` line is removed, because the key has its own row.
- The static Connectors notes name no credential reference and no `quota_source` value. The capability columns stay.
- `Propose Ratified Changes (◆)` opens the preview flow. It is enabled only when the key holds `ratify` and the daemon advertises `ratify_preview.projected`.
- The free-form key field suggests `harness.claude.path`.

[138b/20.3#12, 138b/20.6#29, 138b/20.6#46, 138b/20.16#4, 138b/20.16#6, 138b/20.16#12, 138b/20.16#13, 138b/20.16#14, 138b/20.16#15, 138b/20.16#16, 138b/20.16#25]

## 10. The `[validator]` setting *(approved, not built)*

What the validator does is in "The validator and the confidence ladder". This section covers how its settings become ratified without changing a running workspace.

**SET-76. It is ratified, and lowering it stays live.** `validator` joins `ACCESS_KEYS`. A live value below the ceiling takes effect at once. A live value above the ceiling has no effect until it is ratified, and it is reported: the configuration read gives `held_by: "migration"` or `"ratify"`, and the ratify list shows the difference as a pending item. [138b/20#2, 138b/20.6#10, 138b/20.6#20, 138b/20.6#21, 138b/20.12#3]

**SET-77. One function computes what is in effect**, and every reader uses it:

- `mode`: the lowest of the live value, the ceiling and the latch. Then the PROMOTE file is the final gate: if the result is `ratify` and promotion is not a yes, the mode is `advisory`. Neither adoption nor the snapshot bypasses it;
- `weak_sources`: the narrower of the live value and the ceiling;
- `background`: on only when both say so;
- sources: the ceiling's.

The ceiling is the ratified copy's `[validator]` when it has one, and otherwise the migration snapshot. [138b/20.6#11, 138b/20.6#12, 138b/20.6#13, 138b/20.6#14, 138b/20.6#15, 138b/20.6#16]

**SET-78. The upgrade suspends nothing.** On the first start of a daemon that pins `[validator]`, in a workspace whose ratified copy has none, the daemon writes `local/validator.migration.json` once, created exclusively and daemon-only. It holds `[validator]` exactly as it was in effect: the file's values, or the defaults. Its hash is recorded in `ratified.lock` as `validator_migration`. A workspace on `off` stays `off`, and existing sources, `weak_sources` and background jobs keep working. One `validator.migrated` notice names the values held. The snapshot survives a restart and is read again at every start. [138b/20.6#17, 138b/20.6#18, 138b/20.6#19, 138b/20.6#25]

**SET-79. Adoption is explicit.** `/ratify`, or the app's ratify list under `ratify`, shows the item "adopt [validator]". The daemon never copies the block into the ratified copy by itself, and no other ratified apply carries it. Until adoption, a `[validator]` that equals the snapshot does not count as an unratified edit. On adoption the snapshot and its `ratified.lock` entry are retired. [138b/20.6#22, 138b/20.6#23]

**SET-80. A missing or altered snapshot fails safe.** While its `ratified.lock` entry stands, the ceiling is `off`, `weak_sources` is at its narrowest, there is no background job and there are no sources. `delphi doctor` reports the problem. This is a confirmation, not a defence. [138b/20.6#24]

## 11. The one writer: how a change is committed

A setting change touches three files: `config.toml`, the ratified copy and `ratified.lock`. The one writer makes sure they end up all "before" or all "after", never a mix. It does so with a **journal**, a file that records how to undo the change until the change is safely on disk.

### 11.1 The normal commit

**SET-81. Take the locks, then look.** The apply takes the two registry locks, then the ratify scope lock, in that order. It is refused `ratify_busy`, naming the journal, while `local/relink.journal.json` exists. It then reads the file fresh and checks the binding base and the transition. [138b/20.5#26, 138b/20.5#28, 138b/20.5#29, 138b/20.5#30, 138b/20.5#31, 138b/20.8#16]

**SET-82. Record who asked, before the journal.** Under the locks, before publishing the journal, every apply stores a **binding record**:

- a **bound** commit, made for an `app.request`: `{journal_id, request_id, state: open, files}`, where `files` holds each target's expected "before" and "after" digests;
- an **unbound** commit, with no request: `{journal_id, state: unbound}`.

A journal published without a binding record is refused, and nothing is written. The locks are held without a gap from the binding record to the journal, so no other writer, recovery or remedy runs in between. The records live in `local/ratify.bindings.json` (mode 0600, daemon-only, never served). [138b/20.17.4#3, 138b/20.17.4#8, 138b/20.17.4#10, 138b/20.17.4#11]

**SET-83. Then commit as one unit, with the locks held throughout.**

1. **Publish the journal.** Write `local/ratify.commit.json.tmp` exclusively, mode 0600, with each target's path, its bytes before the change (or "absent") and the BLAKE3 of its bytes after it (or "absent"). Fsync it, rename it to `local/ratify.commit.json` without replacing an existing file (`renameat2(RENAME_NOREPLACE)` on Linux, `renamex_np(RENAME_EXCL)` on macOS), and fsync `local/`. A visible journal is therefore always complete. Nothing else is written until both fsyncs have returned. The daemon never serves this file.
2. **Write the data.** Write `config.toml`, then the ratified copy and `ratified.lock`. Each goes to a temporary file in the same directory, which is fsynced and renamed over the target; then the directory is fsynced.
3. **For a bound commit, store the decision to go forward** (SET-88): in the binding record, then in the journal.
4. **Commit.** Remove the journal, then fsync `local/`. This is the **commit point**. `applied` is sent only after that fsync has returned.

[138b/20.5#32, 138b/20.5#33, 138b/20.5#34, 138b/20.5#35, 138b/20.17#15, 138b/20.17.1#27, 138b/20.17.4#5]

**SET-84. A change that changes nothing.** When every target's "before" and "after" digests are equal, no journal and no binding record is written, and the reply is `applied` directly. [138b/20.17.4#9]

**SET-85. Every other writer honours the journal.** A relink, a `delphi bridge setup` and any other writer refuses or waits while the journal exists, just as an app apply does for a relink's journal. Every writer of `config.toml` and of the ratified copy uses the same lock order. [138b/20.5#87, 138b/20.13#9]

### 11.2 Deciding a direction, once

If a commit is interrupted, several parties may find its journal: the daemon's retry, start-up recovery, or the doctor's remedy. The rules below stop two of them from settling one journal in opposite directions.

**SET-86. The journal's `intent`.** It is an optional field, `rollback` or `forward`. Absent means the commit was going forward and no settlement has been decided. It goes from absent to one value and never changes; a mark that would contradict one already on disk is never written. Whoever settles a journal reads it under the writer locks first, and settles it in that direction only. Any other value makes the journal unreadable (SET-98). [138b/20.17.1#2, 138b/20.17.1#3, 138b/20.17.1#4, 138b/20.17.1#5, 138b/20.17.1#6, 138b/20.17.1#7, 138b/20.17.1#8]

**SET-87. Recording a mark, and visible versus durable.** The mark is written to `local/ratify.commit.json.tmp` (exclusively, mode 0600, with the same `id`, `keys` and `files`), fsynced, renamed over the journal, and `local/` is fsynced. This is the only rename that replaces the journal. The mark counts only when both fsyncs have returned. A mark that is visible but not proved durable is first made durable, by an fsync of the journal and then of `local/`, before any restore or forward cleanup. If either call fails, neither is done. [138b/20.17.1#9, 138b/20.17.1#10, 138b/20.17.1#11, 138b/20.17.1#12, 138b/20.17.1#13, 138b/20.17.1#14, 138b/20.17.1#15]

**SET-88. A bound commit's decision lives in its binding record.** The states run `open` → `forward`, `rollback` or `kept` → `closed`. Before anyone acts on a decision (the first restore, or the forward unlink), it is stored durably in the binding record, then as the journal's mark, under one acquisition of the locks. The stored decision never changes, except that the operator's own choice may replace it with `kept` (SET-103). It counts even when the journal's mark is missing. Outcomes come from this decision and are never inferred from file bytes. [138b/20.17.1#21, 138b/20.17.1#27, 138b/20.17.1#44, 138b/20.17.4#4, 138b/20.17.4#5, 138b/20.17.4#6, 138b/20.17.4#11]

**SET-89. `rollback` is recorded before the first restore**, once any data write has been attempted. This covers every undo. Only an undo where no data write was attempted goes without it, since every target is still "before". Every republication of a journal without a `forward` intent carries `rollback`. [138b/20.17.1#16, 138b/20.17.1#17, 138b/20.17.1#18, 138b/20.17.1#19, 138b/20.17.1#20]

**SET-90. `forward` is recorded before the cleanup.** Recovery, the retry or the remedy may find a journal with no intent whose targets are all "after". They record `forward` before they unlink it. Once `forward` is durable, a failed unlink or a failed fsync of `local/` retries the forward cleanup only, and no party ever restores a file. The phase held is `commit_unsynced`, and every republication in it carries `forward`. [138b/20.17.1#22, 138b/20.17.1#23, 138b/20.17.1#24, 138b/20.17.1#25, 138b/20.17.1#26, 138b/20.17.1#47]

### 11.3 When the commit fails

**SET-91. An error before the commit point.** Under the same locks, the daemon restores each file from the journal (temporary file, fsync, rename, directory fsync; a file that was "absent" is removed). Only then does it remove the journal and fsync `local/`, and only then send the original refusal. [138b/20.5#54, 138b/20.5#55, 138b/20.5#56, 138b/20.5#57]

**SET-92. If the last fsync of that rollback fails**, the files are already "before" and safe, so the refusal stands. The journal's removal is not durable, so app writes are fenced and a doctor problem is raised before the reply. The daemon retries the fsync every 5 s and lifts the fence on success. A journal that reappears after a power loss restores nothing. [138b/20.5#58, 138b/20.9#93, 138b/20.9#94, 138b/20.9#95]

**SET-93. If a restore fails**, the error is never discarded. The journal stays, the reply is `ratify_rollback_failed` with the projected key paths, a doctor problem is raised, and every app write is refused `ratify_busy` until the restore succeeds. [138b/20.5#59, 138b/20.5#60, 138b/20.5#61, 138b/20.5#62, 138b/20.5#63]

**SET-94. If the journal is unlinked but the fsync of `local/` fails**, a power loss could bring the journal back.

- **A bound commit** has already stored `forward`. It retries the forward cleanup only, and never rolls back.
- **An unbound commit** retries the fsync, three times in total. If one succeeds, no journal is visible and every target is "after", the reply is `applied`. Otherwise it publishes the undo record again from memory, durably, **before** restoring any file, rolls back, and replies `ratify_commit_failed`. If the record can't be shown to be durable, the reply is `ratify_indeterminate`.

[138b/20.5#36, 138b/20.5#37, 138b/20.5#38, 138b/20.5#39, 138b/20.17.3#10, 138b/20.17.4#7]

**SET-95. If a mark can't be recorded**, the journal stays visible.

- For `rollback`: nothing is restored, the phase `rollback_unsynced` is raised before the reply, and the reply is `ratify_indeterminate`. It is not a refusal, because recovery may still settle the journal as `applied`, and a refusal would then be contradicted.
- For `forward`: nothing is unlinked and no outcome is sent. The next attempt first makes any visible mark durable, then starts again.

[138b/20.17.1#28, 138b/20.17.1#29, 138b/20.17.1#30, 138b/20.17.1#31]

**SET-96. The indeterminate reply.** It says "the change to <key> may or may not be in effect; Delphi is settling it", and carries only the projected key paths and the `journal_id`. A doctor problem is raised, and every app write is refused `ratify_busy`, naming it, until the outcome is settled. The operator has nothing to do. [138b/20.5#39, 138b/20.5#40, 138b/20.5#41, 138b/20.5#52, 138b/20.17.4#12, 138b/20.17.8#12]

**SET-97. The phases.** The daemon keeps the undo record and one of these phases:

| Phase | Meaning | Held |
| :-- | :-- | :-- |
| `commit_unsynced` | the data is written; the journal's removal is not known to be durable | in memory |
| `rollback_unsynced` | an undo is decided and not yet durably finished: either the files are restored and the unlink is not durable, or the intent could not be recorded and nothing is restored | in memory |
| `keep_current_unsynced` | the operator kept the current files, and the cleanup is not finished | on disk, by `ratify.keep.json` |
| `keep_current_final_unlink` | the journal and the keep record are both unlinked; the last fsync has not returned | in memory only |

Every 5 s the daemon takes the writer locks, reads the state first, and only then acts:

- a visible journal is made durable and settled by the table in SET-99. The outcome is never `applied` while a journal is visible;
- with no journal visible and every target matching the phase ("after" for `commit_unsynced`, "before" for `rollback_unsynced`), it fsyncs `local/`, reads the files once more, and settles;
- in `commit_unsynced` with no journal visible, if the fsync fails again it publishes the record again and continues on the next attempt;
- if any target is "other", nothing is restored and the case goes to the operator (SET-101).

If the daemon exits first, start-up recovery settles it. [138b/20.5#42, 138b/20.5#43, 138b/20.5#44, 138b/20.5#45, 138b/20.5#46, 138b/20.5#47, 138b/20.5#48, 138b/20.5#49, 138b/20.5#50, 138b/20.5#51, 138b/20.5#53, 138b/20.17.1#32, 138b/20.17.1#33, 138b/20.17.1#34]

## 12. Recovery

**SET-98. Clean up, then compare.** At start, before any configuration is served and under the writer locks, the daemon first removes a leftover `ratify.commit.json.tmp` or `ratify.keep.json.tmp` and fsyncs `local/`; a rename that didn't happen published nothing. It handles an existing `ratify.keep.json` next (SET-104), then any journal. A journal that can't be parsed is kept, a doctor problem is raised, and app writes are refused `ratify_busy`. [138b/20.5#64, 138b/20.5#86]

**SET-99. The recovery and retry table.** A target is "before", "after", or "other" when it matches neither. Rows apply from top to bottom, under the writer locks. Only a durable `intent` counts, and for a bound commit the decision in the binding record is that intent.

| What is found | `intent` | Action | Outcome |
| :-- | :-- | :-- | :-- |
| a journal that can't be read, or an unknown `intent` | — | kept; doctor problem; fence | none |
| a binding decision `kept` with no `kept` receipt for the same `journal_id`, with or without a journal | any | an inconsistency: nothing removed, start blocked, a fresh operator choice required | none until settled |
| a `ratify.keep.json` with no `decided` `kept` receipt | any | make it durable, verify it, store the receipt (SET-104); if that fails, nothing is removed and the "other" row still applies | none until a `final` receipt |
| a `decided` `kept` receipt | any | resume the operator's keep against the approved digests (SET-105); never restore | `ratify.resolved {kept}` |
| any target "other" | any | nothing restored, removed or discarded; kept for the operator; start blocked | none until settled |
| any target "before" | `forward` | nothing restored or removed; start blocked; only keep-and-discard is offered | none until settled |
| a journal held by a live retry with a pending rollback decision | none | retry recording `rollback`, then restore, unlink, fsync | `ratify.resolved {not_applied}` |
| every target "after" | none | record `forward`, unlink, fsync `local/` | `ratify.resolved {applied}` |
| every target "after" | `forward` | unlink, fsync `local/` | `ratify.resolved {applied}` |
| every target "after" | `rollback` | restore, unlink, fsync `local/` | `ratify.recovered` |
| each "before" or "after", not all "after" | none | record `rollback`, then restore, unlink, fsync | `ratify.recovered` |
| each "before" or "after", not all "after" | `rollback` | restore, unlink, fsync | `ratify.recovered` |

The journal's identity is checked before any direction applies. A target whose "before" and "after" digests are both X is neutral only when its live digest is X; it then matches either side, and the other targets decide. With any other live digest it is "other". [138b/20.17.1#39, 138b/20.17.1#40, 138b/20.17.1#41, 138b/20.17.1#42, 138b/20.17.1#43, 138b/20.17.1#44, 138b/20.17.1#45, 138b/20.17.1#46, 138b/20.17.1#48, 138b/20.17.1#49, 138b/20.17.1#50, 138b/20.17.1#51, 138b/20.17.1#52, 138b/20.17.1#53, 138b/20.17.1#54, 138b/20.17.1#55, 138b/20.17.1#56, 138b/20.17.1#57, 138b/20.17.1#58, 138b/20.17.1#59, 138b/20.17.1#60, 138b/20.17.1#61, 138b/20.17.1#62]

A restored change is announced with a `ratify.recovered` notice: "the change to <key> was interrupted and not applied". [138b/20.5#86]

**SET-100. A binding record with no journal and no receipt** is reconciled from its decision, never from file bytes:

| State | Files | Outcome |
| :-- | :-- | :-- |
| `open` | not consulted for the outcome | `not_applied`, request `failed`. If the files are not "before", a doctor problem names them as changed by another writer. The start is not blocked |
| `forward` | verify as "after" | `applied`, request `done` |
| `forward` | anything else | for the operator; start blocked. Never `not_applied` |
| `rollback` | verify as "before" | `not_applied`, request `failed` |
| `rollback` | anything else | for the operator; start blocked. Never `applied` |

A crash between storing the binding and publishing the journal leaves an `open` record and untouched files. No request is left `running` by a lost receipt. [138b/20.17.4#8, 138b/20.17.4#18, 138b/20.17.4#19, 138b/20.17.4#20, 138b/20.17.4#21, 138b/20.17.4#22, 138b/20.17.4#23, 138b/20.17.3#31]

### 12.1 When only the operator can settle it: `RatifyJournal`

**SET-101. A terminal remedy.** When a file matches neither side, some other writer committed after the journal's removal became visible but before it was durable. Restoring would overwrite that later change. So the daemon restores nothing, keeps the journal, raises a doctor problem naming the files, and fences app writes until the `delphi doctor --fix` remedy `RatifyJournal` settles it. The remedy runs only at a terminal; the app shows only the doctor problem. [138b/20.5#67, 138b/20.5#85, 138b/20.5#86, 138b/20.12#14]

**SET-102. What it offers.** Under the writer locks it first runs start-up recovery, and offers a choice only for what recovery keeps. It shows each file as "before", "after" or "other", and asks for one choice: keep the current files and discard the journal (the default), or restore "before".

- The choice is bound to a digest of what was shown. The remedy recomputes it under the locks before acting. If it differs, nothing is done, the new states are shown, and it asks again. If the journal is gone, it says "already settled".
- A choice to keep when every target is "before" or "after" is refused, except for the states in SET-103.
- Restoring "before" follows the rollback's order (SET-91). If its last fsync fails, the phase is `rollback_unsynced`.

[138b/20.5#68, 138b/20.5#69, 138b/20.5#70, 138b/20.5#71, 138b/20.5#72, 138b/20.5#73, 138b/20.17.2#2]

**SET-103. Where only keep-and-discard is offered.** These states block the start, and the remedy never offers a restore and never reports `applied` for them:

- a journal marked `forward` whose files are not all "after";
- a `decided` receipt whose files no longer match;
- a `forward` or `rollback` binding record, with no journal and no receipt, whose files do not verify;
- a durable keep whose files no longer match the approved digests: a fresh choice replaces the earlier one.

The choice may replace a decision that is not final. It never replaces a `final` receipt. The `forward` mark in the journal is not rewritten. [138b/20.17.2#19, 138b/20.17.2#20, 138b/20.17.2#21, 138b/20.17.2#22, 138b/20.17.2#24, 138b/20.17.2#25, 138b/20.17.2#26, 138b/20.17.2#27, 138b/20.17.2#28, 138b/20.17.2#29, 138b/20.17.2#30, 138b/20.17.2#45, 138b/20.17.2#49]

**SET-104. The keep record.** The choice is first written to `local/ratify.keep.json` (mode 0600), through a temporary file, fsync, a rename that can't replace, and an fsync of `local/`. It holds the journal's `id` and BLAKE3 and each target's identity as confirmed. If it can't be made durable, the journal stays and nothing changes.

A keep file alone authorizes nothing. Before either marker is removed, the daemon fsyncs the file and `local/`, verifies the journal's identity and every approved target, and stores a `decided` receipt with outcome `kept` and the approved digests. If any of this fails, nothing is removed and the fence stays. Once that receipt exists, it is authoritative: an older keep file's digests are not consulted, and the file is removed only as a marker. [138b/20.5#74, 138b/20.5#75, 138b/20.17.2#13, 138b/20.17.2#14, 138b/20.17.2#15, 138b/20.17.2#16, 138b/20.17.2#17, 138b/20.17.2#18, 138b/20.17.3#3]

**SET-105. The order of every keep-and-discard**, under one acquisition of the writer locks:

1. verify the live files against the approved digests;
2. store the `decided` `kept` receipt, then, for a bound commit, the binding decision `kept`;
3. durably remove the journal and the keep record;
4. verify the files again, and make the receipt `final`;
5. close the bound request as `failed`, durably;
6. move the binding record to `closed`;
7. release the fence.

Keeping never restores a file. If a step fails, nothing is finalized, the earlier records stay, the fence stays and the request stays `running`. After a crash, the keep is resumed from the receipt alone, against the approved digests and never the journal's original pair. The old `forward` or `rollback` decision is never followed: the binding is moved to `kept` before either marker is removed, and if that write or the verification fails, nothing is removed. An unbound commit has no binding, so its keep is keyed by `journal_id` and the receipt alone records it. [138b/20.5#74, 138b/20.5#76, 138b/20.5#77, 138b/20.17.2#23, 138b/20.17.2#31, 138b/20.17.2#32, 138b/20.17.2#33, 138b/20.17.2#34, 138b/20.17.2#35, 138b/20.17.2#36, 138b/20.17.2#37, 138b/20.17.2#38, 138b/20.17.2#39, 138b/20.17.2#40, 138b/20.17.2#41, 138b/20.17.2#42, 138b/20.17.2#43, 138b/20.17.2#44, 138b/20.17.2#47, 138b/20.17.2#48]

**SET-106. The daemon finishes a keep by itself.** Every 5 s, and at start, while `ratify.keep.json` exists, it takes the locks and reads the state first. It never restores a file.

- A journal is visible (only after a power loss brought it back): if its BLAKE3 and every target's identity match the keep record, the journal is unlinked and the retry continues. Otherwise nothing is removed and the remedy asks again.
- No journal is visible: it fsyncs `local/`, unlinks the keep record and fsyncs again. If a target has changed since the choice, the choice already took effect, so the removal is still made durable and nothing is restored.
- The last fsync fails: the phase is `keep_current_final_unlink`, the fence stays, and only that fsync is retried, every 5 s.

App writes stay refused `ratify_busy` while the journal, the keep record or that phase exists. The operator runs nothing again. [138b/20.5#78, 138b/20.5#79, 138b/20.5#80, 138b/20.5#81, 138b/20.5#82, 138b/20.5#83, 138b/20.5#84]

**SET-107. What the remedy says.**

| Result | Words |
| :-- | :-- |
| settled | "kept" |
| recorded, cleanup unfinished | "kept; Delphi is finishing it" |
| the keep record is not durable, or its withdrawal is durable | "not yet durable; nothing was changed" (the remedy can be run again) |
| the journal is gone | "already settled" |
| `KeepMayFinish`: the record was published, its fsync failed, and withdrawing it is not durable either; the journal and the fence stay | "your choice to keep the current files could not be confirmed, nor withdrawn: it may still take effect when Delphi finishes it. Run `delphi doctor` again to see where it stands." |

[138b/20.5#72, 138b/20.5#75, 138b/20.5#78, 138b/20.17.2#8, 138b/20.17.2#9, 138b/20.17.2#10, 138b/20.17.2#11, 138b/20.17.2#12]

**SET-108. It settles every journal itself, whether or not the daemon runs** *(decided, not built)*. Under the writer locks, the remedy settles each journal by the table in SET-99 and never leaves one to a running daemon. The daemon learns of the outcome from the `final` receipt (SET-110b). [138b/20.17.2#3, 138b/20.17.2#4, 138b/20.17.2#5, 138b/20.17.2#6, 138b/20.17.2#7, review:g7-c16]

## 13. One outcome per change

**SET-109. Every journal has an id, and gets one outcome.** `journal_id` is 128 bits from the operating system's random source, as 32 hex characters, never derived from a value of the change. `ratify.resolved` and `ratify.recovered` carry `{outcome, keys, journal_id}`. Each `journal_id` gets exactly one terminal event: `ratify.resolved {applied | not_applied | kept}` or `ratify.recovered`. Settled means verified and durable: no journal is visible, `local/` was fsynced after the last journal operation, and every target matches. The event clears the doctor problem and lifts the fence. [138b/20.5#52, 138b/20.17.3#2, 138b/20.17.3#3, 138b/20.17.3#4, 138b/20.17.3#5, 138b/20.17.3#24]

**SET-110. Receipts: `decided`, then `final`.** `local/ratify.receipts.json` (mode 0600, daemon-only, never served) lists `{journal_id, state, outcome, files, delivery}`. `files` names each target with the hash its decided direction leaves; `delivery` is `pending` or `logged`.

- A settlement by the retry, recovery or the remedy stores a `decided` receipt once the files are settled and before the journal is unlinked. It records a decision, not a result: it can't release a fence, close an audit row or publish an outcome.
- A receipt becomes `final` only after the cleanup is durable and the files are verified under the locks. Only a `final` receipt does those three things.
- An ordinary commit writes no `decided` receipt; its receipt is written `final` once its cleanup is durable and its files are verified.
- A store counts only when durable. A failed store is reported and retried, and the journal is not unlinked until a `decided` store has succeeded. A receipt visible after a failed store is stored again before anything relies on it.
- A `decided` receipt found with no journal is finished: fsync `local/`, verify, make it `final`. If the files don't match, it is the operator's to settle (SET-103).
- A receipt is never derived from matching bytes alone.

[138b/20.17.3#6, 138b/20.17.3#7, 138b/20.17.3#8, 138b/20.17.3#9, 138b/20.17.3#10, 138b/20.17.3#11, 138b/20.17.3#12, 138b/20.17.3#13]

**SET-110a. Pruning receipts.** A receipt may be pruned only when it is `final`, its binding record is `closed` or `unbound`, its delivery is `logged`, and no phase names its `journal_id`. Among those, Delphi keeps the newest 1,000, or those 30 days old or younger, whichever keeps more. [138b/20.17.3#14, 138b/20.17.8#4, 138b/20.17.8#11, review:g7-c16]

**SET-110b. A phase settled by another process.** `delphi doctor --fix` may settle a journal while the daemon holds a phase for it. The daemon then sees no journal and no keep record. It lifts its fence only when a `final` receipt for the same `journal_id` is stored, and emits nothing, because the settling process stored the outcome. Files that match the other side are not enough. [138b/20.17.1#35, 138b/20.17.1#36, 138b/20.17.1#37, 138b/20.17.1#38]

**SET-111. Delivery.** An outcome is stored in the outbox `local/ratify.outcomes.json` (mode 0600, daemon-only, never served; `{journal_id, event, outcome, keys, notice}`) before it is queued for the event log, and only from a `final` receipt. The daemon and `delphi doctor --fix` both write it, durably, under the writer locks. A failed store is reported and retried, never treated as a success.

- The event is appended only if the workspace's log, across every mission, holds no terminal event with that `journal_id`. Once it is in the log, the receipt's `delivery` becomes `logged` and then the outbox entry is removed.
- A stored receipt skips a second decision, not pending delivery: recovery resumes the cleanup, the step to `final` and any outstanding outbox write.
- A recovery that restored the files but could not make the journal's removal durable emits `ratify.recovered`. Its later settlement lifts the fence and emits nothing more.
- A second, different outcome for a `journal_id` that already has a `final` receipt or a logged event is dropped, and a doctor problem is raised ("two outcomes for one app change"). The first stands.

[138b/20.17.3#15, 138b/20.17.3#16, 138b/20.17.3#17, 138b/20.17.3#18, 138b/20.17.3#19, 138b/20.17.3#20, 138b/20.17.3#21, 138b/20.17.3#22, 138b/20.17.3#23, 138b/20.17.3#25, 138b/20.17.3#26, 138b/20.17.3#27, 138b/20.17.3#28, 138b/20.17.3#29]

**SET-111a. The one notice that may be lost.** An unbound commit killed after its cleanup is durable and before its `final` receipt is stored loses that event's notice. Its files are settled and nothing else remains. This never covers a bound commit, whose request is still closed, nor a keep-and-discard, whose receipt is durable before any marker is removed. [138b/20.17.2#46, 138b/20.17.3#30, 138b/20.17.3#31, 138b/20.17.8#9, review:g7-c16]

**SET-112. The audit row and the window tell the truth.** A request whose apply replied `ratify_indeterminate` is recorded `running`, with the daemon's message, and never `done`. When a `final` receipt with its `journal_id` exists, it becomes `done` for `applied`, or `failed` for `not_applied`, `kept` or `recovered`, with the outcome's notice as the message. A `decided` receipt never closes it, and a lost notice does not stop it closing. This works after a restart and in any mission. The binding record becomes `closed` only after the `final` receipt is stored and the request is durably closed. The app shows "Not settled yet: …" with the message while the request is `running`, and "Applied" only for an explicit `applied`. [138b/20.17.4#1, 138b/20.17.4#2, 138b/20.17.4#11, 138b/20.17.4#13, 138b/20.17.4#14, 138b/20.17.4#15, 138b/20.17.4#16, 138b/20.17.4#17, 138b/20.17.8#13]

## 14. Only a committed configuration is ever loaded

**SET-112a. The durable blockers.** Start-up, reload, the credential handover and the admission of the next writer all check the same list, under the writer locks: a journal; a keep record; a `decided` receipt; a binding record that is not `closed` or `unbound`; a held phase. Any of them blocks activation and the next writer until its cleanup is durable, even when the files already match and only the cleanup is left. [138b/20.17.5#1, 138b/20.17.5#2, 138b/20.17.5#3, 138b/20.17.5#4, 138b/20.17.5#5, 138b/20.17.5#6, 138b/20.17.5#7, 138b/20.17.5#8, 138b/20.17.5#9]

**SET-112b. Every reload goes through `reload_committed`.** That covers the config follower (`follow_ratified`), the reloads after a settlement and after an app apply, `app_staged`'s reload, the console's reload method and `reload_config`. No code path calls `boot::reload` directly. It waits for the locks at most 200 ms for the follower and `LOCK_WAIT` for the others. If the configuration is not committed, it loads nothing and the running configuration stays as it was. The follower tries again on its next tick; any other caller is told "not reloaded: an app change is settling". A caller that already holds the locks uses the locked form, which makes the same check. [138b/20.17.5#10, 138b/20.17.5#11, 138b/20.17.5#12, 138b/20.17.5#13, 138b/20.17.5#14, 138b/20.17.5#15, 138b/20.17.5#16, 138b/20.17.5#17, 138b/20.17.5#18, 138b/20.17.5#19, 138b/20.17.5#20, 138b/20.17.8#14]

**SET-112c. One snapshot, from reading to use.** Recovery, the check and the capture of the exact snapshot happen under one acquisition of the writer locks. Everything that uses the policy uses that snapshot and never reopens the files. [138b/20.17.5#41, 138b/20.17.5#42, 138b/20.17.5#43, 138b/20.17.5#44]

**SET-112d. The start gate.** Start-up recovery runs before anything reads the configuration. Until the cleanup is durable, none of this runs: building the effective configuration and the routing and access policy; `[validator]`'s mode and migration snapshot; the credential handover; the launcher's environment and migration selection; the hooks and the command runner; the scheduler's and the watchers' wakes; and serving tools that read policy. [138b/20.17.5#21, 138b/20.17.5#22, 138b/20.17.5#23, 138b/20.17.5#24, 138b/20.17.5#25, 138b/20.17.5#26, 138b/20.17.5#27, 138b/20.17.5#28, 138b/20.17.5#29, 138b/20.17.5#30, 138b/20.17.5#31]

**SET-112e. Waiting or refusing at start.**

- **A state that settles by itself** (a phase, or a journal whose intent could not yet be made durable) is retried every 5 s until one start deadline, no later than the launcher's ready deadline. On expiry, the start returns the recovery diagnostic without starting policy work.
- **A state only the operator can settle** ends the start. It fails closed with the doctor problem, and names `delphi doctor --fix`, which the operator must run anyway. These states are: a target that is "other"; an unreadable journal; a `forward` mismatch; a `decided` receipt or a decided binding record whose files don't verify; a durable keep whose files no longer match; a `kept` binding with no `kept` receipt; and a keep file whose durability or verification fails.

[138b/20.17.5#32, 138b/20.17.5#33, 138b/20.17.5#34, 138b/20.17.5#35, 138b/20.17.5#36, 138b/20.17.5#37, 138b/20.17.5#38, 138b/20.17.5#39, 138b/20.17.5#40, 138b/20.17.8#3, 138b/20.17.8#7, review:g7-c16]

## 15. Governed files, rewinds and staged changes

**SET-113. In Delphi's own repository, a charter edit becomes a branch** *(approved, not built)*. The workspace's repository is Delphi's own when it holds `merge-gates.toml`. There, a `file` change to a path that file lists, or to a charter-class file, is never written in place. Apply writes it to a new local branch `ratify/<preview_id>` in a fresh worktree and commits it with the operator's key name as the reason. The app then shows one command to copy, which pushes the branch and opens its pull request; the daemon does not push. The card says so before Apply. The operator merges the pull request at a terminal, like any gate-path change. `ratified.lock` advances only to what has merged on the base branch or shipped in a signed release, never to that branch. [138b/19.9#10, 138b/19.16#5, review:g7-f51]

**SET-114. An agent's staged change is a separate flow.** A proposal an agent staged is answered through `app.pending_ratify`, never through `app.ratify_apply`. An in-place edit is never turned into a proposal, nor a proposal into an in-place edit.

- Ratifying a staged change (an `sp-` id) needs both `review`, checked by the dispatch, and `ratify`, which the method reads again at the call. No grant gains a method.
- Rejecting one (`app.pending_discard`) needs `review` only. It restores the ratified state, as the console's `ratify.reject` does.
- A held research entry (an `he-` id) still needs `review` only.
- In Delphi's own repository, a staged change is refused `ratify_core_repo` and never put on a branch, until the branch path is settled.

[138b/19.9#9, 138b/20.7#1, 138b/20.7#3, 138b/20.7#4, 138b/20.7#5, 138b/20.7#6, 138b/20.7#8, 138b/20.7#9]

**SET-115. "Rewind to here"** *(approved, not built)*. In History it is a `rewind` preview: the diff is the list of events and tasks that would be undone, and Apply calls `mission.rewind`. [138b/19.9#8]

## 16. The reference files agree with the code *(approved, not built)*

**SET-116. Three places name the ratified set, and a test checks them**: the schema's description, the ◆ marks in `docs/reference/config.md`, and the ratified-table comments in the example file. `[bridge.*]` and every `[library]` key carry ◆. The "Research" heading does not, because only `[search]` is pinned there. `cargo test -p delphi --test docs` fails when any of the three disagrees with `ACCESS_KEYS` or `PINNED_KEYS`. [138b/20.6#3, 138b/20.6#4, 138b/20.6#5, 138b/20.6#6, 138b/20.6#7, 138b/20.6#9]

**SET-117. Keys to add where a file lacks them:**

- `routing.checkpoint_model` (boolean, default `true`) and `routing.checkpoint_wait_sec` (seconds, default 120);
- `harness.subscription_budget_tokens` and `harness.<cli>.idle_secs`;
- `access.role_family.<role>`, `access.primary`, `access.failover` and `access.on_weaker` (`ask`, `finish`, `never`);
- `models.catalog.<id>.reduced` and `.lineage`.

[138b/20.6#32, 138b/20.6#33, 138b/20.6#34, 138b/20.6#35, 138b/20.6#36, 138b/20.6#37]

**SET-118. The schema matches the parser and is never stricter.**

- `[session]`, `[relay]`, `[away]`, `[optimistic]` and `[hooks]` are typed from their parsers.
- `search.<engine>.url` is allowed on `searxng` only, and `.cx` on `google` only.
- `harness.<cli>.quota_source` is listed once in the docs: `gh` on copilot, `oauth` on claude, `off` on both.
- `budget.on_budget_exhausted` takes `escalate`, the only value the engine acts on.
- `hosts.route_adopt`, `hosts.source_ladder`, `seats.red_team_kind`, `research.ladder`, `research.search_log` and `tui.auto_spawn_narrator` are marked `deprecated` with "read and ignored".
- `[tui] frame_rate_hz` gets a sentence in the docs.

[138b/20.6#38, 138b/20.6#39, 138b/20.6#40, 138b/20.6#41, 138b/20.6#42, 138b/20.6#43, 138b/20.6#44, 138b/20.13#4]

**SET-119. The example file** gains commented blocks for `[relay]`, `[hooks]`, `[away]`, `[session]`, `[optimistic]`, `[search.kagi]`, `[search.google]` and `[host.models.copilot]`, and for `connectors.<name>.calls_per_minute` and `max_result_chars`. The removed `[hosts]` keys stay out. [138b/20.6#45]

**SET-120. Every reader is visible to the inventory.** Keys read outside the main configuration type move to `raw_key`, so that the inventory sees them. This covers `[council]`, `[loop]`, `[forge]`, `[session]`, `[research]`, `[events]`, `[tui]`, `[budget]`, `[workspace]`, `[privacy]`, `[away]` and `[optimistic]`. [138b/20.13#6]

## Acceptance checks

Fault cases run through a recording filesystem shim that records the order of operations, fails any one of them, and can drop every directory operation that was not fsynced (a "power loss"). [138b/20.17.6#2]

| Check | Proves |
| :-- | :-- |
| A relay allowlist change, a skill script change and an unlisted governed file each preview Red; a second apply with one `preview_id` is refused; a batch with one stale member applies nothing; a `deny` hook refuses an app ratification; each act is in the audit log. [138b/19.16#6] | SET-4, SET-5, SET-13, SET-21, SET-23 |
| `app.config_get` returns every inventory key in section order with all its fields, and a byte check shows it writes nothing. [138b/20.9#2, 138b/20.9#3] | SET-60, SET-63 |
| With secrets planted in a secret-named key, a credential, a `command:` argument, a `base_url`, a header, an authorization parameter, neutral-named `exec.env` and `[daemon]` fields and an unknown key, none of their bytes reaches the bridge or the window, under `read` and under `read`+`private`, in rows or previews. [138b/20.9#4, 138b/20.9#5, 138b/20.8#11] | SET-52, SET-54, SET-55 |
| Changing only an opaque value leaves `reply_hash` and every `pending` unchanged; `ratified_pending` is the only signal. [138b/20.9#6] | SET-64 |
| Under `read`, personal values, `[[handling.path]]` fields and operator-named parts are withheld or ordinals; with `private` they are returned after the redactor; granting or removing `private` changes the next answer. [138b/20.9#7, 138b/20.9#8, 138b/20.9#9, 138b/20.9#10] | SET-54, SET-57, SET-60 |
| Both reads are listed under `read` only, in `GRANTS` and `app_grants.toml`; a key without `read` is refused; no Delphi tool, bridge method or token reaches them; neither starts a model call, job or process. [138b/20.9#11, 138b/20.9#12, 138b/20.9#13, 138b/20.9#14, 138b/20.9#15] | SET-7, SET-60, SET-62 |
| `app.quota_get` on fixtures returns windows with age and `stale`, `unknown` for a missing meter, each `quota_source` with `pending`, and the bridge limits as counts; day-only ledgers give `unavailable`, never `0`; a stray field is dropped; no refresh, process or network call happens. [138b/20.9#16, 138b/20.9#17, 138b/20.9#18, 138b/20.9#19, 138b/20.9#20, 138b/20.9#21, 138b/20.9#22] | SET-67, SET-68, SET-69 |
| Every editable row previews with the Red flag its transition names; removing a `routing.reserve.<role>` entry is Red; every `RED_TARGETS` fixture and ratified key is still Red, and earlier ratified edits still apply. [138b/20.9#23, 138b/20.9#24, 138b/20.9#26, 138b/20.9#27] | SET-26, SET-33, SET-35 |
| A key missing from the inventory is refused `ratify_unsupported` on a direct preview. A live key that SET-35 does not name, and a new fixture key of no blocked kind, preview Red. A new fixture key that touches a blocked kind is refused. `history.enabled = true`, `mcp.session_hooks = true`, `workspace.name` and a search engine change preview Red with the full diff. `pace` and solo mode change in both directions. [138b/20.9#25, review:g7-d07] | SET-9, SET-26, SET-31, SET-32, SET-36 |
| A live apply changes only that key's line, keeps comments, and leaves the ratified copy and `ratified.lock` byte-identical. [138b/20.9#28] | SET-17, SET-34 |
| A live apply is refused `ratify_pending` over an unratified edit, and `ratify_stale` when the file changed after the preview. [138b/20.9#29] | SET-15, SET-19 |
| Each `terminal` key and transition is refused `ratify_terminal` with its line, on a direct preview and on a forged apply, including `budget.mission_budget_usd`, `relay.step_up`, `workspace.untrusted_paths` and `mcp.allow_remote = true`; a secret-named key has no Apply; a `hidden` key is drawn only when set. [138b/20.9#30, 138b/20.9#31, 138b/20.9#32, 138b/20.9#33] | SET-32, SET-36, SET-37, SET-72 |
| The tabs are in order; every visible row is drawn once; an unset `hidden` or `inert` key is not drawn; a filter hit elsewhere is a pointer; an older daemon still shows its rows with the one line and no zero. [138b/20.9#34, 138b/20.9#35, 138b/20.9#36, 138b/20.9#37, 138b/20.9#38, 138b/20.9#39] | SET-71, SET-72, SET-74 |
| The layout is steady while loading, nothing moves under reduce motion, and every string passes the inert fixtures. [138b/20.9#40] | SET-59, SET-71 |
| Routing & Quotas draws each window with "about", its age, `stale` and `unknown`, Claude's stream meter as "from last run", each `quota_source` with a Red edit, and the bridge limits' use against their caps. [138b/20.9#41, 138b/20.9#42, 138b/20.9#43, 138b/20.9#44] | SET-67, SET-70 |
| The docs test passes, and fails on a fixture that drops a table; the schema, docs and example agree with the inventory; removed keys are `deprecated`; the Red harness fixture is `harness.<cli>.path`. [138b/20.9#45, 138b/20.9#46, 138b/20.9#51, 138b/20.9#52] | SET-23, SET-116, SET-118 |
| A key the parsers accept but the inventory lacks fails a test; an entry whose non-default value changes nothing fails a test; each direction is shown failing. [138b/20.9#47, 138b/20.9#48, 138b/20.9#49, 138b/20.9#50] | SET-30, SET-120 |
| After the upgrade a workspace on `off` stays `off` across a restart, and existing `weak_sources`, background and sources keep working; a later raise or added source has no effect until ratified and reads `held_by: "migration"`; a lowering takes effect at once. [138b/20.9#53, 138b/20.9#54, 138b/20.9#55, 138b/20.9#56, 138b/20.9#59] | SET-76, SET-78 |
| Adoption writes the ratified copy and retires the snapshot, and no other apply carries `[validator]`; a deleted snapshot fails safe to `off`. [138b/20.9#57, 138b/20.9#58] | SET-79, SET-80 |
| With everything at `ratify`, a missing or withdrawn PROMOTE file gives `advisory` at the next read and after a restart; restoring it returns `ratify` with no new ratification; `in_effect` equals the effective value in every case, with `held_by: "promote"`. [138b/20.9#60, 138b/20.9#61] | SET-63, SET-77 |
| `app.pending_ratify` of an `sp-` id is refused with `review` alone, with `ratify` alone, and from a non-local connection (`ratify_not_local`); `app.pending_discard` needs `review` only. [138b/20.9#62, 138b/20.9#63, 138b/20.9#64, 138b/20.9#65] | SET-3, SET-114 |
| A setting apply takes both registry locks before the ratify lock (with a lock held it waits, then fails after `LOCK_WAIT`), and is refused `ratify_busy` during a relink; a relink and an apply together lose neither change. [138b/20.9#67, 138b/20.9#68, 138b/20.9#69] | SET-81, SET-85 |
| Two sessions pinned to different projects keep their pins and markers byte-identical; after a workspace switch a stale preview is refused and stale rows are dropped. [138b/20.9#70, 138b/20.9#71] | SET-20, SET-41 |
| An error or a kill at each step (after the journal, after each file, before the journal's removal) leaves the three files as a set at "before" or "after"; a refusal means "before" and `applied` means "after". [138b/20.9#72] | SET-83, SET-91 |
| The shim shows the exact order of the commit, the reply and the rollback; no data write comes before the first fsync of `local/`. [138b/20.9#87, 138b/20.9#88, 138b/20.9#89, 138b/20.9#90, 138b/20.9#91, 138b/20.9#92] | SET-83, SET-91 |
| Unbound commit, fsync after the unlink failing: once, the retry gives `applied`; repeatedly, the record is durable before any restore and the reply is `ratify_commit_failed`; with republication failing too, `ratify_indeterminate`, a fence, and exactly one `ratify.resolved` when healed. [138b/20.9#73, 138b/20.9#74, 138b/20.9#75, 138b/20.9#76] | SET-94, SET-96 |
| Bound commit: with its first unlink, or the fsync after it, failing, the retry finishes forward in `applied`; nothing is restored and no `not_applied` is sent. [138b/20.17.6#25] | SET-88, SET-90, SET-94 |
| A rollback whose last fsync fails gives the original refusal, with the files "before" and the fence raised before the reply. The fault is placed at the fsync right after the restores and the unlink. [138b/20.9#77, 138b/20.9#93, 138b/20.9#94, 138b/20.9#95, 138b/20.17.6#3] | SET-92 |
| Each of those runs with a power loss instead ends "before" or "after" as a set, and no reply is contradicted by the disk. [138b/20.9#78] | SET-97, SET-99 |
| A CLI write made before a reappeared journal is found stays unchanged: recovery restores nothing and raises the doctor problem. [138b/20.9#79] | SET-101 |
| A republication that stays visible after a failed fsync rolls back to `not_applied`, never `applied`; one whose rename fails retries the fsync first; a target changed to "other" is not restored. [138b/20.9#80, 138b/20.9#81, 138b/20.9#82, 138b/20.9#83, 138b/20.9#84, 138b/20.9#85, 138b/20.9#86] | SET-89, SET-97 |
| A failed restore gives `ratify_rollback_failed`, keeps the journal and fences writes; the next start restores and emits `ratify.recovered`. [138b/20.9#96] | SET-93, SET-99 |
| An audit table lists every writer of `config.toml` and the ratified copy, including `delphi hook on` and `off`; a test for each shows the lock order and that it honours the journal. [138b/20.9#97] | SET-85 |
| `RatifyJournal`: the default leaves the current bytes, discards the journal and lifts the fence; a restore returns every file to "before"; if a file or the journal changed since the showing, nothing is done and it asks again or says "already settled". [138b/20.9#98] | SET-102 |
| Keep with a failed fsync: the remedy says "kept; Delphi is finishing it", writes are fenced, the retry finishes in order, exactly one `kept` is emitted and nothing is restored. [138b/20.9#99, 138b/20.9#100, 138b/20.9#101, 138b/20.9#102, 138b/20.9#103, 138b/20.9#104] | SET-106, SET-107 |
| Keep with a power loss: when the binding holds, it finishes without asking; when a target changed first, nothing is removed and it asks again. [138b/20.9#105, 138b/20.9#106, 138b/20.9#107, 138b/20.9#108] | SET-106 |
| A keep record that can't be made durable changes nothing. [138b/20.9#109] | SET-104, SET-107 |
| A failed fsync after the keep record's unlink holds `keep_current_final_unlink`: only that fsync is retried, writes stay fenced, one `kept` follows, and a power loss is settled without asking. [138b/20.9#110, 138b/20.9#111, 138b/20.9#112, 138b/20.9#113, 138b/20.9#114, 138b/20.9#115] | SET-97, SET-106 |
| Two daemons on one fixture give different binding hashes; two fixtures that differ only in an opaque value give the same reply hash. [138b/20.9#116] | SET-56 |
| The `settings` grant lists no method that writes `config.toml`. [138b/20.9#117] | SET-9 |
| The rendered Settings screen holds none of the old strings; the new ones pass the inert fixtures and the layout stays steady. [138b/20.9#118, 138b/20.9#119, 138b/20.9#120, 138b/20.9#121] | SET-75 |
| Each named row sends exactly its target and one listed value, and shows the whole projected diff beside "you typed", with the 500 ms guard; `Propose Ratified Changes` needs the grant and the feature; a secret target gets no Preview; a refusal is shown in words; no extra field is sent. [138b/20.9#123, 138b/20.9#124, 138b/20.9#125, 138b/20.9#126, 138b/20.9#127, 138b/20.9#128] | SET-16, SET-25, SET-42, SET-53, SET-75 |
| A 40-character canary in `exec.env` never appears in any captured frame, as text, hex, base64, unkeyed hash or any 8-character part, across a harmless edit, a parse error beside it, a refused apply, a failed reload, notices, `pending` and `reply_hash`. [138b/20.9#130, 138b/20.9#131, 138b/20.9#132, 138b/20.9#133, 138b/20.9#134, 138b/20.9#135, 138b/20.9#136, 138b/20.9#137, 138b/20.9#138, 138b/20.9#139] | SET-52, SET-55, SET-56 |
| No reply repeats the typed value; no error carries the parser's text; a credential-shaped value under a neutral name gets no Apply; the earlier diff and secret tests pass on the projected diff. [138b/20.9#140, 138b/20.9#141, 138b/20.9#142, 138b/20.9#143] | SET-37, SET-52, SET-53 |
| Against a daemon without `ratify_preview.projected`, no field sends a `setting` preview and the notice shows, while a `file` preview still works; with it, each path sends exactly one frame. [138b/20.9#144] | SET-58 |
| Any key the earlier rule accepts that is neither editable, flow-backed nor excepted fails a test, and so does an unlisted narrowing. [138b/20.9#145, 138b/20.9#146] | SET-33 |
| A stub Copilot probe makes three calls with the production recipe, the token only in the child's environment and the right model; only then is the fingerprint written. Any failed check writes nothing. The CLI and the daemon give one verdict. A typed fingerprint is refused; `clear` makes Copilot ineligible; no reply says `applied` before the commit point. [138b/20.9#147, 138b/20.9#148, 138b/20.9#149, 138b/20.9#151, 138b/20.9#158] | SET-44, SET-46, SET-47, SET-48, SET-49 |
| During a probe: a relink or an unrelated edit survives and does not stop it; a `clear`, a CLI setup or a second probe supersedes it; a changed credential or program gives `probe.inputs_changed`. [138b/20.9#150, 138b/20.9#152, 138b/20.9#157] | SET-51 |
| Another writer's identical value, or a byte-identical CLI setup that skips its write, still supersedes the probe; an unrelated no-op does not. [138b/20.9#153, 138b/20.9#154, 138b/20.9#155] | SET-51c, SET-51d |
| Every writer of `[bridge.copilot]` advances the counter first; a kill between the two writes only supersedes. [138b/20.9#156] | SET-51c |
| An unratified edit during a probe gives exactly `probe.failed {reason: "ratify_pending"}`; present at acceptance, it refuses the probe with no call made. [138b/20.9#159] | SET-50 |
| An older CLI, writing by rename or in place, alone or followed by a tracked edit, and a hand edit during a probe, each give `probe.superseded`. [138b/20.9#160, 138b/20.9#161, 138b/20.9#162, 138b/20.9#163, 138b/20.9#164] | SET-51e |
| A grep fence fails if anything but `registry_lock::write_config` writes the live workspace's `config.toml`. Writes to throwaway copies (`train_arms.rs`, `run_granted.rs`, `train_judge.rs`, `train_run.rs`) are exempt. [138b/20.9#165] | SET-51e, SET-85 |
| The first probe, and a probe after an earlier hand edit, commit; an unwritable baseline refuses with `probe_generation_unwritable` and no call. [138b/20.9#166, 138b/20.9#167, 138b/20.9#168] | SET-51b |
| An undo after a data write shows the mark made durable before the first restore; an undo before any data write shows no mark; for a bound commit the binding is stored first, and a kill between the two still rolls back. [138b/20.17.6#4, 138b/20.17.6#5, 138b/20.17.6#15] | SET-88, SET-89 |
| A journal marked `rollback` with every target "after" is restored at restart. [138b/20.17.6#6] | SET-99 |
| A visible mark that is not durable is made durable before any restore or unlink; if that fails, neither happens. [138b/20.17.6#7] | SET-87 |
| Each call of the `rollback` mark failing gives `ratify_indeterminate`, no restore, `rollback_unsynced`, a fence, and one `not_applied` when healed; after a power loss, the notice names the state the files are in. [138b/20.17.6#8, 138b/20.17.6#9, 138b/20.17.6#10, 138b/20.17.6#11, 138b/20.17.6#12] | SET-95 |
| A pending rollback that finds an "other" target does nothing and stays for the operator, with the request `running`. [138b/20.17.6#13] | SET-99, SET-101 |
| Republications carry the right intent; an intent never changes; `intent: "maybe"` is kept as unreadable. [138b/20.17.6#14, 138b/20.17.6#16] | SET-86, SET-89, SET-90 |
| Start-up recovery of an unmarked all-"after" journal shows mark, unlink, fsync, then `applied`; a failing cleanup retries forward only and never restores, power loss included; a failing mark unlinks and emits nothing until the next attempt. [138b/20.17.6#17, 138b/20.17.6#18, 138b/20.17.6#19, 138b/20.17.6#20, 138b/20.17.6#21, 138b/20.17.6#22, 138b/20.17.6#23, 138b/20.17.6#24, 138b/20.17.6#26] | SET-90, SET-95 |
| A daemon in `rollback_unsynced` that finds a `forward` mark finishes forward; a `forward` mark that no longer matches blocks the start; a live pending rollback wins over all-"after" files. [138b/20.17.6#27, 138b/20.17.6#28, 138b/20.17.6#29] | SET-86, SET-99, SET-103 |
| With no receipt for its `journal_id`, a held phase keeps the fence. [138b/20.17.6#30] | SET-110b |
| With the daemon running or not, the remedy settles an unmarked all-"after" journal as `applied` under the locks and leaves none to the daemon; exactly one event is logged. [138b/20.17.6#31, 138b/20.17.6#32, 138b/20.17.6#33, 138b/20.17.6#34, 138b/20.17.6#35, 138b/20.17.6#36] | SET-108, SET-111 |
| A `forward` mismatch and a `decided` receipt that no longer matches offer only keep-and-discard; a changed digest refuses the choice; afterwards the outcome is `kept`, the files are unchanged, the binding is `closed`, the request is `failed`, and the next start is normal. An unbound commit gets a receipt and no binding. [138b/20.17.6#37, 138b/20.17.6#38] | SET-103, SET-105 |
| The `kept` receipt, and for a bound commit the binding decision, are durable before any unlink; a failed cleanup finalizes nothing; a kill after the cleanup still ends in exactly one `kept`. [138b/20.17.6#39, 138b/20.17.6#40, 138b/20.17.6#41] | SET-105 |
| A `kept` binding with no receipt blocks the start and asks afresh, before any automatic row runs. [138b/20.17.6#42] | SET-99 |
| A keep file alone is made durable, verified and recorded before any removal, also after a restart; a newer receipt wins over an old keep file. [138b/20.17.6#43, 138b/20.17.6#44, 138b/20.17.6#45] | SET-104 |
| A kill between the `kept` receipt and the binding never follows the old decision; a keep resumes against the approved digests, and a later edit stops it and asks again. [138b/20.17.6#46, 138b/20.17.6#47] | SET-105 |
| The request closes before the binding, and an early prune is refused; `kept` never replaces a `final` receipt. [138b/20.17.6#48, 138b/20.17.6#49] | SET-103, SET-105, SET-110a |
| `KeepMayFinish` keeps the journal and the fence, and one `kept` follows when healed; a durable withdrawal leaves no keep record. [138b/20.17.6#50, 138b/20.17.6#51, 138b/20.17.6#52, 138b/20.17.6#53] | SET-107 |
| Every outcome event carries a 32-character `journal_id`. [138b/20.17.6#54, 138b/20.17.6#55] | SET-109 |
| A kill after the `decided` receipt, after the unlink, after the outbox store or after the append ends in exactly one event; so does a failed outbox store, a restart in another mission, and a restore whose cleanup was not durable. [138b/20.17.6#56, 138b/20.17.6#57, 138b/20.17.6#58, 138b/20.17.6#59, 138b/20.17.6#60, 138b/20.17.6#64, 138b/20.17.6#65, 138b/20.17.6#76, 138b/20.17.6#74] | SET-109, SET-111 |
| Until a receipt is `final`, the fence stays, the request stays `running` and nothing is published; a failed store is retried, leaves no partial file and is not relied on. [138b/20.17.6#61, 138b/20.17.6#62, 138b/20.17.6#63] | SET-110, SET-111 |
| Binding records with no journal and no receipt settle from their decision in each state, whatever the bytes suggest, and a second restart adds no event. [138b/20.17.6#66, 138b/20.17.6#67, 138b/20.17.6#68, 138b/20.17.6#69, 138b/20.17.6#70, 138b/20.17.6#71] | SET-100 |
| An unbound commit killed in the accepted window loses only its notice; a journal settled by the doctor is logged once, at the next tick. [138b/20.17.6#72, 138b/20.17.6#73] | SET-111, SET-111a |
| A second, conflicting outcome is dropped and a doctor problem is raised. [138b/20.17.6#75] | SET-111 |
| A journal without a binding record is refused; a kill between the binding and the journal ends in `not_applied` with untouched files; another writer waits meanwhile. [138b/20.17.6#76, 138b/20.17.6#77] | SET-82, SET-100 |
| A target with equal digests is neutral only while its live digest matches; an apply where every target is equal writes no journal and answers `applied`. [138b/20.17.6#78] | SET-84, SET-99 |
| Receipts below the floor are never pruned; no `app.*` method or bridge frame carries the outcome, receipt or binding files. [138b/20.17.6#79, 138b/20.17.6#80] | SET-82, SET-110, SET-110a, SET-111 |
| An indeterminate request is `running` and closes by `journal_id`, across kills, restarts and missions; a `decided` receipt closes nothing; the app shows "Not settled yet" until then. [138b/20.17.6#81, 138b/20.17.6#82, 138b/20.17.6#83, 138b/20.17.6#84, 138b/20.17.6#85, 138b/20.17.6#86, 138b/20.17.6#87] | SET-112 |
| Each reload site loads nothing under each blocker, a remaining cleanup included; a failed finalization blocks activation and the next write. [138b/20.17.6#88, 138b/20.17.6#89, 138b/20.17.6#90, 138b/20.17.6#99] | SET-112a, SET-112b |
| No policy is ever built from a mix of "before" and "after", or from a write made after the snapshot. [138b/20.17.6#91, 138b/20.17.6#92] | SET-112c |
| The follower gives up after 200 ms and loads on the tick after release; the apply's own reload does not deadlock; a grep fence bans direct `boot::reload` calls. [138b/20.17.6#93, 138b/20.17.6#94, 138b/20.17.6#95] | SET-112b |
| Each operator-only state fails the start, names `delphi doctor --fix` and starts no policy work: no migration snapshot, hook, watcher, credential handover or launcher environment. [138b/20.17.6#96] | SET-112d, SET-112e |
| Through the real launcher, a state that does not settle in time returns the diagnostic before the ready deadline; a start with only a cleanup left activates after it; the console's credential handover waits for the gate. [138b/20.17.6#97, 138b/20.17.6#98, 138b/20.17.6#100] | SET-112d, SET-112e |
| Every acting button, routine acts included, is drawn as not ready for 500 ms after it appears, and a click in that time does nothing. [review:g7-d14] | SET-121 |
