import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { roleRows } from '../src/team.ts';
import { Settings } from '../src/screens/Settings.tsx';
import { TeamBody } from '../src/screens/Team.tsx';

test('specs/151 AC-9: TeamBody renders Agents & Skills, layer pills, and recessed skill search', () => {
  const html = renderToStaticMarkup(
    createElement(TeamBody, {
      info: null,
      light: false,
      agents: [],
      skills: [{ name: 'spec-driven-build', path: 'skills/spec-driven-build/SKILL.md', source: 'system', layer: 'system' }],
      problem: '',
      filter: '',
      setFilter: () => {},
      open: () => {},
    }),
  );
  assert.ok(html.includes('Agents &amp; Skills'), 'expected Agents & Skills heading');
  assert.ok(html.includes('Local Instance'), 'expected Local Instance layer pill');
  assert.ok(html.includes('Org Bundle'), 'expected Org Bundle layer pill');
  assert.ok(html.includes('search-input'), 'expected recessed search-input');
});

test('specs/151 AC-10 & specs/152 AC-3: Settings renders 4-tab config.toml interface', () => {
  const html = renderToStaticMarkup(
    createElement(Settings, { bridge: null, info: null, conn: { connected: false, detail: 'offline' }, prefs: DEFAULTS, update: () => {} }),
  );
  assert.ok(html.includes('Connectors &amp; CLIs'), 'expected Connectors & CLIs tab');
  assert.ok(html.includes('Routing &amp; Quotas'), 'expected Routing & Quotas tab');
  assert.ok(html.includes('config.toml'), 'expected config.toml tab');
});

test('specs/151 AC-9 (S5-fix): every role of the theme is listed with its live state, and unserved filters say Not live yet', () => {
  const info = fixtureInfo();
  const state = { agents: { b: { role: 'builder', state: 'running', task_id: 't1', endpoint: '', tier: '', model: 'claude-x', tokens: { input: 0, cache_read: 0, cache_write: 0, output: 0, thinking: 0 }, cost_usd: 0, calls: 1 } }, nodes: {}, councils: [], tasks: { t1: { id: 't1', flow: 'builder', prompt: 'build the thing', status: 'running' } } };
  const rows = roleRows(Object.keys(info.roles), [], {}, state);
  assert.equal(rows.length, 13, 'the 13 roles, and not the operator');
  assert.equal(rows.find((r) => r.role === 'builder')?.live, 'yes');
  assert.equal(rows.find((r) => r.role === 'scout')?.live, 'absent');
  const html = renderToStaticMarkup(createElement(TeamBody, { info, light: false, agents: rows, skills: [], problem: '', filter: '', setFilter: () => {}, open: () => {} }));
  assert.ok(html.includes(`All agents (${rows.length})`));
  assert.ok(html.includes('build the thing') && html.includes('No seat in this mission'), 'the live line is the state\'s, or says why there is none');
  assert.match(html, /<button[^>]*disabled=""[^>]*>Markdown \+ Tools<\/button>/);
  assert.ok(html.includes('Not live yet') && html.includes('class="team-grid"'));
});

test('specs/151 AC-10 (S5-fix): Settings opens on Connectors & CLIs, the matrix is reference, and no config.toml is invented', () => {
  const html = renderToStaticMarkup(createElement(Settings, { bridge: null, info: null, conn: { connected: false, detail: 'offline' }, prefs: DEFAULTS, update: () => {} }));
  assert.match(html, /aria-selected="true"[^>]*>Connectors &amp; CLIs/);
  assert.ok(html.includes('>reference</span>') && html.includes('cap-check yes'));
  const src = readFileSync(new URL('../src/screens/Settings.tsx', import.meta.url), 'utf8');
  assert.ok(!src.includes('Source of truth') && !/assignment = |enable_dynamic_scaling = /.test(src), 'no fixed config.toml text');
  assert.ok(src.includes('<NotLive label="Run delphi doctor" />') && src.includes('<NotLive label="Propose Ratified Changes (◆)"'));
});

test('badge-only (operator, 2026-12-11): the app draws chips and no seven-cell mascot', () => {
  for (const f of ['Badge.tsx', 'screens/Team.tsx', 'screens/Memory.tsx', 'avatar.ts', 'theme.css']) {
    assert.ok(!/Mascot|mascotRow|crownOf|\.mascot/.test(readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8')), f);
  }
});
