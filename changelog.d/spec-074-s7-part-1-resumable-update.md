---
section: Changed
---
- **A failed `delphi connect <host> --update` says what is done and how to repair it** (spec 074-A1, S7 part 1 of 6): the error names the failed step (`step 2 of 2 (...) failed`), the state after a read-only check, and `repair: delphi connect <host> --update (safe to repeat)`; a progress-only `pending_update` marker is kept in the connection record until a rerun completes. Nothing new to type or confirm. Not verified against a real host with a failing second step.
