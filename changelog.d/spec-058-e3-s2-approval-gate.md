---
section: Changed
---
- **App and inline-console approvals go through the approval gate** (spec 058 §24.14 E3-6): an approving answer from the app must carry the card's instance, its plan hash and a trusted press of the card's own button, or the card stays pending; an inline `delphi chat` reports what its reader saw (own terminal, line typed after the card, no paste) and the daemon decides on it. Every card the daemon sends now shows its plan hash. Denying is never gated. The plain line console still answers as before until the card-code slice. Not run against a live app.
