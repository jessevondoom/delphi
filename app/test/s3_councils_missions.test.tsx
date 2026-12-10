import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Council } from '../src/screens/Council.tsx';
import type { Info, OState } from '../src/types.ts';

const info: Info = {
  workspace: '~/code/delphi',
  workspace_name: 'delphi',
  version: '0.7.1',
  roles: {
    orchestrator: { name: 'Athena', chassis: '•─•', face: '•─•' },
    'red-team': { name: 'Ares', chassis: '¬_¬', face: '¬_¬' },
  },
  reduce_motion: false,
};

test('specs/151 AC-5: Council renders Verbatim Minority Report & Objections and live ephemeral badge', () => {
  const state: OState = {
    mission_id: 'm1',
    agents: {},
    tasks: {},
    nodes: {},
    councils: [
      {
        task_id: 'c1',
        proposition: 'Lock Option B chrome?',
        phase: 'decided',
        seats: [{ role: 'orchestrator', family: 'claude' }, { role: 'red-team', family: 'gemini' }],
        homogeneous: false,
        stances: [{ role: 'orchestrator', answered: true, text: 'Yes' }, { role: 'red-team', answered: true, text: 'With changes' }],
        critiques: [],
        escalation: null,
        path: 'missions/m1/councils/001.md',
        lenses: [],
        lens_note: '',
        synthesis: 'Adopt Option B.',
        unresolved: [['minor', 'red-team', 'Light-mode contrast']],
        options: [],
      },
      {
        task_id: 'c2',
        proposition: 'Delete ui/ in follow-up PR?',
        phase: 'round 2',
        seats: [{ role: 'orchestrator', family: 'claude' }, { role: 'red-team', family: 'gemini' }],
        homogeneous: false,
        stances: [{ role: 'orchestrator', answered: true, text: 'Yes' }, { role: 'red-team', answered: true, text: 'With changes' }],
        critiques: [],
        escalation: null,
        path: 'missions/m1/councils/001.md',
        lenses: [],
        lens_note: '',
        synthesis: '',
        unresolved: [],
        options: [],
      },
    ],
    approvals: {},
    changes: [],
  };
  const decidedHtml = renderToStaticMarkup(createElement(Council, { info, state, events: [], light: false, pick: 0 }));
  assert.ok(decidedHtml.includes('Verbatim Minority Report'), 'expected Verbatim Minority Report label');
  const liveHtml = renderToStaticMarkup(createElement(Council, { info, state, events: [], light: false, pick: 1 }));
  assert.ok(liveHtml.includes('EPHEMERAL LIVE VIEW'), 'expected ephemeral live badge on active council');
});
