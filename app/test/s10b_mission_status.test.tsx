// Spec 151 amendment 151-A3 §11.5 row 5, slice S10b: the mission status line. Last active, open and current from `app.missions_list`
// for every row; the count of tasks waiting for a model from `observe.state` for the current mission only. Rendered.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { MissionRows, missionStatus, waitingForModel } from '../src/screens/Missions.tsx';
import { missionsOf } from '../src/sessions.ts';
import type { Node, OState } from '../src/types.ts';

const H = 'ab'.repeat(32);
const m = missionsOf({ mission_id: 'm-now', session_id: 's2', session_blake3: H, missions: [
  { mission_id: 'm-now', last_active: '2026-12-11T10:00:00Z', open: true, held: false, current: true, mission_blake3: H },
  { mission_id: 'm-open', last_active: '2026-12-10T09:00:00Z', open: true, held: false, current: false, mission_blake3: H },
  { mission_id: 'm-earlier', last_active: null, open: false, held: false, current: false, mission_blake3: H },
] })!;
const node = (id: string, waiting?: string): Node => ({ id, role: 'builder', parent: null, depth: 0, task_id: `t_${id}`, state: 'running', waiting, started_ms: 0, ended_ms: null, after: [] });
const state = (mission_id: string | undefined, ...nodes: Node[]): OState => ({ mission_id, agents: {}, nodes: Object.fromEntries(nodes.map((n) => [n.id, n])), tasks: {}, councils: [] });
const lines = (html: string): string[] => [...html.matchAll(/data-status="mission">([\s\S]*?)<\/span>(?=<\/div>)/g)].map((x) => x[1]!.replace(/<[^>]+>/g, ''));

test('specs/151 §11.5 row 5 (S10b): every row says last active, open and current from missions_list', () => {
  const [now, open, earlier] = m.rows;
  assert.deepEqual(missionStatus(now!, null), ['open in the daemon', 'this app works here']);
  assert.deepEqual(missionStatus(open!, null), ['open in the daemon']);
  assert.deepEqual(missionStatus(earlier!, null), ['not open in the daemon']);
  const html = renderToStaticMarkup(createElement(MissionRows, { rows: m.rows, onChoose: () => {}, onNotebook: () => {} }));
  assert.deepEqual(lines(html), [
    'Last active 2026-12-11T10:00:00Z · open in the daemon · this app works here',
    'Last active 2026-12-10T09:00:00Z · open in the daemon',
    'No activity recorded · not open in the daemon',
  ]);
});

test('specs/151 §11.5 row 5 (S10b): the waiting count is the current mission\'s, from its state; other rows never get one, not even 0', () => {
  const s = state('m-now', node('a', 'waiting for a model: no workhorse endpoint'), node('b', 'waiting for a model: cooling'), node('c', 'waiting on you'), node('d'));
  const [now, open] = m.rows;
  assert.equal(waitingForModel(s, now!), 2);
  assert.equal(waitingForModel(s, open!), null, 'another mission: the state is not its');
  assert.equal(waitingForModel(null, now!), null, 'no state read: nothing drawn');
  assert.equal(waitingForModel(state('m-other', node('a', 'waiting for a model: x')), now!), null, 'a state of another mission is not counted');
  assert.equal(waitingForModel(state('m-now'), now!), 0, 'the current mission with nothing waiting: 0 is read, not invented');
  const html = renderToStaticMarkup(createElement(MissionRows, { rows: m.rows, state: s, onChoose: () => {}, onNotebook: () => {} }));
  const [first, second, third] = lines(html);
  assert.ok(first!.endsWith('· this app works here · 2 tasks waiting for a model'), first);
  assert.ok(!second!.includes('waiting') && !third!.includes('waiting'), 'only the current row carries the count');
  assert.ok(lines(renderToStaticMarkup(createElement(MissionRows, { rows: m.rows, state: state('m-now', node('a', 'waiting for a model: x')) })))[0]!.endsWith('1 task waiting for a model'));
});
