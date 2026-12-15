import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { readFileSync } from 'node:fs';
import { Council } from '../src/screens/Council.tsx';
import { MissionRows, missionTag } from '../src/screens/Missions.tsx';
import { NavButton, NAV_GROUPS } from '../src/components/Chrome.tsx';
import { missionsOf } from '../src/sessions.ts';
import { councilAt, inboxRows } from '../src/decisions.ts';
import { defaultCouncil } from '../src/view.ts';
import type { Info, OState } from '../src/types.ts';

const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');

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

test('specs/151 AC-5: Council renders Verbatim Minority Report & Objections and live ephemeral badge', () => {
  const decidedHtml = renderToStaticMarkup(createElement(Council, { info, state, events: [], light: false, pick: 0, view: 'detail' }));
  assert.ok(decidedHtml.includes('Verbatim Minority Report'), 'expected Verbatim Minority Report label');
  const liveHtml = renderToStaticMarkup(createElement(Council, { info, state, events: [], light: false, pick: 1, view: 'detail' }));
  assert.ok(liveHtml.includes('EPHEMERAL LIVE VIEW'), 'expected ephemeral live badge on active council');
  // One round tag in place of the five stage pills, and breadcrumbs back to the front page.
  assert.ok(liveHtml.includes('ROUND 2 OF 3 · CROSS-EXAMINATION IN PROGRESS') && !liveHtml.includes('Council stages'));
  assert.match(liveHtml, /aria-label="Breadcrumb"[\s\S]*>Councils<\/button>/);
});

test('specs/151 AC-5 (S3-fix), 138b §19.6 item 1 (V3): Councils opens on its front page, each Council with its state and its ruling in one line', () => {
  const html = renderToStaticMarkup(createElement(Council, { info, state, events: [], light: false, pick: 1 }));
  assert.ok(html.includes('aria-label="Filter councils"'), 'front page by default');
  assert.ok(html.includes('>All (2)</button>') && html.includes('>Running (1)</button>') && html.includes('>Awaiting your choice (0)</button>') && html.includes('>Ruled (1)</button>'));
  // Newest first; the running one names its round and seats, the ruled one its ruling and its minority report.
  assert.ok(html.indexOf('Delete ui/ in follow-up PR?') < html.indexOf('Lock Option B chrome?'));
  assert.ok(html.includes('running · Round 2') && html.includes('Click to watch live'));
  assert.ok(html.includes('Ruling: <span>Adopt Option B.</span>') && html.includes('1 minority report'), html);
  assert.ok(html.includes('>New Council</button>'));
  // The sidebar always lands on the front page; a Decisions row opens the detail.
  assert.match(src('App.tsx'), /onOpen=\{\(\) => \{ setCouncilView\('front'\); setCouncilOpened\(null\); openScreen\(it\.key\); \}\}/);
});

test('specs/151 AC-6 (S3-fix): Missions lists missions first, the notebook opens from the active one', () => {
  const H = 'ab'.repeat(32);
  const m = missionsOf({ mission_id: 'm-now', session_id: 's2', session_blake3: H, missions: [
    { mission_id: 'm-now', last_active: null, open: true, held: false, current: true, mission_blake3: H },
    { mission_id: 'm-earlier', last_active: null, open: false, held: false, current: false, mission_blake3: H },
  ] })!;
  assert.deepEqual(m.rows.map(missionTag), ['ACTIVE', 'CLOSED']);
  const html = renderToStaticMarkup(createElement(MissionRows, { rows: m.rows, onChoose: () => {}, onNotebook: () => {} }));
  assert.ok(html.includes('Open Notebook →') && html.includes('>Choose</button>'));
  const view = src('screens/Missions.tsx');
  for (const h of ['HUMAN INTENT &amp; WHY', 'GUARDRAILS &amp; NON-GOALS', 'WHERE WE LEFT OFF', 'WORKSTREAMS', 'OPERATOR SCRATCHPAD', 'Continue in Chat']) assert.ok(view.includes(h.replace(/&amp;/g, '&')), h);
  // §9.3: no invented intent or guardrails. Pin Notebook is removed (151-A3 §11.1 item 1; rendered in s7_removals_settings.test.tsx).
  assert.ok(view.includes('Not recorded for this mission: no daemon read serves it yet.'));
});

test('specs/151 §9.6 (S3-fix review P1): Open in Councils opens the escalated Council of its row, not the live default', () => {
  // A escalated, B live: the default Council is the live one, and the row's own task id must win over it.
  const two: OState = { ...state, councils: [{ ...state.councils[0]!, task_id: 'A', phase: 'escalated', escalation: 'split', proposition: 'Council A' }, { ...state.councils[1]!, task_id: 'B', proposition: 'Council B' }] };
  const row = inboxRows({ state: two, cards: [], sources: [], fetches: [], owed: [] }).find((r) => r.kind === 'council')!;
  assert.equal(row.id, 'A');
  const fallback = defaultCouncil(two);
  assert.equal(two.councils[fallback]!.task_id, 'B', 'the default is the live Council B');
  const at = councilAt(two, row.id, fallback);
  assert.equal(at, 0);
  const html = renderToStaticMarkup(createElement(Council, { info, state: two, events: [], light: false, pick: at, view: 'detail' }));
  assert.ok(html.includes('Council A') && !html.includes('Council B'));
  // Nothing opened, or a Council since gone: the default.
  assert.equal(councilAt(two, null, fallback), fallback);
  assert.equal(councilAt(two, 'gone', fallback), fallback);
  // The row passes its own id, and the frame resolves the pick from it.
  assert.match(src('screens/Decisions.tsx'), /onClick=\{\(\) => onOpenCouncil\(row\.id\)\}>Open in Councils</);
  assert.match(src('App.tsx'), /onOpenCouncil=\{\(id\) => \{ setCouncilOpened\(id\); setCouncilView\('detail'\);/);
  assert.match(src('App.tsx'), /const council = councilAt\(state, councilOpened,/);
});

test('specs/151 §9.6 OD-3: Councils shows a fading live dot, no number, solid under reduce motion', () => {
  const councils = NAV_GROUPS[0]!.items[2]!;
  const on = renderToStaticMarkup(createElement(NavButton, { item: councils, current: false, live: 2, onOpen: () => {} }));
  assert.match(on, /aria-label="Councils, 2 councils in session" title="Councils, 2 councils in session"/);
  assert.match(on, /<span class="nav-live" aria-hidden="true"><\/span>/);
  assert.ok(!/menu-badge|>2</.test(on), 'no count drawn');
  assert.match(renderToStaticMarkup(createElement(NavButton, { item: councils, current: false, live: 1, onOpen: () => {} })), /1 council in session/);
  const off = renderToStaticMarkup(createElement(NavButton, { item: councils, current: false, live: 0, onOpen: () => {} }));
  assert.ok(!/nav-live|aria-label/.test(off), 'none live: nothing drawn, never 0');
  const css = src('theme.css');
  assert.match(css, /\.nav-live \{ width: 7px; height: 7px;[^}]*background: var\(--live\); animation: nav-live-breathe 2\.4s ease-in-out infinite alternate; \}/);
  assert.match(css, /@keyframes nav-live-breathe \{ from \{ opacity: 1; \} to \{ opacity: \.35; \} \}/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\) \{ \.nav-live \{ animation: none; opacity: 1; \} \}/);
  assert.match(css, /\.still \.nav-live \{ animation: none; opacity: 1; \}/);
  // Only Decisions counts; the live dot is for round 1 and 2 alone (`isDecided`).
  assert.match(src('App.tsx'), /const counts: Partial<Record<Screen, number \| string>> = \{ work: decisionsCount \};/);
  assert.match(src('App.tsx'), /live=\{it\.key === 'council' \? live : undefined\}/);
});
