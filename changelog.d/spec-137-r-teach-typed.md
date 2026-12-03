---
section: Added
---
- **A lesson you type is accepted as you type it** (spec 137 §5.2): `/teach <role> T: … D: …` in the console and `delphi learn teach <role> "T: … D: …"` at a terminal store your words as the role's lesson at once, in this workspace, with no yes to type; `delphi learn lessons` lists it as typed by the operator, and `delphi learn unteach` takes it back. Text that is not `T: … D: …`, or that holds something shaped like a secret, is refused and nothing is written. Anything an agent or another coding tool drafts still waits for your accept. Not verified against a live console and daemon.
