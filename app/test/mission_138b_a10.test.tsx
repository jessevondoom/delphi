// Spec 138b §21.2 item 1 (A10-S1): the window holds the mission it drew, names it in every read and act that concerns a mission, and
// leaves out the events of any other. The whole window is mounted here, over a daemon whose open mission changes under it.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import React, { act } from 'react';
import { fixtureInfo, inMission, type Bridge } from '../src/bridge.ts';
import { LiveText, LIVE_MAX } from '../src/live.ts';
import { heldEvents, missionGone, showsEvent } from '../src/mission.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { reviewArg } from '../src/review.ts';
import type { Envelope, OState } from '../src/types.ts';
import { click, find, html, installDom } from './mount-dom.ts';

const H = 'a'.repeat(64);
const ev = (type: string, mission_id: string, payload: Record<string, unknown> = {}, task_id?: string): Envelope => ({ type, mission_id, task_id, timestamp: '2026-12-23T10:00:00Z', payload });

test('spec 138b A10 a bridge in a mission names it in every read and act that concerns one, and in nothing else', async () => {
  const calls: [string, unknown[]][] = [];
  const raw = new Proxy({ kind: 'app' } as Record<string, unknown>, { get: (t, k) => t[k as string] });
  for (const k of ['state', 'snapshot', 'session', 'usage', 'owed', 'settings', 'researchRunning', 'councils', 'workRead', 'workAct', 'privy', 'request', 'nonce', 'guardRearm', 'info', 'org']) raw[k] = async (...a: unknown[]) => { calls.push([k, a]); };
  const b = inMission({ ...raw } as unknown as Bridge, 'm-drawn');
  const sent = async (p: Promise<unknown>) => { await p; return calls.pop(); };
  for (const k of ['state', 'snapshot', 'session', 'usage', 'owed', 'settings', 'researchRunning', 'councils'] as const) assert.deepEqual(await sent(b[k]!()), [k, ['m-drawn']]);
  for (const w of ['handoffs', 'missions', 'timeline'] as const) assert.deepEqual(await sent(b.workRead(w)), ['workRead', [w, { mission: 'm-drawn' }]]);
  assert.deepEqual(await sent(b.workRead('context', { full: true })), ['workRead', ['context', { mission: 'm-drawn', full: true }]]);
  assert.deepEqual(await sent(b.workRead('handoff', { id: 'ho_host_abcdefgh' })), ['workRead', ['handoff', { mission: 'm-drawn', id: 'ho_host_abcdefgh' }]]);
  for (const w of ['rules', 'held'] as const) assert.deepEqual(await sent(b.workRead(w)), ['workRead', [w, undefined]], 'lessons and held research are the workspace\'s');
  for (const [what, arg] of [['task.submit', { prompt: 'go' }], ['council.start', { proposition: 'Ship?' }], ['council.follow', { council_id: 't_0001' }], ['research.ask', { topic: 'tides' }], ['research.continue', { topic_id: 'tides' }], ['research.cancel', { run_id: 'r-c1-0' }], ['task.cancel', { task_id: 't_0001' }]] as const) {
    assert.deepEqual(await sent(b.request(what, arg)), ['request', [what, { mission: 'm-drawn', ...arg }]]);
  }
  for (const [what, arg] of [['task.cancel', { all: true }], ['page.rebuild', { slug: 'tides' }]] as const) {
    assert.deepEqual(await sent(b.request(what, arg)), ['request', [what, arg]], `${what} names no mission`);
  }
  assert.deepEqual(await sent(b.workAct({ act: 'resume', handoff_id: 'ho_host_abcdefgh', payload_blake3: H, nonce: 'n' })), ['workAct', [{ mission_id: 'm-drawn', act: 'resume', handoff_id: 'ho_host_abcdefgh', payload_blake3: H, nonce: 'n' }]]);
  // A provisional decision's Keep and Revert, as `reviewArg` builds them (Review.tsx), and the History's private read.
  for (const r of ['ratified', 'rejected'] as const) {
    const review = reviewArg('dec_a', H, r, 'a note', 'n')!;
    assert.deepEqual(await sent(b.workAct(review)), ['workAct', [{ mission_id: 'm-drawn', ...review }]]);
  }
  assert.deepEqual(await sent(b.privy('history')), ['privy', ['history', 'm-drawn']]);
  assert.deepEqual(await sent(b.privy('notes', 'm-card')), ['privy', ['notes', 'm-card']]);
  // The answers about the workspace's rules, lessons and held research name no mission.
  for (const arg of [{ act: 'retro_reject', ref: 'm-1/r1' }, { act: 'pending_discard', entry_id: 'he-0123456789abcdef01234567' }, { act: 'pending_pass' }] as const) assert.deepEqual(await sent(b.workAct(arg)), ['workAct', [arg]]);
  const opened = { act: 'open_mission', mission_id: 'm-picked', payload_blake3: H, nonce: 'n' } as const;
  assert.deepEqual(await sent(b.workAct(opened)), ['workAct', [opened]], 'an act that names its own mission keeps it');
  for (const id of ['council:t_0001', 'handoff:ho_host_abcdefgh', 'provisional:dec_a']) {
    assert.deepEqual(await sent(b.nonce({ id, hash: H })), ['nonce', [{ mission: 'm-drawn', id, hash: H }]]);
    assert.deepEqual(await sent(b.guardRearm({ id, hash: H })), ['guardRearm', [{ mission: 'm-drawn', id, hash: H }]]);
  }
  for (const item of [{ id: 'ap_1', hash: H }, { id: 'raised:rd_1', hash: H, of: 'decision', mission: 'm-card' }, { form: 'settings' }] as const) assert.deepEqual(await sent(b.nonce(item)), ['nonce', [item]], 'a card goes to its own mission');
  assert.deepEqual(await sent(b.info()), ['info', []]);
  // In a project's mission, an act that starts work names the project beside it, and so do the reads the daemon holds to it (§21.2).
  const p = 'f'.repeat(32);
  const of = inMission({ ...raw } as unknown as Bridge, 'm-drawn', { project: p });
  for (const what of ['task.submit', 'council.start', 'council.follow', 'research.ask', 'research.continue'] as const) assert.deepEqual(await sent(of.request(what, { topic: 'x' })), ['request', [what, { mission: 'm-drawn', project_id: p, topic: 'x' }]]);
  for (const what of ['task.cancel', 'research.cancel'] as const) assert.deepEqual(await sent(of.request(what, { task_id: 't_1' })), ['request', [what, { mission: 'm-drawn', task_id: 't_1' }]], 'a stop goes to its mission');
  for (const w of ['handoffs', 'handoff', 'context', 'missions', 'timeline'] as const) assert.deepEqual(await sent(of.workRead(w)), ['workRead', [w, { mission: 'm-drawn', project_id: p }]]);
  assert.deepEqual(await sent(of.workAct({ act: 'new_session', mission_id: 'm-drawn', payload_blake3: H, nonce: 'n' })), ['workAct', [{ project_id: p, act: 'new_session', mission_id: 'm-drawn', payload_blake3: H, nonce: 'n' }]]);
  assert.deepEqual(await sent(of.workAct({ act: 'recovery_pause', mission_id: 'm-drawn' })), ['workAct', [{ act: 'recovery_pause', mission_id: 'm-drawn' }]]);
  // A conversation of no project, where the workspace has some: nothing new is started in it; a stop still goes.
  const ro = inMission({ ...raw } as unknown as Bridge, 'm-drawn', { project: p, readOnly: 'no_project' });
  await assert.rejects(ro.request('task.submit', { prompt: 'go' }), /belongs to no project, so it is read only/);
  await assert.rejects(ro.workAct({ act: 'new_session', mission_id: 'm-drawn', payload_blake3: H, nonce: 'n' }), /read only/);
  assert.deepEqual(await sent(ro.request('task.cancel', { task_id: 't_0001' })), ['request', ['task.cancel', { mission: 'm-drawn', task_id: 't_0001' }]]);
  // Its lists are the open project's: History and the missions beside it, the handoffs of the project alone; what it was told is its own.
  for (const w of ['missions', 'timeline'] as const) assert.deepEqual(await sent(ro.workRead(w)), ['workRead', [w, { mission: 'm-drawn', project_id: p }]]);
  for (const w of ['handoffs', 'handoff'] as const) assert.deepEqual(await sent(ro.workRead(w)), ['workRead', [w, { project_id: p }]]);
  assert.deepEqual(await sent(ro.workRead('context')), ['workRead', ['context', { mission: 'm-drawn' }]]);
  // One started outside the app is of the project, and only read.
  const outside = inMission({ ...raw } as unknown as Bridge, 'm-drawn', { project: p, readOnly: 'outside_app' });
  await assert.rejects(outside.request('task.submit', { prompt: 'go' }), /^Error: This conversation was started outside the app, so it is read only here\. Start a new one to go on\.$/);
  assert.deepEqual(await sent(outside.workRead('handoffs')), ['workRead', ['handoffs', { mission: 'm-drawn', project_id: p }]]);
  // A key that may only read has no conversation open: the project is named alone, and nothing is asked without one.
  const reads = inMission({ ...raw } as unknown as Bridge, '', { project: p, readOnly: 'no_control', key: 'app-0a1b2c' });
  for (const w of ['missions', 'timeline', 'handoffs', 'handoff'] as const) assert.deepEqual(await sent(reads.workRead(w)), ['workRead', [w, { project_id: p }]]);
  await assert.rejects(reads.request('task.submit', { prompt: 'go' }), /delphi app grant 'app-0a1b2c' control/);
  const none = { ...raw } as unknown as Bridge;
  assert.equal(inMission(none, ''), none, 'with nothing drawn there is nothing to name');
});

/** Every call of the bridge and every act, and who names its mission. A call or act that is not here fails the test below: say which it is. */
const NAMED = {
  /** `inMission` names the mission drawn. */
  drawn: ['state', 'snapshot', 'session', 'usage', 'owed', 'settings', 'researchRunning', 'councils', 'privy'],
  /** `inMission` names it for some words, checked by the test above: the rest are the workspace's. */
  byWord: ['request', 'workRead', 'workAct', 'nonce', 'guardRearm'],
  /** The argument names it: the card's own mission, or the one the screen was drawn in. */
  own: ['answer', 'decision', 'decide', 'exportMission', 'pin', 'kbSave'],
  /** The workspace's, the home's or the window's: no mission. */
  none: ['info', 'cached', 'needs', 'daemons', 'projects', 'openProject', 'showProject', 'stopEverything', 'subscribe', 'onMove', 'exportPage', 'print', 'reveal', 'open', 'openUrl', 'openAsk', 'kb', 'ency', 'approvals', 'sourceCards', 'sourcesBlocked', 'sourceClaims', 'notify', 'connectPlan', 'connectRun', 'connectStatus', 'org', 'councilEstimate', 'ratifyPreview', 'ratifyApply', 'marks', 'saveMarks'],
} as const;
const ACTS = {
  drawn: ['resume', 'decisions_review'],
  own: ['new_session', 'open_mission', 'recovery_resume', 'recovery_pause'],
  none: ['retro_accept', 'retro_reject', 'lesson_unteach', 'lesson_teach', 'pending_ratify', 'pending_discard', 'pending_pass'],
} as const;

test('spec 138b A10 every call of the bridge and every act says who names its mission', () => {
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
  const body = src('bridge.ts').split('export interface Bridge {')[1]!.split('\n}\n')[0]!;
  const calls = [...body.matchAll(/^  (\w+)\??\(/gm)].map((m) => m[1]!);
  assert.deepEqual([...calls].sort(), Object.values(NAMED).flat().sort());
  const acts = new Set([...['sessions.ts', 'lessons.ts', 'review.ts', 'restart.ts'].map(src).join('\n').matchAll(/\bact: '(\w+)'/g)].map((m) => m[1]!));
  assert.deepEqual([...acts].sort(), Object.values(ACTS).flat().sort());
});

test('spec 138b A10 events of a mission the window is not showing are left out; the app\'s own request records stay', () => {
  assert.equal(showsEvent(ev('task.created', 'm-drawn'), 'm-drawn'), true);
  assert.equal(showsEvent(ev('task.created', 'm-other'), 'm-drawn'), false);
  assert.equal(showsEvent(ev('app.request', 'm-other'), 'm-drawn'), true, 'written to the daemon\'s own mission, whatever mission the act named');
  assert.equal(showsEvent(ev('task.created', 'm-other'), null), true, 'before anything is drawn there is no mission to compare');
  const held = [ev('task.created', 'm-other'), ev('app.request', 'm-other'), ev('app.request', 'm-drawn')];
  assert.deepEqual(heldEvents(held, [ev('task.created', 'm-drawn')], 'm-drawn').map((e) => `${e.type} ${e.mission_id}`), ['app.request m-other', 'task.created m-drawn']);
  assert.equal(missionGone(new Error('the daemon refused (-32004): no mission has that id')), true);
  assert.equal(missionGone(new Error('not connected to the daemon')), false);
});

/** The whole window over a daemon that answers for the mission named, or for `daemon.open` when none is, once it has drawn. */
async function mounted(opts: { hold?: Promise<void>; cached?: string } = {}) {
  const doc = installDom();
  const g = globalThis as unknown as { window: Record<string, unknown>; localStorage?: unknown };
  const calls: { cmd: string; args: Record<string, unknown> }[] = [];
  const handlers = new Map<string, (e: { payload: unknown }) => void>();
  const callbacks = new Map<number, (e: { payload: unknown }) => void>();
  const daemon = { open: 'm-drawn', refuseNamed: false, down: false };
  const task = (id: string, prompt: string) => ({ id, flow: 'scout', prompt, status: 'running', started_ms: 1, ended_ms: null });
  const stateOf = (mission: string) => ({ mission_id: mission, tasks: { t_0001: task('t_0001', `prompt of ${mission}`) }, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [] });
  const reply = (cmd: string, args: Record<string, unknown>): unknown => {
    const mission = (args.mission as string | undefined) ?? daemon.open;
    if (cmd === 'plugin:event|listen') { handlers.set(args.event as string, callbacks.get(args.handler as number)!); return 1; }
    if (cmd === 'info') return fixtureInfo();
    if (cmd === 'conn') return { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'control'], methods: ['missions.list', 'mission.open', 'session.new', 'owed.list', 'task.submit'] };
    if (cmd === 'state') {
      if (daemon.down) throw new Error('not connected to the daemon');
      if (args.mission && daemon.refuseNamed) throw new Error('the daemon refused (-32004): no mission has that id');
      return stateOf(mission);
    }
    if (cmd === 'projects') return { lines: [{ key: 'h1/p1', hash: 'h1', project: 'p1', kind: 'project', name: 'w', under: null, waiting: 0, status: null, reason: null, running: true }], more: 0, last: { key: 'h1/p1', name: 'w' }, held: true, current: null };
    if (cmd === 'open_project') return { hash: 'h1', project: 'p1', mission: daemon.open, cards_only: false, unpaired: false };
    if (cmd === 'show_project') return true;
    if (cmd === 'cached' && opts.cached) return { state: stateOf(opts.cached), snapshot: { events: [] }, approvals: [], cached: true };
    if (cmd === 'snapshot') return { events: [ev('task.created', mission, { prompt: `prompt of ${mission}` }, 't_0001')] };
    if (cmd === 'work_read' && args.what === 'missions') {
      const at = (args.arg as { mission?: string }).mission ?? daemon.open;
      return { mission_id: at, session_id: 's-1', session_blake3: H, missions: ['m-drawn', 'm-picked'].map((id) => ({ mission_id: id, last_active: '2026-12-23T10:00:00Z', open: true, held: false, current: id === at, mission_blake3: H, project_id: 'p1' })) };
    }
    if (cmd === 'nonce' || cmd === 'guard_rearm') return 'n1';
    if (cmd === 'work_act') { daemon.open = (args.arg as { mission_id: string }).mission_id; return { mission_id: daemon.open }; }
    if (cmd === 'request') return { request: 'rq_1', state: 'done' };
    if (cmd === 'approvals') return [];
    if (cmd === 'daemons') return { held: false, current: 'h1', app_version: '0.7.6', daemons: [{ hash: 'h1', state: 'running', answers: true, workspace_name: 'w', workspace: '/w', home: '/h', version: '0.7.6', pid: 1, started: '', summary: null }] };
    if (cmd === 'plugin:event|unlisten') return null;
    if (cmd === 'needs') return { cards: 0, not_checked: 0 };
    throw new Error('not served here');
  };
  g.window.__TAURI_INTERNALS__ = {
    transformCallback: (cb: (e: { payload: unknown }) => void) => { const id = callbacks.size + 1; callbacks.set(id, cb); return id; },
    invoke: async (cmd: string, args: Record<string, unknown> = {}) => { calls.push({ cmd, args }); if (cmd === 'state') await opts.hold; return reply(cmd, args); },
  };
  g.window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  const { createRoot } = await import('react-dom/client');
  const { App } = await import('../src/App.tsx');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const settle = (ms = 40) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });
  await act(async () => { root.render(<App />); });
  await settle(120);
  const stop = async () => {
    await act(async () => { root.unmount(); });
    await settle(10);
    delete g.window.__TAURI_INTERNALS__;
  };
  return { host, calls, handlers, daemon, settle, stop };
}

test('spec 138b AC-A10-2 a turn typed in one mission is sent to it after the daemon\'s open mission changed, and the other mission\'s events are not drawn', async () => {
  const { host, calls, handlers, daemon, settle, stop } = await mounted();
  assert.match(html(host), /prompt of m-drawn/);

  // Another window, or the console, opens another mission; its events reach this window.
  daemon.open = 'm-other';
  calls.length = 0;
  await act(async () => { handlers.get('delphi://events')!({ payload: { daemon: 'h1', events: [ev('task.created', 'm-other', { prompt: 'prompt of m-other' }, 't_0009'), ev('task.created', 'm-drawn', { prompt: 'a second one' }, 't_0002')] } }); });
  await settle(400);
  assert.ok(calls.some((c) => c.cmd === 'state'), 'the state was read again');
  for (const c of calls.filter((x) => ['state', 'snapshot', 'session', 'usage', 'owed'].includes(x.cmd))) assert.equal(c.args.mission, 'm-drawn', `${c.cmd} names the mission drawn`);
  assert.doesNotMatch(html(host), /m-other/);

  const box = find(host, (e) => e.tagName === 'textarea')!;
  assert.ok(box, html(host).slice(0, 2000));
  const props = Object.entries(box).find(([k]) => k.startsWith('__reactProps'))![1] as { onChange: (e: unknown) => void; onKeyDown: (e: unknown) => void };
  await act(async () => { props.onChange({ target: { value: 'carry on' }, currentTarget: { value: 'carry on' } }); });
  calls.length = 0;
  const now = Object.entries(box).find(([k]) => k.startsWith('__reactProps'))![1] as typeof props;
  await act(async () => { now.onKeyDown({ key: 'Enter', metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, nativeEvent: { isComposing: false }, preventDefault() {}, stopPropagation() {} }); });
  await settle();
  const turn = calls.find((c) => c.cmd === 'request');
  assert.deepEqual([turn?.args.what, (turn?.args.arg as { mission?: string } | undefined)?.mission], ['task.submit', 'm-drawn']);

  // The mission is gone from the daemon: the project is opened again, and the window draws the mission it names from then on.
  daemon.refuseNamed = true;
  await act(async () => { handlers.get('delphi://resync')!({ payload: null }); });
  await settle(60);
  daemon.refuseNamed = false;
  assert.match(html(host), /prompt of m-other/);
  calls.length = 0;
  await act(async () => { handlers.get('delphi://focus')!({ payload: null }); });
  await settle(60);
  for (const c of calls.filter((x) => ['state', 'snapshot'].includes(x.cmd))) assert.equal(c.args.mission, 'm-other');
  await stop();
});

test('spec 138b A10 a mission reopened here is the one the window shows from then on, and not before', async () => {
  const store = new Map([['delphi.prefs.v1', JSON.stringify({ ...DEFAULTS, screen: 'missions' })]]);
  const g = globalThis as unknown as { localStorage?: unknown };
  const before = Object.getOwnPropertyDescriptor(g, 'localStorage');
  Object.defineProperty(g, 'localStorage', { configurable: true, value: { getItem: (k: string) => store.get(k) ?? null, setItem: (k: string, v: string) => { store.set(k, v); }, removeItem: (k: string) => { store.delete(k); } } });
  try {
    const { host, calls, daemon, settle, stop } = await mounted();
    const row = find(host, (e) => e.tagName === 'button' && e.textContent === 'Choose')!;
    assert.ok(row, html(host).slice(0, 3000));
    await act(async () => { click(row); });
    await settle(700);
    assert.ok(calls.filter((c) => c.cmd === 'state').every((c) => c.args.mission !== 'm-picked'), 'choosing a row picks nothing');
    calls.length = 0;
    await act(async () => { click(find(host, (e) => e.tagName === 'button' && e.textContent === 'Reopen this mission here')!); });
    await settle(60);
    assert.equal(daemon.open, 'm-picked');
    const reads = calls.filter((c) => ['state', 'snapshot'].includes(c.cmd));
    assert.deepEqual(reads.map((c) => c.args.mission), ['m-picked', 'm-picked']);
    assert.equal((calls.filter((c) => c.cmd === 'work_read' && c.args.what === 'missions').pop()?.args.arg as { mission?: string }).mission, 'm-picked', 'the screens read again in it');
    await stop();
  } finally {
    if (before) Object.defineProperty(g, 'localStorage', before); else delete g.localStorage;
  }
});

test('spec 151 AC-A6-3 (§15.1): Refresh reads the mission on the screen again, not the one the daemon has open, and starts nothing', async () => {
  const { host, calls, daemon, settle, stop } = await mounted();
  const button = (is: (t: string) => boolean) => find(host, (e) => e.tagName === 'button' && is(e.textContent))!;
  // The small DOM lays nothing out; the popover asks where its button is.
  Object.assign(button((t) => t === 'Connected'), { getBoundingClientRect: () => ({ bottom: 41, right: 1000 }) });
  await act(async () => { click(button((t) => t === 'Connected')); });
  // The daemon opens another mission meanwhile; the window has heard nothing of it.
  daemon.open = 'm-other';
  calls.length = 0;
  await act(async () => { click(button((t) => t === 'Refresh')); });
  await settle(120);
  for (const cmd of ['state', 'snapshot']) {
    const of = calls.filter((c) => c.cmd === cmd);
    assert.deepEqual(of.map((c) => c.args.mission), ['m-drawn'], `${cmd} is read once, for the mission drawn`);
  }
  const READS = ['info', 'state', 'snapshot', 'session', 'approvals', 'source_cards', 'sources_blocked', 'usage', 'owed', 'work_read', 'needs'];
  assert.deepEqual([...new Set(calls.map((c) => c.cmd))].filter((c) => !READS.includes(c)), [], 'it only reads: no request, no act, no pick, no start');
  assert.match(html(host), /prompt of m-drawn/);
  assert.doesNotMatch(html(host), /m-other|Updating…/);
  // A read that fails is said, and what is drawn stays.
  daemon.down = true;
  await act(async () => { click(button((t) => t === 'Refresh')); });
  await settle(120);
  assert.match(html(host), /Connected · couldn't refresh|Connected · couldn&#x27;t refresh/);
  assert.match(html(host), /prompt of m-drawn/);
  daemon.down = false;
  await act(async () => { click(button((t) => t === 'Refresh')); });
  await settle(120);
  assert.doesNotMatch(html(host), /refresh<|refresh,|t refresh/);
  await stop();
});

// ---- Spec 138b §22.1 item 1 (A10-S1b, AC-A10-9): live reply text names its mission ----

const frame = (mission_id: string | null, spans: Record<string, string>) => ({ frame_from: 1, frame_to: 1, ...(mission_id ? { mission_id } : {}), spans: Object.fromEntries(Object.entries(spans).map(([k, text]) => [k, { text, thinking: '' }])) });
const node = (mission: string, id: string, task: string) => ev('dag.node.added', mission, { node_id: id, role: 'scout', depth: 0 }, task);
const read = (mission_id: string, nodes: Record<string, string> = {}): OState => ({ mission_id, agents: {}, councils: [], tasks: {}, nodes: Object.fromEntries(Object.entries(nodes).map(([id, task_id]) => [id, { id, role: 'scout', parent: null, depth: 0, task_id, state: 'running', started_ms: 1, ended_ms: null, after: [] }])) });
const texts = (l: LiveText) => Object.fromEntries([...l.shown()].map(([k, v]) => [k, v.text]));

test('spec 138b AC-A10-9 the live text kept is the shown mission\'s, also from frames before the first read', () => {
  // Two missions write under one span id, for tasks of one id; what each span is was heard before the read, or is in it.
  for (const heard of [true, false]) {
    const l = new LiveText();
    if (heard) { l.event(node('m-x', 'sp_scout_1', 't_0001')); l.event(node('m-y', 'sp_scout_1', 't_0001')); }
    for (const [m, t] of [['m-x', 'from '], ['m-y', 'from '], ['m-x', 'X.'], ['m-y', 'Y.']] as const) assert.equal(l.frame(frame(m, { sp_scout_1: t })), false, 'held: which mission is shown is not known yet');
    assert.deepEqual(texts(l), {}, 'nothing is drawn of either');
    assert.equal(l.sync(read('m-x', heard ? {} : { sp_scout_1: 't_0001' })), true);
    assert.deepEqual(texts(l), { t_0001: 'from X.' });
    assert.equal(l.frame(frame('m-y', { sp_scout_1: ' more of Y' })), false);
    assert.equal(l.event(node('m-y', 'sp_scout_1', 't_0009')), false);
    assert.equal(l.frame(frame('m-x', { sp_scout_1: ' And on.' })), true);
    l.sync(read('m-x'));
    assert.deepEqual(texts(l), { t_0001: 'from X. And on.' });
    // Another mission is shown: nothing of the first stays, and the same span id is the new one's.
    assert.equal(l.sync(read('m-y', { sp_scout_1: 't_0001' })), true);
    l.frame(frame('m-x', { sp_scout_1: 'late X' }));
    l.frame(frame('m-y', { sp_scout_1: 'now Y' }));
    assert.deepEqual(texts(l), { t_0001: 'now Y' });
  }
  // A span of the shown mission whose task is not known yet is held after the read too; another mission's is not.
  const l = new LiveText();
  l.sync(read('m-x'));
  l.frame(frame('m-y', { sp_scout_2: 'Y' }));
  l.frame(frame('m-x', { sp_scout_2: 'X' }));
  assert.equal(l.event(node('m-x', 'sp_scout_2', 't_0002')), true);
  assert.deepEqual(texts(l), { t_0002: 'X' });
});

test('spec 138b AC-A10-9 text held before the first read is bounded, over all missions together', () => {
  const l = new LiveText();
  l.frame(frame('m-x', { sp_1: 'x'.repeat(LIVE_MAX) }));
  l.frame(frame('m-x', { sp_1: 'tail' }));
  for (let i = 0; i < 200; i += 1) l.frame(frame(i % 2 ? 'm-x' : 'm-y', { [`sp_b_${i}`]: 'b' }));
  l.sync(read('m-x', Object.fromEntries([['sp_1', 't_1'], ...Array.from({ length: 200 }, (_, i) => [`sp_b_${i}`, `t_b_${i}`])])));
  const first = l.shown().get('t_1')!;
  assert.deepEqual([first.text.length, first.dropped, first.text.endsWith('tail')], [LIVE_MAX, 4, true]);
  assert.equal(l.shown().size, 1 + 31, '64 spans are held in all: this one, and 63 of which 31 are of the mission shown');
});

test('spec 138b AC-A10-9 a frame with no mission, from an older daemon, is drawn as before', () => {
  const l = new LiveText();
  l.event(node('m-x', 'sp_scout_1', 't_0001'));
  assert.equal(l.frame(frame(null, { sp_scout_1: 'at once, ', sp_scout_2: 'held, ' })), true, 'drawn before the first read');
  assert.deepEqual(texts(l), { t_0001: 'at once, ' });
  l.sync(read('m-x', { sp_scout_2: 't_0002' }));
  l.frame(frame(null, { sp_scout_1: 'and after', sp_scout_2: 'then known' }));
  assert.deepEqual(texts(l), { t_0001: 'at once, and after', t_0002: 'held, then known' });
});

test('spec 138b AC-A10-9 the window draws none of another mission\'s live text, also when it came before its first read', async () => {
  let go = () => {};
  // The first read waits; what the app kept is a view of another mission than the one that was opened, so it is not drawn (spec 151 §14.6).
  const { host, handlers, settle, stop } = await mounted({ hold: new Promise<void>((r) => { go = r; }), cached: 'm-other' });
  assert.doesNotMatch(html(host), /prompt of m-other/, 'the kept view of another mission is not on the screen');
  const events = (...events: Envelope[]) => act(async () => { handlers.get('delphi://events')!({ payload: { daemon: 'h1', events } }); });
  const frames = (...all: [string, string][]) => act(async () => { for (const [m, t] of all) handlers.get('delphi://frame')!({ payload: { daemon: 'h1', frame: frame(m, { sp_scout_1: t }) } }); });
  await events(node('m-drawn', 'sp_scout_1', 't_0001'), node('m-other', 'sp_scout_1', 't_0001'));
  await frames(['m-drawn', 'live from '], ['m-other', 'live from '], ['m-drawn', 'drawn.'], ['m-other', 'other.']);
  await settle(200);
  assert.doesNotMatch(html(host), /live from/, 'held until the first read says which mission is shown');
  go();
  await settle(500);
  await act(async () => { click(find(host, (e) => e.tagName === 'button' && e.textContent === 'Work view')!); });
  await settle(60);
  assert.match(html(host), /prompt of m-drawn/);
  assert.match(html(host), /live from drawn\./);
  assert.doesNotMatch(html(host), /m-other|live from other/);
  await frames(['m-other', ' OTHER-LATE'], ['m-drawn', ' More.']);
  await settle(200);
  assert.match(html(host), /live from drawn\. More\./);
  assert.doesNotMatch(html(host), /OTHER-LATE/);
  await stop();
});
