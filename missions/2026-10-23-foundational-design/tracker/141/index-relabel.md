---
state: built
date: 2026-12-01
title: "delphi kb index and reindex label the rows they write"
eval_waived: "the fix only fills each row's `marks` column after a sync, as the daemon's refresh already does; what is indexed, how it is chunked and how a search ranks are unchanged"
---

Built 2026-12-01 on branch `fix/kb-index-relabel`, a fix to slice C (which wired the seed-export row of §2.4).

## What was wrong

`delphi kb index` and `delphi kb reindex` synced the index without writing each row's label (§2.2). `Kb::refresh` and `sync_workspace` call `label::relabel_index` after a sync; the command did not. A row with no `marks` reads as written before labels existed, which is every mark (§2.1 item 4), so `delphi kb seed-export` after `delphi kb index` left out every chunk. The 0.6.8 release dry run (run 46592379033) built an empty preloaded-vectors file (0.1 KB, "left out 4138 chunk(s) of labelled or held documents") and `dev/build-seed-vectors.sh` failed its coverage check. The slice's tests relabel before exporting, which is why they did not catch it.

## What was built

- **`delphi kb index` and `reindex` call `label::relabel_rows(kb, home, ws)` after the sync** (`kb.rs`), the daemon's own computation from its records, never from the document's frontmatter.
- **Test** `kb::tests::kb_index_labels_its_rows_so_seed_export_keeps_a_shipped_spec`: a shipped spec under `<ws>/base/specs/`, indexed through the command, holds an empty label and is not refused at `Sink::SeedExport`. Without the fix it fails with every mark.

## Not verified

- The release workflow's end-to-end run of `dev/build-seed-vectors.sh` with this fix (the next 0.6.8 dry run).
