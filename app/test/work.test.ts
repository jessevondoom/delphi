import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { inertBridge, type Bridge, type Listener } from '../src/bridge.ts';
import type { DaemonList, Summary } from '../src/daemons.ts';
import { Work } from '../src/screens/Work.tsx';
import type { Conn, OState } from '../src/types.ts';
import { badgeFor, canControl, cardsOf, elapsedWords, liveCount, needsFromDaemons, needsLine, needsOf, stopAllConfirm, stopOne, titleFor, workRows } from '../src/work.ts';

const NOW = Date.parse('2026-12-04T12:00:00Z');
const tokens = { input: 100, cache_read: 0, cache_write: 0, output: 20, thinking: 3 };
const task = (id: string, flow: string, status: string, started: number, ended: number | null = null) => ({ id, flow, prompt: `do ${id}`, status, tokens, started_ms: started, ended_ms: ended });
const state = (tasks: ReturnType<typeof task>[], extra: Partial<OState> = {}): OState => ({ agents: {}, nodes: {}, councils: [], tasks: Object.fromEntries(tasks.map((t) => [t.id, t])), mission_id: 'm-1', ...extra });
const controlled: Conn = { connected: true, detail: '', paired: 'laptop', grants: ['read', 'request', 'control'] };
const appBridge = () => ({ kind: 'app' }) as unknown as Bridge;
const send = async () => ({});
const draw = (s: OState | null, conn: Conn = controlled, bridge: Bridge | null = appBridge()) => renderToStaticMarkup(createElement(Work, { bridge, state: s, cards: [], conn, now: NOW, send }));

test('spec 138a AC-8 the Work view lists every task with role, state, elapsed time, tokens and its waiting card', () => {
  const s = state([task('t_1', 'builder', 'running', NOW - 252_000), task('t_2', 'scout', 'done', NOW - 3_600_000, NOW - 3_000_000), task('t_3', 'architect', 'running', NOW - 5_000)], {
    approvals: { ap_9: { role: 'builder', summary: 'run tests', since_ms: NOW - 1000, task_id: 't_1' } },
    nodes: { n3: { id: 'n3', role: 'architect', parent: null, depth: 0, task_id: 't_3', state: 'pending', started_ms: NOW, ended_ms: null, after: [] } },
  });
  const rows = workRows(s, [], NOW);
  assert.deepEqual(rows.map((r) => [r.id, r.role, r.state, r.elapsed, r.tokens, r.card]), [
    ['t_3', 'architect', 'queued', '5s', 123, null],
    ['t_1', 'builder', 'waiting on a card', '4m 12s', 123, 'ap_9'],
    ['t_2', 'scout', 'done', '10m 00s', 123, null],
  ]);
  assert.deepEqual([elapsedWords(45_000), elapsedWords(7_500_000), elapsedWords(-1)], ['45s', '2h 05m', '']);
  // A daemon from before L1 sends no times: the row has no elapsed time, and still a state.
  assert.equal(workRows(state([{ ...task('t_4', 'scout', 'running', 0), started_ms: undefined } as never]), [], NOW)[0]!.elapsed, '');
  const html = draw(s);
  for (const want of ['t_1', 'builder', 'waiting on a card', '4m 12s', '123 tokens', 'ap_9']) assert.ok(html.includes(want), want);
});

test('spec 138a AC-8 the view is rebuilt on resync and never shows an ended task running', () => {
  // `approval.list` read before the task ended still names its card: the daemon's end wins, and it is not waiting.
  const stale = cardsOf([{ approval_id: 'ap_1', task_id: 't_1' }, { approval_id: 'ap_2', task_id: 't_2' }, { nonsense: true }, 'x']);
  assert.equal(stale.length, 2);
  const s = state([task('t_1', 'builder', 'cancelled', NOW - 60_000, NOW - 30_000), task('t_2', 'scout', 'failed', NOW - 60_000, NOW - 1_000), task('t_3', 'red-team', 'escalated', NOW - 60_000, NOW - 2_000), task('t_4', 'writer', 'running', NOW - 60_000, NOW - 3_000)]);
  const rows = workRows(s, stale, NOW);
  assert.deepEqual(rows.map((r) => [r.id, r.state, r.card]).sort(), [['t_1', 'cancelled', null], ['t_2', 'failed', null], ['t_3', 'blocked', null], ['t_4', 'done', null]]);
  assert.ok(rows.every((r) => r.state !== 'running'));
  assert.equal(rows.find((r) => r.id === 't_1')!.elapsed, '30s', 'an ended task counts to its end, not to now');
  assert.equal(liveCount(rows), 0);
  // The window rebuilds from `observe.state` and `approval.list` on a reconnect, a resync and focus (App.tsx): not from the fold.
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  const all = app.slice(app.indexOf('const all = () => {'), app.indexOf('};', app.indexOf('const all = () => {')));
  assert.ok(all.includes('refetch()') && all.includes('cardsNow()'), all);
  assert.match(app, /conn: \(c\) => \{ setConn\(c\); if \(c\.connected\) all\(\);/);
  assert.match(app, /resync: all,/);
  assert.match(app, /focus: \(\) => \{ all\(\); needsNow\(\); \}/);
  // And the bridge tells the window of focus, of the 30-second total, and of the cards it read while the window was hidden.
  const bridge = readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8');
  for (const ev of ['delphi://focus', 'delphi://needs', 'delphi://approvals', 'delphi://resync']) assert.ok(bridge.includes(ev), ev);
});

test('spec 138a AC-7 Stop all confirms with the running count only when any run, other Stops never confirm', () => {
  assert.equal(stopAllConfirm(0), null);
  assert.equal(stopAllConfirm(1), 'Stop the 1 running task');
  assert.equal(stopAllConfirm(3), 'Stop all 3 running tasks');
  const running = state([task('t_1', 'builder', 'running', NOW - 1000), task('t_2', 'scout', 'running', NOW - 2000), task('t_3', 'writer', 'done', NOW - 9000, NOW - 5000)]);
  const html = draw(running);
  assert.equal((html.match(/>Stop<\/button>/g) ?? []).length, 2, 'a Stop on each live task, none on an ended one');
  assert.ok(html.includes('>Stop all</button>'));
  assert.ok(!html.includes('Stop all 2 running tasks'), 'the confirmation is not open until Stop all is pressed');
  // Nothing running: no Stop all, so nothing to confirm.
  const idle = draw(state([task('t_3', 'writer', 'done', NOW - 9000, NOW - 5000)]));
  assert.ok(!idle.includes('Stop all') && !idle.includes('>Stop<'));
  // A Stop on a task sends its id at once; only Stop all goes through `confirming`.
  const src = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  const one = src.slice(src.indexOf('const stop = (id: string) => {'), src.indexOf('// Stop all, after'));
  assert.ok(one.includes("send({ what: 'task.cancel', arg })") && !one.includes('setConfirming') && !/confirm\(/.test(one), one);
  assert.match(src, /onClick=\{\(\) => setConfirming\(true\)\}>Stop all</);
  assert.match(src, /onClick=\{stopAll\}>\{ask\}</);
  assert.deepEqual(stopOne('t_0004'), { task_id: 't_0004' });
  for (const bad of ['', 't_', 'x_1', 't_1; rm', 't_1\n', '../t_1']) assert.equal(stopOne(bad), null, bad);
});

test('spec 138a AC-7 a window without `control` offers no Stop and says how to get it', () => {
  assert.ok(canControl(controlled));
  assert.ok(!canControl({ ...controlled, grants: ['read', 'request'] }) && !canControl({ ...controlled, paired: null }) && !canControl({ ...controlled, connected: false }));
  const running = state([task('t_1', 'builder', 'running', NOW - 1000)]);
  const withoutGrant = draw(running, { ...controlled, grants: ['read'] });
  assert.ok(!withoutGrant.includes('>Stop<') && !withoutGrant.includes('Stop all'));
  assert.ok(withoutGrant.includes('delphi app grant laptop control'), withoutGrant);
  const fixture = draw(running, controlled, { kind: 'fixture' } as unknown as Bridge);
  assert.ok(!fixture.includes('>Stop<') && fixture.includes('Sample data'));
});

test('spec 138a AC-5 text not typed by the operator renders inert in the Work view', () => {
  const hostile = '<img src=x onerror=alert(1)><script>alert(2)</script>[click](javascript:alert(3))‮gnp.exe';
  const s = state([{ ...task('t_1', hostile, 'running', NOW - 1000), prompt: hostile }], { mission_id: hostile, approvals: { [hostile]: { role: hostile, summary: hostile, since_ms: 1, task_id: 't_1' } } });
  const html = draw(s);
  assert.ok(!html.includes('<script') && !html.includes('<img') && !html.includes('href='), html);
  assert.ok(html.includes('&lt;script&gt;') && html.includes('&lt;img'));
  // The only controls are buttons, and what a Stop sends is the daemon's task id, never the text around it.
  assert.deepEqual([...html.matchAll(/<(a|form|input|iframe)\b/g)], []);
});

const summary = (approvals: number): Summary => ({ running: 1, waiting: approvals, escalated: 0, approvals, oldest_approval_ms: approvals ? 1 : null, mission: 'm', session: 's', tokens: 0 });
const daemon = (hash: string, state: 'running' | 'stopped' | 'older', s: Summary | null) => ({ hash, state, answers: state !== 'stopped', workspace_name: hash, workspace: '', home: '', version: '0.6.6', pid: 1, started: '', summary: s });

test('spec 138a AC-8 total across workspaces', () => {
  const list: DaemonList = { held: false, current: 'a', app_version: '0.6.6', daemons: [daemon('a', 'running', summary(2)), daemon('b', 'running', summary(1)), daemon('c', 'running', summary(0)), daemon('d', 'running', null), daemon('e', 'stopped', null), daemon('f', 'older', null)] };
  const n = needsFromDaemons(list);
  // Cards, not agents: a waiting agent is the same card. One not summarized is `not checked`, never 0, and adds nothing.
  assert.deepEqual(n, { cards: 3, not_checked: 1 });
  assert.equal(needsLine(n), '3 waiting on you · 1 not checked');
  assert.equal(needsLine({ cards: 0, not_checked: 2 }), '2 not checked');
  assert.equal(needsLine(null), '');
  // What the bridge sends is read as counts only; anything else is nothing.
  assert.deepEqual(needsOf({ cards: 4, not_checked: 1, role: 'builder' }), { cards: 4, not_checked: 1 });
  assert.deepEqual(needsOf({ cards: '4', not_checked: -1 }), { cards: 0, not_checked: 0 });
  assert.deepEqual(needsOf(null), { cards: 0, not_checked: 0 });
});

test('spec 138a AC-8 the inert bridge passes focus, the needs-you total and the hidden-window cards on to the window', async () => {
  let inner: Listener | null = null;
  const raw = { kind: 'app', needs: async () => ({ cards: 2, not_checked: 1, role: 'x' }), subscribe: (l: Listener) => { inner = l; return () => {}; } } as unknown as Bridge;
  const b = inertBridge(raw);
  const got: unknown[] = [];
  b.subscribe({ event: () => {}, conn: () => {}, resync: () => {}, focus: () => got.push('focus'), needs: (n) => got.push(n), approvals: (l) => got.push(l) });
  inner!.focus!();
  inner!.needs!({ cards: 3, not_checked: 0, extra: 'text' } as never);
  inner!.approvals!([{ approval_id: 'ap_1', task_id: 't_1' }]);
  assert.deepEqual(got, ['focus', { cards: 3, not_checked: 0 }, [{ approval_id: 'ap_1', task_id: 't_1' }]]);
  assert.deepEqual(await b.needs(), { cards: 2, not_checked: 1 }, 'counts only, whatever else came with them');
});

test('spec 138a AC-16 no waiting card clears the badge and the title count', () => {
  assert.deepEqual([titleFor({ cards: 3, not_checked: 0 }), badgeFor({ cards: 3, not_checked: 0 })], ['Delphi (3)', 3]);
  for (const none of [null, { cards: 0, not_checked: 0 }, { cards: 0, not_checked: 4 }]) {
    assert.deepEqual([titleFor(none), badgeFor(none)], ['Delphi', null], JSON.stringify(none));
  }
  assert.equal(needsLine({ cards: 0, not_checked: 0 }), '', 'the title row says nothing when nothing waits');
});
