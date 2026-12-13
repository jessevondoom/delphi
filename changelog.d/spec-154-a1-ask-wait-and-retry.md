---
section: Fixed
---
- **`ask_family` and `request_review` with a large diff no longer fail with "Resource temporarily unavailable (os error 35)"** (spec 154 A1): the host link now waits as long for their first call as for the other calls that wait in the daemon, since Delphi reads and splits the diff before it hands back the id. A call is tried again, at most three times in all, only when it failed before any of its request was written; once the request is being written it is never sent twice. If no answer comes, the ask says it may still start and spend tokens and that it must not be asked again yet, and names `delphi status` for the operator. Tested against fake peers only, not reproduced against a real slow diff.
