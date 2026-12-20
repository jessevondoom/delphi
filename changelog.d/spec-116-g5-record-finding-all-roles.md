---
section: Added
---
- **Every role can record a finding, and so can a host in any role** (spec 116 §5, slice G5-all-roles): `record_finding` is now in every role's tool list, charter and host worker file, with an optional `role_note`. `supersedes` is honoured only for the investigator and the scout; for any other role it is refused with the field named and nothing written. Findings no longer come back in automatic span-start or per-turn retrieval. Each finding is stamped with the tier of the span that wrote it, an unstamped file under `findings/` reads at the lowest tier, and a finding from another mission reads at `L0` for now.
