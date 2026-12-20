---
section: Fixed
---
- **Keeping several `/retro` rules from the app now applies all of them or none** (spec 138b §2.3 C2, §19.16 item 2): if one rule in the batch cannot be written, for example because it repeats another rule in the same batch or a file cannot be written, every rules file is put back as it was, no rule is recorded as accepted, and the reply says nothing was accepted. Before, rules written earlier in the batch stayed accepted. **A held-research item is ratified exactly as shown** (§2.3 C3): the app's list takes an entry's preview and its hash from one read, so ratifying is refused if the entry changed after it was shown. Covered by tests only; not yet run against a live app.
