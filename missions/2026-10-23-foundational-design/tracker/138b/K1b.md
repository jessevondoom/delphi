---
state: built
date: 2026-12-06
title: "\"Show claims\" on the source card (138b-A3 §14.2 item 1); reads 098 A1-F1's `sources.claims`; 2-3 h"
---

Built 2026-12-06 on K1 (#1047), 098 A1-F1 (#1062, the daemon's `sources.claims`) and its grant row (#1063, merged at a terminal). Off the retirement's critical path. A red-team read is required before merge (§14.2 item 1).

**The read** (`app/src-tauri/src/client.rs`, `bridge.rs`, `lib.rs`): `Method::SourcesClaims` (`sources.claims`), a second paired-only row of the daemon's `SOURCE_READS`, through a new `source_claims {host, cursor?}` command, registered in `egress::APP_COMMANDS` as not a sink. `bridge::claims_params` checks the host's shape (lowercase ASCII letters, digits, `.` and `-`, at most 253, starting with a letter or digit) and the cursor's (`c` and up to nine digits) before the daemon is asked; anything else is refused there. It writes nothing and fetches nothing. No bound act, so no nonce.

**The view** (`app/src/card.ts`, `app/src/screens/Card.tsx`): the source card has a "Show claims" button (not on an answered card), which swaps the card for a view of its own, "Claims citing <host>", with "Back to the card". No claim text is drawn on the card or in its confirmation. The card's guard layout key holds whether the claims view is open, so its buttons wait 500 ms again and the nonce is re-armed when it comes back.
- `claimsOf` draws a reply only when it is for the host asked about and is marked `"trust": "untrusted"`. It keeps at most 50 claims a page, cuts each text at 600 characters (with a note), escapes every string again (`escapeHidden`) whatever the bridge did, takes the status from the closed list of 098 §7.6 (any other is "a status this app does not know"), draws a `total` it cannot hold to the last digit as words, and keeps a `next_cursor` only of the daemon's shape. The view keeps at most 1,000 claims.
- A `source_url` is a link only when `open_url` would take it (`webLink`: lowercase `http(s)://`, no space, control or format character, quote, backslash or angle bracket, at most 2,048). It opens only through the bridge's `open_url`, with the host (`hostShown`) and the whole address (`addressShown`) beside it. Any other `source_url` (a daemon breaking its own rule), and every `source_url_text`, is drawn as text, never a link.
- The answered-card refusal (`this card was answered or is not open; its claims are not shown here`, matched whole) is a plain notice in the app's words, and what was drawn is cleared. Text that only contains those words is not taken for them.
- **Workspace switches** (the lesson of P1's red-team read): the card view is keyed on the attached workspace and given it as `where`; the claims view closes on a switch, clears what it drew before every first read, re-reads when the workspace, the connection or the key changes, and drops a reply (first page or "Load more") that comes back after such a change.

Tests: `app/src-tauri` `bridge::tests::spec_138b_k1b_a_source_cards_claims_are_read_with_its_host_and_a_cursor_only` (shapes refused, the exact params sent on a paired connection, never on the narrator socket) and the method-count test; `app/test/inert.test.ts` (`spec 138b K1b …`: the hostile fixture, bidi, a look-alike host, a `javascript:` `source_url_text`, non-web and quote-holding `source_url`s, an unknown status, 60 claims, a huge `total`, the answered and a posing refusal; `sourceClaims` joins the reads `inertBridge` escapes); `call-sites.test.ts` (`spec 138b K1b …`: read from the claims view alone, which holds no answer, nonce or guard; the workspace-switch rules); `card.test.ts` (the layout key).

Not verified: nothing was run in the built app against a live daemon with real claims. That is for H6's live checks.
