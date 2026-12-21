---
section: Fixed
---
- **`delphi chat` no longer stalls on a terminal that will not take output** (spec 058 E3-S2 follow-up): a write to a terminal that is not draining now waits for it with `poll` for at most 2 seconds in all, instead of retrying without limit, and then fails; a card and prompt that were not fully written stay unarmed, so the terminal allow is not offered. Ordinary output still arrives once the terminal drains.
