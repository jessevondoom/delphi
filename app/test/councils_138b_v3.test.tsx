// Spec 138b-A8 §19.6 (slice V3): Councils. The front page lists every Council across missions with its state and its ruling in one line;
// "New Council" opens one sheet (question, seats as badges, Council or Panel, the depth in plain words, the daemon's estimate, Start
// disabled until there is a question); a running Council shows each seat's badge, working dots and a progress note built from its step
// events, and the rounds; the ruling card shows the recommendation, each seat's stance, the minority report, "If you choose" for each
// option, the choose buttons and the deliberation folded, or where it was chosen first. Pure parts and static renders here; the sheet is
// also mounted in the small DOM of test/mount-dom.ts. The daemon's half is in crates/delphi-engine/src/app_councils.rs.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { fixtureBridge, inertBridge } from '../src/bridge.ts';
import {
  DEFAULT_SEATS, addable, chosenLine, councilsOf, estimateLine, estimateOf, ifYouChoose, isDefaultSeats, rowsFromState, rulingLine, seatProgress, tierOf,
} from '../src/councils.ts';
import type { Request } from '../src/requests.ts';
import type { Conn, Council as CouncilT, Envelope, Info, OState } from '../src/types.ts';
import { all, click as press, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
(doc as unknown as Record<string, unknown>).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Council, CouncilStart, councilStart, rowTag } = await import('../src/screens/Council.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const H = 'ab'.repeat(32);
const info: Info = {
  workspace: '~/w', workspace_name: 'w', version: '0.7.4', reduce_motion: false,
  roles: {
    orchestrator: { name: 'Athena', chassis: '•─•', face: '•─•' }, architect: { name: 'Daedalus', chassis: '•o•', face: '•o•' },
    'red-team': { name: 'Ares', chassis: '¬_¬', face: '¬_¬' }, strategist: { name: 'Odysseus', chassis: '•u•', face: '•u•' }, builder: { name: 'Hephaestus', chassis: '•=•', face: '•=•' },
  },
};
const SEATS = [{ role: 'architect', family: 'claude' }, { role: 'red-team', family: 'gemini' }, { role: 'strategist', family: 'openai' }];
const base: CouncilT = { task_id: 't_1', proposition: 'Queue or cron?', seats: SEATS, homogeneous: false, phase: 'round 1', stances: [], critiques: [], escalation: null, path: '', unresolved: [], options: [], synthesis: '', lenses: [], lens_note: '' };
const st = (councils: CouncilT[]): OState => ({ mission_id: 'm-now', agents: {}, nodes: {}, tasks: {}, councils });
const ctl: Conn = { connected: true, detail: '', paired: 'app-1', grants: ['read', 'control'], methods: ['council.start', 'council.follow', 'councils.list', 'council.estimate'], epoch: 1 };

test('spec 138b §19.6 item 1 (V3): the daemon\'s list is read row by row, a row of another shape left out, and its state said in plain words', () => {
  const rows = councilsOf({ councils: [
    { mission_id: 'm-1', current: true, task_id: 't_1', proposition: 'Q?', state: 'awaiting', phase: 'escalated', seats: ['architect', 7], started_ms: 5, ruling: 'split', minority: 2, options: 2, chosen: null },
    { mission_id: 'm-2', current: false, task_id: 't_2', proposition: 'R?', state: 'ruled', phase: 'escalated', seats: [], started_ms: 4, ruling: 'go', minority: 0, options: 2, chosen: { by: 'host', option: 'PROCEED', at_ms: 0 } },
    { mission_id: 'm-3', task_id: 't_3', proposition: 'S?', state: 'deciding' },
    { mission_id: '', task_id: 't_4', proposition: 'T?', state: 'running' },
  ] })!;
  assert.deepEqual(rows.map((r) => r.task_id), ['t_1', 't_2'], 'an unknown state or a missing mission is left out');
  assert.deepEqual(rows[0]!.seats, ['architect']);
  assert.equal(rowTag(rows[0]!).text, 'awaiting your choice');
  assert.equal(rowTag(rows[1]!).text, 'ruled · Chosen in a host session: PROCEED');
  assert.equal(councilsOf({ nope: 1 }), null);
  assert.equal(rowTag({ ...rows[0]!, state: 'running', phase: 'round 2' }).text, 'running · Round 2');
  // Without the daemon's list, the open mission's Councils, newest first, in the same terms.
  const fallback = rowsFromState(st([{ ...base, phase: 'verdict', decision: 'Use a queue.' }, { ...base, task_id: 't_2', phase: 'escalated', escalation: 'split', options: [['A', []], ['B', []]] }, { ...base, task_id: 't_3' }]));
  assert.deepEqual(fallback.map((r) => [r.task_id, r.state, r.ruling]), [['t_3', 'running', null], ['t_2', 'awaiting', 'split'], ['t_1', 'ruled', 'Use a queue.']]);
  assert.equal(rulingLine({ decision: '', synthesis: '\n  First line.\nSecond.', escalation: null }), 'First line.');
});

test('spec 138b §19.6 item 1 (V3): the front page lists every Council across missions, filters by state, and opens another mission\'s read-only', async () => {
  const listed = { councils: [
    { mission_id: 'm-now', current: true, task_id: 't_1', proposition: 'Here?', state: 'running', phase: 'round 1', seats: ['architect', 'red-team', 'strategist'], started_ms: 3, ruling: null, minority: 0, options: 0, chosen: null },
    { mission_id: 'm-old', current: false, task_id: 't_7', proposition: 'There?', state: 'ruled', phase: 'verdict', seats: ['architect'], started_ms: 2, ruling: 'Ship it.', minority: 1, options: 0, chosen: null },
  ] };
  const raw = { kind: 'app', councils: async () => listed } as unknown as Bridge;
  const bridge = { ...raw, councils: inertBridge(raw).councils } as Bridge;
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  try {
    await act(async () => { root.render(createElement(Council, { info, state: st([base]), events: [], light: false, pick: 0, bridge, conn: ctl, send: async () => ({}) })); await sleep(0); });
    const page = html(host as never);
    assert.ok(page.includes('Here?') && page.includes('There?') && page.includes('Mission: <span>m-old</span>'), page);
    assert.ok(page.includes('Ruling: <span>Ship it.</span>') && page.includes('1 minority report'));
    assert.ok(page.includes('>Running (1)</button>') && page.includes('>Ruled (1)</button>'));
    await act(async () => { press(all(host as never, (e) => e.tagName === 'button').find((b) => b.textContent === 'Ruled (1)')! as never); await sleep(0); });
    assert.ok(!html(host as never).includes('Here?') && html(host as never).includes('There?'), 'the filter keeps the ruled one');
    await act(async () => { press(find(host as never, (e) => e.tagName === 'button' && (e.textContent ?? '').includes('There?'))! as never); await sleep(0); });
    const other = html(host as never);
    assert.ok(other.includes('not the one this window shows') && !other.includes('Choose option'), 'another mission\'s Council is shown, not chosen, here');
  } finally { await act(async () => { root.unmount(); }); doc.body.removeChild(host); }
});

test('spec 138b §19.6 item 2 (V3): Start sends the typed question, the depth as a tier and the seats only when they are not the default', () => {
  assert.deepEqual(councilStart('Q?', '', [...DEFAULT_SEATS].reverse()), { what: 'council.start', arg: { proposition: 'Q?' } }, 'the default seats in any order send none');
  assert.deepEqual(councilStart('Q?', 'frontier', ['architect', 'builder', 'red-team']), { what: 'council.start', arg: { proposition: 'Q?', tier: 'frontier', seats: ['architect', 'builder', 'red-team'] } });
  for (const bad of [['architect', 'red-team'], ['a', 'a', 'b'], ['a', 'b', 'C'], ['a', 'b', 'c', 'd', 'e', 'f']]) assert.equal(councilStart('Q?', '', bad), null, bad.join());
  assert.equal(councilStart('  ', '', [...DEFAULT_SEATS]), null);
  assert.deepEqual([tierOf('quicker'), tierOf('usual'), tierOf('deeper')], ['fast', '', 'frontier']);
  assert.ok(isDefaultSeats(['strategist', 'architect', 'red-team']) && !isDefaultSeats(['architect', 'red-team', 'builder']));
  assert.deepEqual(addable(Object.keys(info.roles), [...DEFAULT_SEATS]), ['builder'], 'never the orchestrator, never a seated role');
  const e = estimateOf({ low: 62_000, high: 96_000, cap: 400_000, source: 'measured 2026-11-07, small samples' })!;
  assert.equal(estimateLine(e), 'Estimated: ~62k–96k input tokens for two rounds (measured 2026-11-07, small samples); the Council token ceiling is 400k');
  assert.equal(estimateOf({ low: 5, high: 2 }), null, 'a range that runs backwards is not one');
  assert.equal(estimateOf({ low: '5', high: 9 }), null);
});

test('spec 138b §19.6 item 2 (V3): the sheet, drawn: the default seats, Panel not startable here, the estimate, and Start off until there is a question', () => {
  const sheet = renderToStaticMarkup(createElement(CouncilStart, { conn: ctl, send: async () => ({}), info }));
  for (const name of ['Daedalus', 'Ares', 'Odysseus']) assert.ok(sheet.includes(name), name);
  assert.ok(/<button[^>]*disabled=""[^>]*>Start<\/button>/.test(sheet), 'Start waits for a question');
  assert.ok(/aria-label="Remove the Daedalus seat" disabled=""/.test(sheet), 'three seats is the least');
  assert.ok(/<button[^>]*disabled=""[^>]*title="A Panel runs on a host&#x27;s own seats[^"]*"[^>]*>Panel<\/button>/.test(sheet), sheet);
  assert.ok(sheet.includes('>Quicker</button>') && sheet.includes('>Usual</button>') && sheet.includes('>Deeper</button>'));
  assert.ok(sheet.includes('aria-pressed="true">Usual</button>'), 'Usual is the default depth');
});

test('spec 138b §19.6 item 2 (V3): mounted, the sheet asks the daemon for an estimate, adds a seat, and Start sends one council.start with it', async () => {
  const sent: Request[] = [];
  const asked: unknown[] = [];
  const bridge = { kind: 'app', councilEstimate: async (seats?: readonly string[] | null) => { asked.push(seats ?? null); return { low: 60_000, high: 90_000, cap: null, source: 's' }; } } as unknown as Bridge;
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  let started = 0;
  try {
    await act(async () => { root.render(createElement(CouncilStart, { conn: ctl, send: async (r: Request) => { sent.push(r); return {}; }, info, bridge, onStarted: () => { started += 1; } })); await sleep(0); });
    assert.deepEqual(asked, [null], 'the default seats are asked as none');
    assert.ok(html(host as never).includes('Estimated: ~60k–90k input tokens'));
    const btn = (t: string) => all(host as never, (e) => e.tagName === 'button').find((b) => b.textContent === t)!;
    await act(async () => { press(btn('+ Add seat') as never); await sleep(0); });
    await act(async () => { press(btn('Hephaestus') as never); await sleep(0); });
    assert.deepEqual(asked[1], ['architect', 'red-team', 'strategist', 'builder'], 'asked again for the seats shown');
    const box = find(host as never, (e) => e.tagName === 'textarea')!;
    await act(async () => { Object.assign(box, { value: 'Queue or cron?' }); dispatch(box, 'input'); await sleep(0); });
    await act(async () => { press(btn('Deeper') as never); await sleep(0); });
    await act(async () => { press(btn('Start') as never); await sleep(0); });
    assert.deepEqual(sent, [{ what: 'council.start', arg: { proposition: 'Queue or cron?', tier: 'frontier', seats: ['architect', 'red-team', 'strategist', 'builder'] } }]);
    assert.equal(started, 1, 'Start is the one confirmation');
  } finally { await act(async () => { root.unmount(); }); doc.body.removeChild(host); }
});

const step = (role: string, file: string, at: string): Envelope => ({ type: 'agent.block.complete', timestamp: at, task_id: 't_1', agent: role, payload: { block: { type: 'tool_call', name: 'read_file', arguments: { path: `specs/${file}` } } } });

test('spec 138b §19.6 item 3 (V3): a running Council shows each seat working with a note built from its own step events, and the rounds', () => {
  const events: Envelope[] = [
    step('architect', '138b.md', '2026-12-14T10:00:00Z'), step('architect', 'queue.rs', '2026-12-14T10:00:01Z'), step('red-team', 'cron.rs', '2026-12-14T10:00:02Z'),
    { type: 'council.stance', timestamp: '2026-12-14T10:00:03Z', task_id: 't_1', payload: { role: 'strategist', status: 'answered', text: 'SEALED-WORDS' } },
  ];
  const c: CouncilT = { ...base, stances: [{ role: 'strategist', answered: true, text: '' }] };
  assert.equal(seatProgress(events, c, 'architect'), 'Round 1: reading 138b.md and queue.rs; 2 tool calls so far');
  assert.equal(seatProgress(events, c, 'red-team'), 'Round 1: reading cron.rs; 1 tool call so far');
  assert.equal(seatProgress(events, c, 'strategist'), 'Round 1 stance in; sealed until every seat has answered');
  const page = renderToStaticMarkup(createElement(Council, { info, state: st([c]), events, light: false, pick: 0, view: 'detail' }));
  assert.ok(!page.includes('SEALED-WORDS'), 'a blind round keeps its words sealed');
  assert.equal((page.match(/class="wdots moving push" role="status" aria-label="(Daedalus|Ares) is working"/g) ?? []).length, 2, page);
  assert.ok(page.includes('Round 1 in') && page.includes('Round 1 (Blind stances) · 1 of 3 submitted') && page.includes('Round 2 (Cross-examination) · 0 of 3 submitted'));
  assert.ok(page.includes('EPHEMERAL LIVE VIEW'));
  // Reduce motion: the dots are drawn still (spec 138a AC-9).
  const still = renderToStaticMarkup(createElement(Council, { info, state: st([c]), events, light: false, pick: 0, view: 'detail', still: true }));
  assert.ok(!still.includes('wdots moving') && still.includes('class="wdots push"'));
});

test('spec 138b §19.6 item 4 (V3): the ruling card: recommendation, stances, the minority report, "If you choose" for each option, choose buttons, deliberation folded', () => {
  const ruled: CouncilT = {
    ...base, phase: 'escalated', escalation: 'the Round 2 recommendations conflict', verdict_blake3: H, path: 'missions/m/councils/001-x.md',
    stances: SEATS.map((s) => ({ role: s.role, answered: true, text: `R1-${s.role}` })),
    critiques: [{ role: 'red-team', recommendation: 'block', concur: false, findings: [], text: 'R2-red' }],
    unresolved: [['P1', 'red-team', 'Retries are not idempotent.']], options: [['PROCEED', ['architect']], ['BLOCK', ['red-team']]],
    next: [['PROCEED', 'builder', 'Build the queue.'], ['BLOCK', 'architect', 'Write the retry spec.']],
  };
  const page = renderToStaticMarkup(createElement(Council, { info, state: st([ruled]), events: [], light: false, pick: 0, view: 'detail', conn: ctl, send: async () => ({}) }));
  assert.ok(page.includes('AWAITING YOUR CHOICE') && page.includes('the Round 2 recommendations conflict'));
  assert.ok(page.includes('Recommends block') && page.includes('dissents (see the minority report)'));
  assert.ok(page.includes('Verbatim Minority Report') && page.includes('Retries are not idempotent.'));
  assert.ok(page.includes('If you choose option 1 (<span>PROCEED</span>):</strong> <span>builder: Build the queue.</span>'), page);
  assert.ok(page.includes('If you choose option 2 (<span>BLOCK</span>):'));
  assert.deepEqual([...page.matchAll(/<button[^>]*>(Choose option \d)<\/button>/g)].map((m) => m[1]), ['Choose option 1', 'Choose option 2']);
  assert.ok(/<details class="card deliberation"><summary>Read the deliberation \(Round 1 &amp; Round 2\)<\/summary>/.test(page), 'folded');
  assert.ok(page.indexOf('<details') < page.indexOf('R1-architect'), 'the rounds sit inside the fold');
  assert.deepEqual(ifYouChoose({ options: [['X', []]], next: [] }), [{ label: 'X', then: 'the ruling recorded no next steps for this option' }]);
  // Chosen first in a host session: that, and no buttons (the first choice wins, by the record's check).
  const chosen = renderToStaticMarkup(createElement(Council, { info, state: st([{ ...ruled, chosen: { by: 'host', option: 'BLOCK', at_ms: Date.UTC(2026, 11, 14, 9, 14) } }]), events: [], light: false, pick: 0, view: 'detail', conn: ctl, send: async () => ({}) }));
  assert.ok(chosen.includes('Chosen in a host session at 09:14: BLOCK') && !chosen.includes('Choose option') && chosen.includes('>CHOSEN<'), chosen);
  assert.equal(chosenLine({ by: 'console', option: '', at_ms: 0 }), 'Next steps started in the console');
});

test('spec 138b §19.6 (V3): the sample bridge and the app bridge both read the Councils and the estimate, and Chat opens the sheet', async () => {
  const b = await fixtureBridge();
  assert.ok(councilsOf(await b.councils()) !== null);
  assert.ok(estimateOf(await b.councilEstimate(null)) !== null);
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
  assert.match(src('bridge-app.ts'), /councils: \(mission\) => invoke<unknown>\('work_read', \{ what: 'councils', arg: mission \? \{ mission \} : \{\} \}\)/);
  assert.match(src('App.tsx'), /onCouncil=\{\(\) => \{ setCouncilSheet\(true\); setCouncilView\('front'\); setCouncilOpened\(null\); update\(\{ screen: 'council' \}\); \}\}/);
  assert.match(src('screens/Work.tsx'), /\{onCouncil && <button type="button" className="btn small" onClick=\{onCouncil\}>New Council<\/button>\}/);
});
