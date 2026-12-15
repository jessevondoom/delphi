---
section: Security
---
- **Trust in a chat session is now kept per turn, not for the whole session** (spec 058 §24.2 R6, §24.8 P0-4; slice A12-S4). Each reply records the span that wrote it and its tier. When an earlier reply read untrusted content, the next turn is no longer started below full trust for the rest of the session: it is told that reply only as a short Delphi-written pointer (turn number, role, tier, length), never its text, and starts at your trust. Your own prompts are always included. A reply with no recorded tier is treated as untrusted. A finished session's digest records the lowest tier of its turns, and a later session is told an untrusted one only as a pointer.
