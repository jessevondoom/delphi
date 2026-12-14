// Spec 138a §13.3 item 4 (a fix to slice D4): nothing on screen says where a turn went; the reply's badge does. The operator's bubble says
// "You" and a turn from any other sender (a host handoff, a timer) is under its sender alone, never "asked <role>"; the reply keeps its badge.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { nameOf } from '../src/avatar.ts';
import { Activity } from '../src/screens/Activity.tsx';
import type { Envelope, OState } from '../src/types.ts';

const T0 = Date.parse('2026-12-13T10:00:00Z');
const ev = (type: string, ms: number, payload: Record<string, unknown>, task: string): Envelope => ({ type, timestamp: new Date(T0 + ms).toISOString(), task_id: task, mission_id: 'm-1', payload });

test('specs/138a §13.3 item 4: no turn says where it went; the operator bubble is "You" and the reply keeps its badge', () => {
  const info = fixtureInfo();
  const events = [
    ev('task.created', 0, { prompt: 'look at the tides', target: 'scout', source: 'operator' }, 't_1'),
    ev('task.output', 50, { text: 'the tides are high' }, 't_1'),
    ev('task.created', 100, { prompt: 'handed over', target: 'orchestrator', source: 'host' }, 't_2'),
    ev('task.created', 200, { prompt: 'a reminder', target: 'builder', source: 'timer' }, 't_3'),
  ].map((e) => (e.type === 'task.output' ? { ...e, agent: 'scout' } : e));
  const state: OState = { mission_id: 'm-1', agents: {}, nodes: {}, councils: [], tasks: {} };
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events, light: false, still: true }));
  assert.ok(!/asked /.test(html), `no "asked <role>" anywhere: ${html}`);
  for (const role of ['scout', 'orchestrator', 'builder']) {
    const name = info.roles[role]?.name ?? role;
    assert.ok(!html.includes(`asked ${name}`) && !html.includes(`asked ${role}`), role);
  }
  assert.ok(html.includes('<span class="msg-role">You</span>'), 'the operator bubble says You');
  assert.ok(html.includes('look at the tides') && html.includes('handed over'), 'the turns are drawn');
  assert.ok(html.includes(nameOf(info, 'scout')), 'the reply is under its badge');
  // The subline is built from the sender only.
  const src = readFileSync(new URL('../src/screens/Activity.tsx', import.meta.url), 'utf8');
  assert.ok(!src.includes('`asked ${'), 'the label is gone from the source');
});
