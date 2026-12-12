---
section: Fixed
---
- **A service-started daemon reports the release** (spec 137): `delphi daemon status` no longer reports a daemon started by the service manager as version 0.1.0 and asks for a needless restart. Applying the handoff file's environment had cleared the release version `delphi __core` sets for itself.
