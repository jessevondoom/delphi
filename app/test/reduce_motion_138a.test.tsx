// Spec 138a AC-9, mounted: reduce motion turned on while the window is open stills every badge, from either source it can change in (the
// system's setting, and the workspace's `/reduce-motion`, which the daemon announces as `setting.changed`), and turning both off starts
// them again. The whole window is mounted in a small DOM (test/mount-dom.ts) over the app's own bridge (`bridge-app.ts`), its calls
// answered here, so an event travels the way the Rust side sends it. The clock is the test's: nothing here waits for a blink.
import assert from 'node:assert/strict';
import { test, type TestContext } from 'node:test';
import { act, createElement, type ReactElement } from 'react';
import { BLINK_FRAME_MS, BLINK_MAX_MS, PAN_MS, blinkFrames, faceOf } from '../src/avatar.ts';
import { fixtureInfo } from '../src/bridge.ts';
import { all, find, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { App } = await import('../src/App.tsx');
const { Plate } = await import('../src/Badge.tsx');
const { CardView } = await import('../src/screens/Card.tsx');
const { StillProvider } = await import('../src/still.ts');

const info = fixtureInfo();
const win = (globalThis as unknown as { window: Record<string, unknown> }).window;
const flush = async () => { await act(async () => { for (let i = 0; i < 20; i += 1) await new Promise((r) => setImmediate(r)); }); };

/** The system's reduce-motion setting, and everyone who listens to it. */
function system() {
  let on = false;
  const heard = new Set<() => void>();
  win.matchMedia = (q: string) => ({
    get matches() { return q === '(prefers-reduced-motion: reduce)' && on; }, media: q,
    addEventListener: (_: string, f: () => void) => { if (q === '(prefers-reduced-motion: reduce)') heard.add(f); },
    removeEventListener: (_: string, f: () => void) => { heard.delete(f); },
  });
  return { heard, set: async (v: boolean) => { on = v; await act(async () => { for (const f of [...heard]) f(); }); await flush(); } };
}

/** The Rust side of the bridge: `session` answers with the workspace's flag, and `emit` sends the window a notification. */
function rust() {
  const callbacks = new Map<number, (m: unknown) => void>();
  const listeners = new Map<string, number[]>();
  let n = 0;
  const r = {
    reduce: false, sessions: 0,
    /** Set, each `session` reply waits here until the test lets it go. */
    held: null as null | (() => void)[],
    emit: async (event: string, payload: unknown) => { await act(async () => { for (const id of listeners.get(event) ?? []) callbacks.get(id)!({ event, id, payload }); }); await flush(); },
    set: async (on: boolean) => { r.reduce = on; await r.changed('reduce_motion'); },
    changed: (key: string) => r.emit('delphi://events', { daemon: 'd1', events: [{ type: 'setting.changed', payload: { key }, timestamp: '2026-12-23T09:00:00Z', seq: ++n }] }),
  };
  win.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  win.__TAURI_INTERNALS__ = {
    transformCallback: (f: (m: unknown) => void) => { callbacks.set(++n, f); return n; },
    invoke: async (cmd: string, a: { event: string; handler: number }) => {
      switch (cmd) {
        case 'plugin:event|listen': listeners.set(a.event, [...(listeners.get(a.event) ?? []), a.handler]); return a.handler;
        case 'plugin:event|unlisten': return null;
        case 'conn': return { connected: true, detail: '' };
        case 'info': return info;
        case 'projects': return { lines: [{ key: 'd1/p1', hash: 'd1', project: 'p1', kind: 'project', name: 'w', under: null, waiting: 0, status: null, reason: null, running: true }], more: 0, last: { key: 'd1/p1', name: 'w' }, held: true, current: null };
        case 'open_project': return { hash: 'd1', project: 'p1', mission: null, cards_only: false, unpaired: false };
        case 'show_project': return true;
        case 'state': return { agents: {}, nodes: {}, councils: [], tasks: {}, approvals: {} };
        case 'session': { r.sessions += 1; const reply = { reduce_motion: r.reduce }; if (r.held) await new Promise<void>((go) => { r.held!.push(go); }); return reply; }
        case 'snapshot': return { events: [] };
        case 'daemons': return { held: false, current: 'd1', app_version: '0', daemons: [] };
        case 'needs': return {};
        default: throw new Error(`the test answers no ${cmd}`);
      }
    },
  };
  return r;
}

async function mount(el: () => ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const render = async () => { await act(async () => { root.render(el()); }); await flush(); };
  await render();
  return { host, render, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

const plates = (host: Parameters<typeof all>[0]) => all(host, (e) => e.tagName === 'span' && e.className.split(' ').includes('bdg')).map((e) => e.textContent);
/** Whether any badge under `host` changes its face in the longest time one may stand between two blinks. */
async function moves(t: TestContext, host: Parameters<typeof all>[0]): Promise<boolean> {
  const at = plates(host).join('|');
  assert.ok(at, 'there are badges to watch');
  for (let ms = 0; ms <= BLINK_MAX_MS + 1000; ms += BLINK_FRAME_MS) {
    await act(async () => { t.mock.timers.tick(BLINK_FRAME_MS); });
    if (plates(host).join('|') !== at) return true;
  }
  return false;
}
const rootStill = (host: Parameters<typeof all>[0]) => find(host, (e) => e.className.split(' ').includes('app'))!.className === 'app still';

async function openWindow(t: TestContext) {
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  const sys = system();
  const daemon = rust();
  (globalThis as { location?: unknown }).location = { hash: '#agents', search: '' };
  const m = await mount(() => createElement(App));
  return { sys, daemon, m, close: async () => { await m.unmount(); delete win.__TAURI_INTERNALS__; delete (globalThis as { location?: unknown }).location; } };
}

test('spec 138a AC-9 mounted: the system setting turned on after the window opened stops the badges, and off starts them', async (t) => {
  const { sys, m, close } = await openWindow(t);
  try {
    assert.equal(await moves(t, m.host), true, 'the badges blink to begin with');
    await sys.set(true);
    assert.equal(rootStill(m.host), true);
    assert.equal(await moves(t, m.host), false, 'no badge moves under the system setting');
    await sys.set(false);
    assert.equal(rootStill(m.host), false);
    assert.equal(await moves(t, m.host), true, 'they blink again');
  } finally { await close(); }
});

test("spec 138a AC-9 mounted: the workspace's /reduce-motion, changed while the window is open, stops the badges; both off starts them", async (t) => {
  const { sys, daemon, m, close } = await openWindow(t);
  try {
    assert.equal(await moves(t, m.host), true);
    await daemon.set(true);
    assert.equal(rootStill(m.host), true, 'the window follows setting.changed');
    assert.equal(await moves(t, m.host), false, 'no badge moves under the workspace flag');
    // Two sources: with one off the other still holds.
    await sys.set(true);
    await daemon.set(false);
    assert.equal(await moves(t, m.host), false, 'the system setting still holds them');
    await sys.set(false);
    assert.equal(rootStill(m.host), false);
    assert.equal(await moves(t, m.host), true, 'both off: they blink again');
  } finally { await close(); }
});

test('spec 138a AC-9 mounted: the flag is read again after a resync, not for another setting, and an older reply never wins', async (t) => {
  const { daemon, m, close } = await openWindow(t);
  try {
    // Events dropped on the way are told as a resync, so a change among them is read then.
    daemon.reduce = true;
    await daemon.emit('delphi://resync', null);
    assert.equal(rootStill(m.host), true);
    const before = daemon.sessions;
    await daemon.changed('pace');
    assert.equal(daemon.sessions, before, 'another setting asks nothing');
    // Off, then on: the reply to the first read comes last.
    daemon.held = [];
    await daemon.set(false);
    await daemon.set(true);
    const [first, second] = daemon.held;
    daemon.held = null;
    await act(async () => { second!(); }); await flush();
    await act(async () => { first!(); }); await flush();
    assert.equal(rootStill(m.host), true, 'the newest read decides');
  } finally { await close(); }
});

test('spec 138a AC-9 mounted: a badge caught in the middle of a blink or a look goes back to its resting face at once', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  system();
  let still = false;
  let activity = 'thinking_left';
  const m = await mount(() => createElement(StillProvider, { value: still }, createElement(Plate, { info, role: 'scout', light: false, activity })));
  const rest = plates(m.host)[0];
  await act(async () => { t.mock.timers.tick(PAN_MS); });
  assert.notEqual(plates(m.host)[0], rest, 'a thinking face looks the other way');
  still = true;
  await m.render();
  assert.equal(plates(m.host)[0], rest);
  assert.equal(await moves(t, m.host), false);
  still = false;
  activity = 'idle';
  await m.render();
  const frames = blinkFrames(info, 'scout');
  for (let ms = 0; ms <= BLINK_MAX_MS && !frames.includes(plates(m.host)[0]!); ms += BLINK_FRAME_MS) await act(async () => { t.mock.timers.tick(BLINK_FRAME_MS); });
  assert.ok(frames.includes(plates(m.host)[0]!), 'it blinks');
  still = true;
  await m.render();
  assert.equal(plates(m.host)[0], faceOf(info, 'scout', 'idle').cells.join(''), 'its eyes are open');
  await m.unmount();
});

test('spec 138a AC-9 mounted: a badge drawn outside the window still follows the system setting, and stops listening when it goes', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  const sys = system();
  const m = await mount(() => createElement(Plate, { info, role: 'scout', light: false }));
  assert.equal(await moves(t, m.host), true);
  await sys.set(true);
  assert.equal(await moves(t, m.host), false);
  await sys.set(false);
  assert.equal(await moves(t, m.host), true);
  await m.unmount();
  assert.equal(sys.heard.size, 0);
});

test("spec 138a AC-9 mounted: an open card's countdown follows the window's own value, and starts again", async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout', 'setInterval'] });
  system();
  const id = 'ap_1';
  const bridge = { kind: 'fixture', approvals: async () => [{ approval_id: id, task_id: 't_1', role: 'builder', tier: 'amber', tool: 'shell', pattern: 'shell ls', summary: 's', payload: { command: 'ls' }, payload_blake3: 'ab'.repeat(32), workspace: 'ws_1', timeout_secs: 600 }], session: async () => ({}), nonce: async () => 'n', guardRearm: async () => 'n' };
  let still = false;
  const m = await mount(() => createElement(StillProvider, { value: still }, createElement(CardView, {
    bridge: bridge as never, info, conn: { connected: true, detail: '' }, state: null, events: [], light: false, id, oldDaemon: false, onOldDaemon: () => {}, onClose: () => {},
  })));
  const told = () => find(m.host, (e) => e.className === 'time push')!;
  assert.ok(told(), 'the card is drawn');
  assert.equal(told().getAttribute('data-still'), null);
  still = true;
  await m.render();
  assert.equal(told().getAttribute('data-still'), 'yes', 'the time alone');
  still = false;
  await m.render();
  assert.equal(told().getAttribute('data-still'), null);
  await m.unmount();
});
