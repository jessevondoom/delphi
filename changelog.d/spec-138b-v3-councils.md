---
section: Added
---
- **Councils in the app: a front page, a start sheet, live seats and a ruling card** (spec 138b-A8 §19.6, slice V3): the Councils screen lists every Council across missions, and the start sheet takes 3-5 seats (never the orchestrator) and shows a token estimate before you start. A ruling's buttons now read "Choose option N", and in the app the first choice wins. Two reads are new under the `read` grant, `app.council_estimate` and `app.councils_list`. A Panel is shown but disabled (it runs on a host's own seats), a Council from another mission opens read-only, and the estimate does not change with the depth.
