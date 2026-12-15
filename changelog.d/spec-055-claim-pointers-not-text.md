---
section: Fixed
---
- **Chat turns are no longer refused because a library claim matched a word** (spec 055 §5): a library claim pulled for an operator's turn now reaches the read-write span as a pointer only (its id, derived status, kind, scope, last confirmed date and the contested and unverifiable flags), without its text and without lowering the span's trust, so a Claude harness seat launches instead of answering "launch refused: this span's inputs are untrusted". A read-only span still opens the claim's text at L0, as before. The word matching that picks the claims is unchanged, and no live app was run.
