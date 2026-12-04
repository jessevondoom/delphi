---
state: built
date: 2026-12-04
title: "spike: the event channel with a hidden window (X1) (AC-1); 3-5 h"
---

Built. X1 was run on 2026-12-04 on a MacBookPro17,1 (Apple M1, 8 cores, 16 GB, macOS 26.6.2) with `app/src-tauri/examples/x1_channel.rs` and a stand-in daemon in a temporary folder; Linux was not run. The screen was locked throughout and the load average was 110 to 200, so no frame was drawn and every case is a hidden one. Result and kill criterion in section 6. With App Nap on, as shipped, the hidden app got no CPU for 29 minutes, so the criterion fired: L1 adds a timer refresh of `approval.list` while hidden, plus an App Nap opt-out (§2.4 item 6). With App Nap off, no event was lost, so A2 does not depend on L1. X2 (notifications) moved to spec 138b.
