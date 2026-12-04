// Spike X1 of spec 138a: the window side of the probe. It takes the bridge's notifications the way `app/src/bridge-app.ts`
// does and follows the path a card takes in `app/src/App.tsx`: the event arrives (`got`), a 300 ms timer (REFETCH_MS) asks
// the bridge for the state again (`state`), and the next frame draws it (`drawn`). Each time is the wall clock in ms, so the
// Rust side can subtract the time the stand-in daemon sent the event.
const { listen } = window.__TAURI__.event;
const { invoke } = window.__TAURI__.core;
const REFETCH_MS = 300;
let timer = null;
let pending = [];
const card = document.getElementById('card');

function refetch() {
  const seqs = pending;
  pending = [];
  invoke('x1_state').then(() => {
    const state = Date.now();
    void invoke('x1_drawn', { seqs, state, drawn: 0, vis: document.visibilityState });
    card.textContent = `card ${seqs[seqs.length - 1]}`;
    requestAnimationFrame(() => { void invoke('x1_drawn', { seqs, state, drawn: Date.now(), vis: document.visibilityState }); });
  }).catch((e) => { void invoke("x1_mark", { what: `state-error: ${e}`, at: Date.now() }); });
}

(async () => {
  await listen('delphi://events', (m) => {
    const got = Date.now();
    const seqs = m.payload.events.map((e) => e.seq);
    void invoke('x1_seen', { seqs, got, vis: document.visibilityState });
    pending.push(...seqs);
    if (!timer) timer = setTimeout(() => { timer = null; void invoke("x1_mark", { what: "timer", at: Date.now() }); refetch(); }, REFETCH_MS);
  });
  await listen('delphi://resync', () => { void invoke('x1_mark', { what: 'resync', at: Date.now() }); });
  await listen('delphi://conn', (m) => { void invoke('x1_mark', { what: m.payload.connected ? 'conn-up' : 'conn-down', at: Date.now() }); });
  // The round trip of an invoke, as an answer from a card would make it: the window calls a command that calls the daemon.
  await listen('x1://rtt', async (m) => {
    for (let i = 0; i < m.payload; i++) {
      const t0 = performance.now();
      try {
        await invoke('x1_state');
        void invoke('x1_rtt', { ms: [performance.now() - t0] });
      } catch (e) {
        void invoke('x1_mark', { what: `state-error: ${e}`, at: Date.now() });
      }
    }
  });
  void invoke('x1_ready');
})();
