// Spec 138b §18.2 P9, spec 146 row 53 (`/research`): on the Research front page, "Research this" asks the daemon a new question (the
// search's typed words, `app.research_ask` without `follows`), and the running research lists the mission's runs with a Cancel each
// (`app.research_running`, `app.research_cancel {run_id}`). Mounted with `react-dom/client` in the small DOM of test/mount-dom.ts; the
// parity ledger cites this file for row 53. The daemon's half (the seat on every form, the exact-run cancel, no topic) is in
// crates/delphi-engine/src/app_research.rs and crates/delphi-engine/tests/app_socket.rs.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { inertBridge } from '../src/bridge.ts';
import { EMPTY } from '../src/marks.ts';
import { ASK_FEATURE, askRequest, cancelRequest, researchCannot, runsOf } from '../src/research.ts';
import type { Request } from '../src/requests.ts';
import type { Conn } from '../src/types.ts';
import { assertInert } from './hostile.ts';
import { all, click as press, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
// React reads `oninput` on the document to choose real input events over its old polyfill; the small DOM has none (as at_complete).
(doc as unknown as Record<string, unknown>).oninput = null;
const { createRoot } = await import('react-dom/client');
const { ResearchThis, RunningResearch, useResearch } = await import('../src/screens/ResearchRun.tsx');
const { Home } = await import('../src/screens/Encyclopedia.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/**
 * The methods as the window is told them: the daemon's hello for a key holding `read` and `request` (`OWED_READS`, `REQUEST_METHODS`
 * and the feature `FEATURES` names, in crates/delphi-core/src/app_keys.rs), renamed as the bridge's `window_names` does
 * (app/src-tauri/src/bridge.rs: `app.` taken off, the first `_` made a `.`, a feature passed as it is). Built from the daemon's source.
 */
const constOf = (name: string): string[] => {
  const src = readFileSync(new URL('../../crates/delphi-core/src/app_keys.rs', import.meta.url), 'utf8');
  const line = src.split('\n').find((l) => l.includes(`pub const ${name}`))!;
  return [...line.split('=')[1]!.matchAll(/"([^"]+)"/g)].map((x) => x[1]!);
};
const windowNames = (m: string[]) => m.flatMap((x) => (x.startsWith('app.') ? [x.slice(4).replace('_', '.')] : x === ASK_FEATURE ? [x] : []));
const METHODS = windowNames([...constOf('OWED_READS'), ...constOf('REQUEST_METHODS'), ...constOf('FEATURES')]);
const driving: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request'], methods: METHODS, seat: { state: 'driving', holder: 'app:app-0a1b2c', since: '' }, epoch: 1 };
const RUN = { run_id: 'r-c1a2b-0', age_s: 125, state: 'running', label: 'Research in the workspace' };

/** A bridge whose running list answers `runs()`, as the app's bridge hands it over (escaped); `sent` keeps every request. */
function harness(runs: () => unknown, conn: Conn, sent: Request[], asked = { n: 0 }, timing?: { poll: number; stale: number; deadline?: number }, reply: (r: Request) => unknown = () => ({ request: 'aq-1-1', state: 'queued' })) {
  const raw = { kind: 'app', researchRunning: async () => { asked.n += 1; return runs(); } } as unknown as Bridge;
  const bridge = { ...raw, researchRunning: inertBridge(raw).researchRunning } as Bridge;
  const send = async (r: Request) => { sent.push(r); return reply(r); };
  function Front({ typed, c }: { typed: string; c: Conn }) {
    const r = useResearch(bridge, c, send, timing);
    return createElement('div', null, createElement(ResearchThis, { r, conn: c, typed }), createElement(RunningResearch, { r, conn: c }));
  }
  return { Front, asked, bridge };
}

async function mount(el: ReturnType<typeof createElement>) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); await sleep(0); });
  return {
    host,
    render: async (next: ReturnType<typeof createElement>) => { await act(async () => { root.render(next); await sleep(0); }); },
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}
const buttons = (host: unknown) => all(host as never, (e) => e.tagName === 'button');
const click = async (b: unknown) => { await act(async () => { press(b as never); await sleep(0); }); };
/** Where everything sits: the slot, the rows and the status line, in document order. */
const layout = (host: unknown) => all(host as never, (e) => ['research-this', 'run-row', 'research-note'].some((c) => e.className.split(' ').includes(c))).map((e) => e.className);

test('spec 138b P9 row 53: on the real Research front page, Research this sends app.research_ask {topic} with the typed words alone, and Cancel sends the exact run id', async () => {
  // The front page itself (`Home`), its search box typed into, with the methods as the bridge names them; `send` is the app frame's,
  // handing the bridge `request(what, arg)` (App.tsx), whose wire form `app/src-tauri/src/ask.rs` tests (`{topic}` alone).
  assert.ok(METHODS.includes('research.running') && METHODS.includes('research.cancel') && METHODS.includes(ASK_FEATURE) && METHODS.includes('research.ask'), METHODS.join());
  const sent: Request[] = [];
  let runs: unknown[] = [];
  const asked = { n: 0 };
  const raw = { kind: 'app', researchRunning: async () => { asked.n += 1; return { mission_id: 'm1', runs }; }, org: async () => ({ bundles: [] }) } as unknown as Bridge;
  const bridge = { ...raw, researchRunning: inertBridge(raw).researchRunning } as Bridge;
  const wire: Array<[string, unknown]> = [];
  const send = async (r: Request) => { sent.push(r); wire.push([r.what, JSON.parse(JSON.stringify(r.arg))]); return { request: 'aq-1-1', state: 'queued' }; };
  const page = (c: Conn) => createElement(Home, { bridge, go: () => {}, way: null, topics: [], marksSaid: '', problem: '', loaded: true, research: [], marks: EMPTY, mark: () => {}, searchKb: () => {}, conn: c, send });
  const m = await mount(page(driving));
  try {
    assert.equal(asked.n, 1, 'the running list is read when shown');
    assert.ok(html(m.host).includes('No research is running.'));
    const box = find(m.host as never, (e) => e.getAttribute('id') === 'encq')!;
    await act(async () => { Object.assign(box, { value: '  why do  tides\nlag? ' }); dispatch(box, 'input'); await sleep(0); });
    await click(buttons(m.host).find((b) => b.textContent === 'Research this')!);
    assert.deepEqual(sent, [{ what: 'research.ask', arg: { topic: 'why do tides lag?' } }], 'the typed words, one line, as `topic`, and no `follows`');
    assert.equal(asked.n, 2, 'the list is read again after the question');
    runs = [RUN];
    await m.render(page({ ...driving, epoch: 2 }));
    const shown = html(m.host);
    assert.ok(shown.includes('Research in the workspace') && shown.includes('running · started 2 min ago') && shown.includes('r-c1a2b-0'), shown);
    await click(buttons(m.host).find((b) => b.textContent === 'Cancel')!);
    assert.deepEqual(sent[1], { what: 'research.cancel', arg: { run_id: 'r-c1a2b-0' } }, 'the run id alone; no confirmation');
    assert.deepEqual(wire, [['research.ask', { topic: 'why do tides lag?' }], ['research.cancel', { run_id: 'r-c1a2b-0' }]], 'what the bridge is handed survives serialisation unchanged');
  } finally { await m.unmount(); }
  assert.equal(askRequest(' \n '), null);
  assert.equal(cancelRequest('../r-c1-0'), null);
  assert.equal(cancelRequest('r-cXY-1'), null);
});

test('spec 138b P9 P0: a press that begins on run A\'s Cancel and ends after a refresh put run B in the row sends no cancel for B', async () => {
  const sent: Request[] = [];
  let runs: unknown[] = [RUN];
  const h = harness(() => ({ runs }), driving, sent);
  const m = await mount(createElement(h.Front, { typed: 'q', c: driving }));
  try {
    const a = buttons(m.host).find((b) => b.textContent === 'Cancel')!;
    await act(async () => { dispatch(a as never, 'pointerdown', { button: 0 }); dispatch(a as never, 'mousedown', { button: 0 }); await sleep(0); });
    // A refresh lands between the press and its release (here the re-read after a question; a poll is the same): run B now holds
    // the row, with no empty state between, so a slot-keyed button would be the same node with B's handler.
    runs = [{ ...RUN, run_id: 'r-c9f9f-1' }];
    await click(buttons(m.host).find((b) => b.textContent === 'Research this')!);
    await act(async () => { await sleep(0); });
    assert.ok(html(m.host).includes('r-c9f9f-1'), html(m.host));
    sent.length = 0;
    await act(async () => { dispatch(a as never, 'pointerup', { button: 0 }); dispatch(a as never, 'mouseup', { button: 0 }); dispatch(a as never, 'click', { button: 0 }); await sleep(0); });
    assert.ok(sent.every((r) => r.arg.run_id !== 'r-c9f9f-1'), `no cancel for the new run: ${JSON.stringify(sent)}`);
    assert.ok(sent.every((r) => r.arg.run_id === 'r-c1a2b-0'), 'anything sent names the run pressed');
    const b = buttons(m.host).find((x) => x.textContent === 'Cancel')!;
    assert.notEqual(b, a, 'the new run has its own button');
  } finally { await m.unmount(); }
});

test('spec 138b P9 P1: when the daemon stops offering research, or a reply is malformed, the list is dropped and no Cancel stays', async () => {
  const sent: Request[] = [];
  let reply: unknown = { runs: [RUN] };
  const h = harness(() => reply, driving, sent);
  const m = await mount(createElement(h.Front, { typed: 'q', c: driving }));
  try {
    assert.ok(buttons(m.host).some((b) => b.textContent === 'Cancel'));
    // Supported, then not: the same attachment, the feature gone (a downgrade, or the key's `request` taken away).
    await m.render(createElement(h.Front, { typed: 'q', c: { ...driving, methods: METHODS.filter((x) => x !== 'research.cancel') } }));
    assert.equal(buttons(m.host).length, 0, 'no control and no Cancel');
    assert.ok(!html(m.host).includes('r-c1a2b-0'), 'the old run is not drawn');
    await m.render(createElement(h.Front, { typed: 'q', c: { ...driving, grants: ['read'] } }));
    assert.ok(!html(m.host).includes('r-c1a2b-0'));
    // Back, then a malformed reply on the next attachment: nothing of the last list stays.
    await m.render(createElement(h.Front, { typed: 'q', c: driving }));
    assert.ok(html(m.host).includes('r-c1a2b-0'));
    reply = { runs: [{ ...RUN, state: 'done' }] };
    await m.render(createElement(h.Front, { typed: 'q', c: { ...driving, epoch: 3 } }));
    assert.ok(!html(m.host).includes('r-c1a2b-0') && !buttons(m.host).some((b) => b.textContent === 'Cancel'), html(m.host));
    assert.ok(html(m.host).includes('a running list this app does not read'));
  } finally { await m.unmount(); }
  assert.equal(sent.length, 0);
});

test('spec 138b P9 P1: rows read under one attachment are not drawn or acted on under the next, capabilities unchanged', async () => {
  const sent: Request[] = [];
  let reply: () => Promise<unknown> = async () => ({ runs: [RUN] });
  const raw = { kind: 'app', researchRunning: () => reply() } as unknown as Bridge;
  const bridge = { ...raw, researchRunning: inertBridge(raw).researchRunning } as Bridge;
  const send = async (r: Request) => { sent.push(r); return {}; };
  function Front({ c }: { c: Conn }) {
    const r = useResearch(bridge, c, send);
    return createElement('div', null, createElement(RunningResearch, { r, conn: c }));
  }
  const m = await mount(createElement(Front, { c: driving }));
  try {
    const old = buttons(m.host).find((b) => b.textContent === 'Cancel')!;
    assert.ok(old && html(m.host).includes('r-c1a2b-0'));
    // A new attachment (a reconnect, or another daemon of the home) with the same methods, grants and seat; its first read is slow.
    reply = () => new Promise(() => {});
    await m.render(createElement(Front, { c: { ...driving, epoch: 2 } }));
    assert.ok(!html(m.host).includes('r-c1a2b-0'), 'the old list is not drawn under the new attachment');
    assert.equal(buttons(m.host).length, 0, 'no Cancel');
    await click(old);
    assert.equal(sent.length, 0, 'a Cancel of the old list does not act');
  } finally { await m.unmount(); }
});

test('spec 138b P9 P1: one read is in flight at a time, the next is 5 s after it settles, and rows no good read confirms expire', async () => {
  const sent: Request[] = [];
  const asked = { n: 0 };
  let slow = false;
  const h = harness(() => (slow ? new Promise(() => {}) : { runs: [RUN] }), driving, sent, asked, { poll: 20, stale: 120 });
  const m = await mount(createElement(h.Front, { typed: '', c: driving }));
  try {
    await act(async () => { await sleep(70); });
    assert.ok(asked.n >= 2, `read again after each settles: ${asked.n}`);
    assert.ok(html(m.host).includes('r-c1a2b-0'));
    // The daemon stops answering: the read in flight is the only one, and the rows go once no good read has landed for the stale time.
    slow = true;
    await act(async () => { await sleep(40); });
    const n = asked.n;
    await act(async () => { await sleep(100); });
    assert.equal(asked.n, n, 'no read is sent while one is in flight');
    await act(async () => { await sleep(120); });
    assert.ok(!html(m.host).includes('r-c1a2b-0') && !buttons(m.host).some((b) => b.textContent === 'Cancel'), html(m.host));
    assert.ok(html(m.host).includes('has not been read for a while'));
    const src = readFileSync(new URL('../src/screens/ResearchRun.tsx', import.meta.url), 'utf8');
    assert.ok(/RUN_POLL_MS = 5000/.test(src) && /RUN_STALE_MS = 15000/.test(src), 'the shipped timings: 5 s and 15 s');
  } finally { await m.unmount(); }
});

test('spec 138b P9 P1: a cancel that stopped its run but whose audit record failed is said so, not as a plain Cancelled', async () => {
  const sent: Request[] = [];
  const h = harness(() => ({ runs: [RUN] }), driving, sent, { n: 0 }, undefined, () => ({ request: 'aq-1-2', state: 'cancelled', run_id: 'r-c1a2b-0', audit: 'incomplete' }));
  const m = await mount(createElement(h.Front, { typed: '', c: driving }));
  try {
    await click(buttons(m.host).find((b) => b.textContent === 'Cancel')!);
    assert.equal(sent.length, 1);
    const note = all(m.host as never, (e) => e.className.split(' ').includes('research-note'))[0]!;
    assert.equal(note.textContent, 'Cancelled: the run stopped, but the daemon could not write the audit record of it.');
  } finally { await m.unmount(); }
});

test('spec 138b P9 P1: a running-list read that never settles is retired at its deadline, the rows go stale, and the next read repopulates', async (t) => {
  const sent: Request[] = [];
  const asked = { n: 0 };
  let hang = false;
  const h = harness(() => (hang ? new Promise(() => {}) : { runs: [RUN] }), driving, sent, asked);
  // Fake timers for the hook's own clocks (the shipped 5 s poll, 10 s deadline, 15 s stale time); promises settle as usual.
  t.mock.timers.enable({ apis: ['setTimeout'] });
  const flush = async () => { for (let i = 0; i < 5; i++) await Promise.resolve(); };
  const tick = async (ms: number) => { await act(async () => { t.mock.timers.tick(ms); await flush(); }); };
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(createElement(h.Front, { typed: '', c: driving })); await flush(); });
  try {
    assert.ok(html(host).includes('r-c1a2b-0'), html(host));
    assert.equal(asked.n, 1);
    hang = true;
    await tick(5000);
    assert.equal(asked.n, 2, 'the poll read goes out 5 s after the first settled, and never settles');
    await tick(9000);
    assert.ok(html(host).includes('r-c1a2b-0'), 'within its deadline the rows stay');
    assert.equal(asked.n, 2, 'no second read while one is in flight');
    // Past 10 s the stuck call is retired: the rows are marked stale (no Cancel), and the next read is scheduled.
    await tick(1000);
    assert.ok(!html(host).includes('r-c1a2b-0') && !buttons(host).some((b) => b.textContent === 'Cancel'), html(host));
    assert.ok(html(host).includes('did not answer the running list in time'));
    hang = false;
    await tick(5000);
    assert.equal(asked.n, 3, 'the next read went out');
    assert.ok(html(host).includes('r-c1a2b-0') && buttons(host).some((b) => b.textContent === 'Cancel'), 'and repopulated the rows');
    assert.ok(!html(host).includes('did not answer'), 'the stale notice goes');
  } finally {
    await act(async () => { root.unmount(); });
    doc.body.removeChild(host);
    t.mock.timers.reset();
  }
});

test('spec 138b P9 row 53: a new question needs the driver seat; a Cancel does not', async () => {
  const sent: Request[] = [];
  const reader: Conn = { ...driving, seat: undefined };
  const h = harness(() => ({ runs: [RUN] }), reader, sent);
  const m = await mount(createElement(h.Front, { typed: 'why?', c: reader }));
  try {
    const ask = buttons(m.host).find((b) => b.textContent === 'Research this')!;
    assert.notEqual(ask.getAttribute('disabled'), null, 'the button is disabled');
    await click(ask);
    assert.equal(sent.length, 0, 'nothing is asked without the seat');
    assert.ok(html(m.host).includes('needs the driver seat: press Drive here in the Work view'));
    await click(buttons(m.host).find((b) => b.textContent === 'Cancel')!);
    assert.deepEqual(sent, [{ what: 'research.cancel', arg: { run_id: 'r-c1a2b-0' } }]);
  } finally { await m.unmount(); }
});

test('spec 138b P9 row 53: a daemon without research_ask.topic or either new method gets the update notice in the same layout, and is not asked', async () => {
  const sent: Request[] = [];
  const now = harness(() => ({ runs: [] }), driving, sent);
  const shown = await mount(createElement(now.Front, { typed: 'q', c: driving }));
  const shape = layout(shown.host).map((c) => c.replace(/ ?notice research-hold/, ''));
  await shown.unmount();
  for (const lacking of [ASK_FEATURE, 'research.running', 'research.cancel']) {
    const old: Conn = { ...driving, methods: METHODS.filter((x) => x !== lacking) };
    const h = harness(() => ({ runs: [RUN] }), old, sent);
    const m = await mount(createElement(h.Front, { typed: 'q', c: old }));
    try {
      assert.equal(h.asked.n, 0, `${lacking}: not read`);
      const page = html(m.host);
      assert.ok(page.includes('This daemon must be updated to research from the app'), lacking);
      assert.equal(buttons(m.host).length, 0, `${lacking}: no control`);
      assert.deepEqual(layout(m.host), shape, `${lacking}: the same slot, rows and status line`);
    } finally { await m.unmount(); }
  }
  assert.equal(sent.length, 0);
  assert.match(researchCannot({ ...driving, methods: undefined }, false), /must be updated/);
  assert.match(researchCannot({ ...driving, grants: ['read'] }, false), /does not hold `request`/);
  assert.equal(researchCannot(driving, false), '');
});

test('spec 138b P9 row 53: the running list draws no topic, and a reply not of its shape is not drawn', async () => {
  const sent: Request[] = [];
  const h = harness(() => ({ runs: [{ ...RUN, topic: 'MARK-typed-topic', question: 'MARK-typed-topic' }] }), driving, sent);
  const m = await mount(createElement(h.Front, { typed: '', c: driving }));
  try {
    const page = html(m.host);
    assert.ok(page.includes('r-c1a2b-0') && !page.includes('MARK-typed-topic'), 'a topic the reply carried is never drawn');
    assertInert(page, 'the running research', false);
  } finally { await m.unmount(); }
  for (const bad of [{ runs: 'x' }, { runs: [{ ...RUN, run_id: '<b>x</b>' }] }, { runs: [{ ...RUN, label: 'Why do tides lag?' }] }, { runs: [{ ...RUN, state: 'done' }] }, { runs: [{ ...RUN, age_s: -1 }] }]) {
    assert.equal(runsOf(bad), null, JSON.stringify(bad));
  }
});

test('spec 138b P9: the Research front page draws Research this beside its search and the running research under it, and the Cancel keeps one width', () => {
  const src = readFileSync(new URL('../src/screens/Encyclopedia.tsx', import.meta.url), 'utf8');
  const search = src.indexOf('id="encq"');
  const ask = src.indexOf('<ResearchThis r={run}');
  const runs = src.indexOf('<RunningResearch r={run}');
  assert.ok(search > 0 && ask > search && runs > ask && src.slice(search, ask).includes('search-input'), 'beside the search, then the list');
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  for (const rule of [/\.research-this \{[^}]*height: 36px/, /\.research-hold \{[^}]*white-space: nowrap/, /\.running-research \.run-row \{[^}]*height: 44px/, /\.research-note \{[^}]*height: 1\.5em/, /\.running-research \.run-cancel \{[^}]*width: 9\.5em/]) assert.match(css, rule);
  const run = readFileSync(new URL('../src/screens/ResearchRun.tsx', import.meta.url), 'utf8');
  assert.ok(run.includes('className="btn push run-cancel"') && run.includes('<CancelRun key={run.runId}'), 'the Cancel has the reserved width and is keyed by its run');
});
