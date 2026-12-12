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
import { ASK_FEATURE, askRequest, cancelRequest, researchCannot, runsOf } from '../src/research.ts';
import type { Request } from '../src/requests.ts';
import type { Conn } from '../src/types.ts';
import { assertInert } from './hostile.ts';
import { all, click as press, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { ResearchThis, RunningResearch, useResearch } = await import('../src/screens/ResearchRun.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
/** The methods as the window is told them: the daemon's hello for a key holding `read` and `request`, renamed as the bridge does. */
const METHODS = ['owed.list', 'research.running', 'research.continue', 'research.ask', 'page.rebuild', 'page.dispute', 'research.cancel', ASK_FEATURE];
const driving: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request'], methods: METHODS, seat: { state: 'driving', holder: 'app:app-0a1b2c', since: '' }, epoch: 1 };
const RUN = { run_id: 'r-c1a2b-0', age_s: 125, state: 'running', label: 'Research in the workspace' };

/** A bridge whose running list answers `runs()`, as the app's bridge hands it over (escaped); `sent` keeps every request. */
function harness(runs: () => unknown, conn: Conn, sent: Request[], asked = { n: 0 }) {
  const raw = { kind: 'app', researchRunning: async () => { asked.n += 1; return runs(); } } as unknown as Bridge;
  const bridge = { ...raw, researchRunning: inertBridge(raw).researchRunning } as Bridge;
  const send = async (r: Request) => { sent.push(r); return { request: 'aq-1-1', state: 'queued' }; };
  function Front({ typed, c }: { typed: string; c: Conn }) {
    const r = useResearch(bridge, c, send);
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

test('spec 138b P9 row 53: Research this sends app.research_ask with the typed question alone, and Cancel sends the exact run id', async () => {
  const sent: Request[] = [];
  let runs: unknown[] = [];
  const h = harness(() => ({ mission_id: 'm1', runs }), driving, sent);
  const m = await mount(createElement(h.Front, { typed: '  why do  tides\nlag? ', c: driving }));
  try {
    assert.equal(h.asked.n, 1, 'the running list is read when shown');
    assert.ok(html(m.host).includes('No research is running.'));
    await click(buttons(m.host).find((b) => b.textContent === 'Research this')!);
    assert.deepEqual(sent, [{ what: 'research.ask', arg: { question: 'why do tides lag?' } }], 'the typed words, one line, and no `follows`');
    assert.equal(h.asked.n, 2, 'the list is read again after the question');
    runs = [RUN];
    await m.render(createElement(h.Front, { typed: '', c: { ...driving, epoch: 2 } }));
    const page = html(m.host);
    assert.ok(page.includes('Research in the workspace') && page.includes('running · started 2 min ago') && page.includes('r-c1a2b-0'), page);
    await click(buttons(m.host).find((b) => b.textContent === 'Cancel')!);
    assert.deepEqual(sent[1], { what: 'research.cancel', arg: { run_id: 'r-c1a2b-0' } }, 'the run id alone; no confirmation');
    assert.equal(sent.length, 2);
  } finally { await m.unmount(); }
  assert.equal(askRequest(' \n '), null);
  assert.equal(cancelRequest('../r-c1-0'), null);
  assert.equal(cancelRequest('r-cXY-1'), null);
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

test('spec 138b P9: the Research front page draws Research this beside its search and the running research under it', () => {
  const src = readFileSync(new URL('../src/screens/Encyclopedia.tsx', import.meta.url), 'utf8');
  const search = src.indexOf('id="encq"');
  const ask = src.indexOf('<ResearchThis r={run}');
  const runs = src.indexOf('<RunningResearch r={run}');
  assert.ok(search > 0 && ask > search && runs > ask && src.slice(search, ask).includes('search-input'), 'beside the search, then the list');
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  for (const rule of [/\.research-this \{[^}]*height: 36px/, /\.research-hold \{[^}]*white-space: nowrap/, /\.running-research \.run-row \{[^}]*height: 44px/, /\.research-note \{[^}]*height: 1\.5em/]) assert.match(css, rule);
});
