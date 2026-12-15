---
section: Fixed
---
- **Project-scoped chat turns are no longer refused because the project's layer holds files** (spec 058 §24.12): a span with tools, such as the operator's chat turn or a dispatched role, no longer receives the project layer's `context/`, `knowledge/` and role memory as pasted text, so its trust is not lowered and a Claude harness seat launches instead of answering "launch refused: this span's inputs are untrusted". It gets one line counting those files by folder and tier instead, with no file names. A read-only span still reads the layer as before, and what its 12,000-byte budget leaves out is now named by count instead of cut silently. Layer files are still not returned by `kb_search`; that is a later slice. No live app was run.
