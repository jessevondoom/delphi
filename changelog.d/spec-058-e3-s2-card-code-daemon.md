---
section: Added
---
- **The card code, daemon side** (spec 058 §26.3): `approval.challenge`, `approval.attempt` and `approval.challenge_withdraw` let a console prove a terminal allow with a 4-character code that only the daemon holds. The code is drawn without bias, a request has at most 8 codes and 3 wrong tries, and a console behind `tmux`, `screen` or `ssh`, or one that runs under a Delphi-launched process, is never sent one. No client sends it yet and `approval.resolve` is unchanged, so terminal approvals work as before until the console client lands.
