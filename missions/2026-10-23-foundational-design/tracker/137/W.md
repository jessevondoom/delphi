---
state: built
date: 2026-12-03
title: "wording: about forty specs note that local checks are confirmations and that 'agents cannot read this' means Delphi's own tools; five false facts corrected"
---

Built 2026-12-03 (AC-2), text only, after slice G's charter text (GOVERNANCE §5.4, §5.13) was on `main` (#943). Each note sits in place, cites `specs/137` §2 (or §5.1 item 3 or 4) and says "slice W"; no design was rewritten and no note is a blanket one. Each check was classified first, by who it faces (§5.1): a **broker boundary** for an agent with only Delphi's tools (kept, and named as one), a **confirmation** against a process with the operator's own reach, or a **boundary** on input that is not the operator.

Notes, by the kinds of §5.1:

1. **Checks a same-user process can pass** (each noted as a broker boundary for Delphi-mediated agents and a confirmation against the operator's own reach): `005` §2.1 (token, TTY rule, scope split) and test 13, `005d` §2, `010` §4 item 9, `024` §3.7, `025` §10.3, `027` (`TtyApprover`, with §2 item 5.7 on signing), `031` L2b and L5, `044` §6.1, `055` §11.1 item 3, `058` §7.4 and §14 item 2, `061` §6 item 4, `062` §8.3 (S10), `069` §1 and §2 item 2, `074` §3, `075` §2.2, `093` §9 J, `100` §7.3, `102` §7 item 10, `108` §8, `119` §11, `129` §2 principle 3.
2. **"Agents cannot read or write this"** (a broker boundary, not a defence against the operator's reach): `001` §2.2, `011` §3.3 item 5 and §3.5, `012` §7, `024` §3.7.1, `039` §2, `040` (§15.4 the labelled set; §21.2 item 1; §21.6 item 5 "tamper-evidence against agents" becomes **detection, not prevention**, D6; and §23.7 item 3), `070` §3 item 4, `072` §1.1 and §6.2, `092` TA-3, `098` §12.1, `101` §3 item 4, `102` §3.4.
3. **Host agents act with the operator's reach:** `077` §2, `121` §5 item 8.
4. **Facts corrected against the code:** `061` §7 (a Claude Builder keeps its own `Bash`, gated through the permission bridge, outside Delphi's sandbox: `harness_run.rs` keeps the built-in tools for a Builder and gates `Bash` there), `135` §14.7 rule 2 (a native shell call that passes the gate runs in the carrier, not in Delphi's sandbox), `005` §2.1 (`run/**` is denied by Delphi's own sandbox profile, not for harness seats), `008` §4 (a subscription harness is not limited to its provider's hosts), `002` §5 (the driver passes `--permission-prompt-tool stdio`, `harness.rs`; there is no `mcp__delphi__request_approval`).

36 spec files; `compiled/` regenerated with `delphi specs compile`.

Not verified: the impact review's own list with line numbers (§5.1) is not in the repository; this pass worked from §5.1's list and re-read each section it changed (§10). User-facing strings that call a confirmation a security check were not swept (§10, found and fixed as met).
