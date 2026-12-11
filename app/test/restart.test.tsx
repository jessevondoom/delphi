// Spec 138b §2.2 P6 (AC-2, AC-10, AC-17, AC-18): the restart banner never acts on its own; timers carry no prompt until the private read;
// Resume and Set send only ids, the daemon's hash and what the operator typed.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { bannerItem, bannerOf, cancelArg, minutesOf, promptOf, refusalOf, resumeArg, setArg, timerRows } from '../src/restart.ts';
import { BANNER_MIN_HEIGHT, RestartBanner, restartWords, Timers } from '../src/screens/Restart.tsx';
import type { Conn } from '../src/types.ts';

const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const snap = { mission_id: 'm-tides', recovery: { recovery_blake3: H, paused: false, tasks: [{ task_id: 't_0001', role: 'builder', action: 'review' }], held_timers: [{ id: 'tm_0003', target: 'orchestrator', due_at: '2026-12-11T10:00:00Z', from_app: true, held: true }] } };
const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'private'], methods: ['app.recovery_resume', 'app.recovery_pause', 'app.timer_set', 'app.timer_cancel', 'app.timer_get'], seat: { state: 'driving', holder: 'app:app-0a1b2c', since: '' } };

test('spec 138b AC-10 the restart banner sends nothing on mount, on a read or on an event: only a click acts', async () => {
  const calls: string[] = [];
  const spy = new Proxy({ kind: 'app' } as Record<string, unknown>, {
    get: (t, k) => (k in t ? t[k as string] : (...a: unknown[]) => { calls.push(String(k)); void a; return k === 'session' ? Promise.resolve(snap) : Promise.resolve({ timers: [] }); }),
  }) as unknown as Bridge;
  renderToStaticMarkup(createElement(RestartBanner, { bridge: spy, conn, mission: 'm-tides', events: [{ type: 'timer.set', timestamp: '', payload: {} }] }));
  renderToStaticMarkup(createElement(Timers, { bridge: spy, conn, mission: 'm-tides' }));
  await new Promise((r) => setTimeout(r, 10));
  assert.ok(!calls.some((c) => c === 'workAct' || c === 'nonce' || c === 'guardRearm'), `no act: ${calls.join(',')}`);
});

test('spec 138b AC-10 and AC-24 Resume sends the ids the banner drew and its hash, bound to that banner; nothing else', () => {
  const b = bannerOf(snap)!;
  assert.deepEqual(bannerItem(b), { id: 'recovery:m-tides', hash: H });
  assert.deepEqual(resumeArg(b, 'n1'), { act: 'recovery_resume', mission_id: 'm-tides', payload_blake3: H, task_ids: ['t_0001'], timer_ids: ['tm_0003'], nonce: 'n1' });
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [], held_timers: [] } }), null, 'nothing waits: no banner');
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: 'zz', tasks: snap.recovery.tasks, held_timers: [] } }), null, 'no hash: no banner');
  assert.equal(bannerOf({ mission_id: '../x', recovery: snap.recovery }), null);
});

test('spec 138b AC-10 a timer is listed without its prompt, which is read only by its id under private', () => {
  const r = timerRows({ timers: [{ id: 'tm_0001', target: 'builder', state: 'pending', note: 'secret', relative: 'in 5m' }] });
  assert.equal(JSON.stringify(r).includes('secret'), false);
  assert.equal(promptOf({ timer: { id: 'tm_0001', note: 'look' } }, 'tm_0001'), 'look');
  assert.equal(promptOf({ timer: { id: 'tm_0002', note: 'look' } }, 'tm_0001'), null, 'another timer\'s prompt is not shown');
  assert.equal(cancelArg('tm_0001')?.act, 'timer_cancel');
  assert.equal(cancelArg('tm_1; rm'), null);
});

test('spec 138b AC-2 set needs the seat and cancel does not; a set takes only a listed role, the typed note and whole minutes', () => {
  const noSeat: Conn = { ...conn, seat: undefined };
  assert.match(restartWords(noSeat, 'app', 'app.timer_set', true), /driver seat/);
  assert.equal(restartWords(noSeat, 'app', 'app.timer_cancel', false), '');
  assert.match(restartWords({ ...conn, methods: [] }, 'app', 'app.recovery_resume', true), /must be updated/);
  const roles = ['orchestrator', 'builder'];
  assert.deepEqual(setArg(roles, 'builder', '  check CI ', '10', false, 'n'), { act: 'timer_set', target: 'builder', note: 'check CI', in_secs: 600, nonce: 'n' });
  assert.deepEqual(setArg(roles, 'builder', 'x', '2', true, 'n'), { act: 'timer_set', target: 'builder', note: 'x', in_secs: 120, every_secs: 120, nonce: 'n' });
  assert.equal(setArg(roles, 'scout', 'x', '1', false, 'n'), null, 'a role the daemon did not list');
  assert.equal(setArg(roles, 'builder', '', '1', false, 'n'), null);
  assert.equal(setArg(roles, 'builder', 'x'.repeat(501), '1', false, 'n'), null);
  assert.equal(minutesOf('0'), null);
  assert.equal(minutesOf('1.5'), null);
  assert.equal(minutesOf(String(30 * 1440 + 1)), null);
});

test('spec 138b AC-18 the banner keeps its height once shown, and an empty slot is drawn while nothing waits', () => {
  assert.ok(BANNER_MIN_HEIGHT >= 64);
  const html = renderToStaticMarkup(createElement(RestartBanner, { bridge: null, conn, mission: 'm-tides' }));
  assert.equal(html, '<div class="restart-slot" data-slot="restart-banner"></div>');
  const src = readFileSync(new URL('../src/screens/Restart.tsx', import.meta.url), 'utf8');
  assert.match(src, /data-slot="restart-banner" style=\{\{ minHeight: BANNER_MIN_HEIGHT \}\}/);
});

test('spec 138b P6 refusals are said in the app\'s words, anything else passed on as the bridge gave it', () => {
  assert.match(refusalOf(new Error('the daemon refused (-32000): the restart banner changed since it was drawn: read it again')), /changed since this was drawn/);
  assert.equal(refusalOf(new Error('odd')), 'odd');
});
