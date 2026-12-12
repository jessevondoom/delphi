// Spec 138b §2.2 P6 (AC-2, AC-10, AC-17, AC-18): the restart banner never acts on its own; Resume sends only the task ids it drew and the
// daemon's hash. No app timers (the operator's decision of 2026-12-11).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { bannerItem, bannerOf, refusalOf, resumeArg } from '../src/restart.ts';
import { BANNER_MIN_HEIGHT, RestartBanner, restartWords } from '../src/screens/Restart.tsx';
import type { Conn } from '../src/types.ts';

const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const snap = { mission_id: 'm-tides', recovery: { recovery_blake3: H, paused: false, tasks: [{ task_id: 't_0001', role: 'builder', action: 'review' }] } };
const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['app.recovery_resume', 'app.recovery_pause'], seat: { state: 'driving', holder: 'app:app-0a1b2c', since: '' } };

test('spec 138b AC-10 the restart banner sends nothing on mount, on a read or on an event: only a click acts', async () => {
  const calls: string[] = [];
  const spy = new Proxy({ kind: 'app' } as Record<string, unknown>, {
    get: (t, k) => (k in t ? t[k as string] : () => { calls.push(String(k)); return Promise.resolve(k === 'session' ? snap : {}); }),
  }) as unknown as Bridge;
  renderToStaticMarkup(createElement(RestartBanner, { bridge: spy, conn, mission: 'm-tides', events: [{ type: 'task.created', timestamp: '', payload: {} }] }));
  await new Promise((r) => setTimeout(r, 10));
  assert.ok(!calls.some((c) => c === 'workAct' || c === 'nonce' || c === 'guardRearm'), `no act: ${calls.join(',')}`);
});

test('spec 138b AC-10 and AC-24 Resume sends the task ids the banner drew and its hash, bound to that banner; nothing else', () => {
  const b = bannerOf(snap)!;
  assert.deepEqual(bannerItem(b), { id: 'recovery:m-tides', hash: H });
  assert.deepEqual(resumeArg(b, 'n1'), { act: 'recovery_resume', mission_id: 'm-tides', payload_blake3: H, task_ids: ['t_0001'], nonce: 'n1' });
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [] } }), null, 'nothing waits: no banner');
  assert.equal(bannerOf({ mission_id: 'm-tides', recovery: { recovery_blake3: 'zz', tasks: snap.recovery.tasks } }), null, 'no hash: no banner');
  assert.equal(bannerOf({ mission_id: '../x', recovery: snap.recovery }), null);
});

test('spec 138b AC-2 Resume needs the seat and Leave paused does not', () => {
  const noSeat: Conn = { ...conn, seat: undefined };
  assert.match(restartWords(noSeat, 'app', 'app.recovery_resume', true), /driver seat/);
  assert.equal(restartWords(noSeat, 'app', 'app.recovery_pause', false), '');
  assert.match(restartWords({ ...conn, methods: [] }, 'app', 'app.recovery_resume', true), /must be updated/);
  assert.match(restartWords({ ...conn, grants: ['read'] }, 'app', 'app.recovery_pause', false), /control/);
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
