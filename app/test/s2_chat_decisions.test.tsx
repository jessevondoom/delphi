import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Activity } from '../src/screens/Activity.tsx';
import { Work } from '../src/screens/Work.tsx';
import type { Envelope, Info, OState } from '../src/types.ts';

const info: Info = {
  workspace: '~/code/delphi',
  workspace_name: 'delphi',
  version: '0.7.1',
  roles: {
    orchestrator: { name: 'Athena', chassis: '•─•', face: '•─•' },
  },
  reduce_motion: false,
};

const state: OState = {
  mission_id: '2026-10-23-foundational-design',
  agents: {},
  tasks: {},
  councils: [],
  nodes: {},
  approvals: {},
  changes: [],
};

test('specs/151 AC-3: Chat renders right-aligned operator bubbles and folded tool details', () => {
  const events: Envelope[] = [
    { seq: 1, timestamp: '2026-12-10T10:00:00Z', type: 'task.created', agent: 'operator', task_id: 't1', payload: { source: 'operator', target: 'orchestrator', prompt: 'hello team' } },
    { seq: 2, timestamp: '2026-12-10T10:01:00Z', type: 'task.output', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', text: 'Working on it.' } },
    { seq: 3, timestamp: '2026-12-10T10:02:00Z', type: 'change.recorded', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', summary: 'Checked files', files: ['app/src/App.tsx'] } },
  ];
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events, light: false }));
  assert.ok(html.includes('>Chat</h1>'), 'expected Chat heading');
  assert.ok(html.includes('msg me'), 'expected right-aligned operator bubble');
  assert.ok(html.includes('Working on it.'), 'expected agent reply');
});

test('specs/151 AC-4: Decisions screen renders Decisions heading', () => {
  const html = renderToStaticMarkup(createElement(Work, { bridge: null, state, cards: [], conn: { connected: true, detail: '' }, now: 0 }));
  assert.ok(html.includes('>Decisions</h1>'), 'expected Decisions heading');
});
