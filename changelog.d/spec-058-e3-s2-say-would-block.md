---
section: Fixed
---
- **`delphi chat` no longer stalls on a terminal that will not take output** (spec 058 E3-S2 follow-up): writing a card and its prompt to a descriptor that would block now fails at once instead of retrying without limit while holding the screen lock, so the card stays unarmed and the terminal allow is not offered.
