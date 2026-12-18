---
section: Changed
---
- **A delivery manifest is the only authority for removing delivered files** (spec 074-A1, S7 part 2 of 6): a new engine module writes each payload file itself, reads every one back by hash, and only then publishes `delivery-manifest.json` (host, root identity, source, per-file path, sha256 and mode, state `verified`) by temporary file, rename and directory fsync. A failed or mismatched read-back publishes nothing and keeps the previous manifest; removal can cover only files that still match the old manifest's digests. Nothing to type or confirm; `connect` does not call it yet (part 3). Not verified against a real host.
