---
state: built
date: 2026-12-11
title: "the fixture loads in a browser again: `vite` dev showed \"No daemon to show\" because the fixture's JSON imports carried an import attribute"
---

§3.3 says every screen runs in a browser on the fixture with no bridge present. Under `npx vite` (dev) it did not: `bridge.ts` loaded `fixture/sim.json`, `kb.json` and `ency.json` with `import(…, { with: { type: 'json' } })`, vite serves the `?import` module as JavaScript, and the browser refused it for a `type: 'json'` attribute, so the window found no daemon and no sample data. The three dynamic imports drop the attribute; vite turns the JSON into a module in dev and inlines it as its own lazy chunk in a build (chunk sizes unchanged), and the Node tests (tsx) load it the same as before.

Checked: `?daemons=one#activity` under `vite` dev in headless Chrome shows "sample data, no daemon" (it showed "looking for the daemon" and logged the rejected import before); `kb.json` and `ency.json` load the same way; `npm --prefix app run check` passes. The Tauri app never reads the fixture.
