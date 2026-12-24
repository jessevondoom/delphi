import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { roleRows } from '../src/team.ts';
import { Settings } from '../src/screens/Settings.tsx';
import { AgentPage, TeamBody, freshWords } from '../src/screens/Team.tsx';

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

test('specs/151 AC-9 (S5-fix): every role of the theme with each of its seats, how fresh the state is, and unserved filters drawn disabled', () => {
  const info = fixtureInfo();
  const seat = (id: string, prompt: string) => ({ role: 'builder', state: 'running', task_id: id, endpoint: '', tier: '', model: 'claude-x', tokens: { input: 0, cache_read: 0, cache_write: 0, output: 0, thinking: 0 }, cost_usd: 0, calls: 1 });
  const state = { agents: { b1: seat('t1', ''), b2: seat('t2', '') }, nodes: {}, councils: [], tasks: { t1: { id: 't1', flow: 'builder', prompt: 'build the thing', status: 'running' }, t2: { id: 't2', flow: 'builder', prompt: 'build another', status: 'running' } } };
  const rows = roleRows(Object.keys(info.roles), [], {}, state);
  assert.equal(rows.length, 13, 'the 13 roles, and not the operator');
  assert.equal(rows.find((r) => r.role === 'builder')?.seats.length, 2);
  assert.equal(rows.find((r) => r.role === 'scout')?.live, 'absent');
  const at = Date.parse('2026-12-11T12:34:00Z');
  const html = renderToStaticMarkup(createElement(TeamBody, { info, light: false, agents: rows, skills: [], problem: '', filter: '', setFilter: () => {}, open: () => {}, live: freshWords(true, false, at) }));
  assert.ok(html.includes('All agents (13)') && html.includes('class="team-grid"'));
  assert.ok(html.includes('2 seats') && html.includes('build the thing') && html.includes('build another'), 'every seat of a role');
  assert.ok(html.includes('No seat in this mission') && html.includes('Not connected: live state as of'), 'why there is no live line, and how fresh it is');
  assert.ok(!html.includes('no manifest indexed'));
  assert.match(html, /<button[^>]*disabled=""[^>]*>Markdown \+ Tools<\/button>/);
  assert.equal(freshWords(false, true, 0).startsWith('No mission state'), true);
  const page = renderToStaticMarkup(createElement(AgentPage, { bridge: null, info, light: false, a: rows.find((r) => r.role === 'builder')!, home: { label: 'Agents & Skills', go: () => {} }, fresh: 'x' }));
  // Teach Lesson is live since 151-A3 S9 (§11.4): an enabled toggle for the teach box.
  assert.match(page, /<button type="button" class="btn primary" aria-expanded="false">Teach Lesson<\/button>/);
  assert.ok(page.includes('class="breadcrumbs"') && page.indexOf('view-head') < page.indexOf('breadcrumbs'));
});

test('specs/151 AC-10 (S5-fix): Settings opens on Connectors & CLIs, the table is what Delphi supports, and no config.toml is invented', () => {
  const draw = (tab?: 'toml' | 'routing') => renderToStaticMarkup(createElement(Settings, { bridge: null, info: null, conn: { connected: false, detail: 'offline' }, prefs: DEFAULTS, update: () => {}, tab }));
  const html = draw();
  assert.match(html, /aria-selected="true"[^>]*>Connectors &amp; CLIs/);
  assert.ok(html.includes('This is what Delphi supports, not what is set up on this computer.') && html.includes('>Connect…<'));
  const toml = draw('toml');
  assert.ok(!/Source of truth|assignment = |enable_dynamic_scaling = /.test(toml), 'no fixed config.toml text');
  assert.match(toml, /<button[^>]*disabled=""[^>]*>Run delphi doctor<\/button>/);
  assert.match(toml, /<button[^>]*disabled=""[^>]*>Propose Ratified Changes \(◆\)<\/button>/);
  assert.match(draw('routing'), /<code>assignment<\/code><span class="rel-time push">set at a terminal/);
});

test('badge-only (operator, 2026-12-11): the app draws chips and no seven-cell mascot', () => {
  for (const f of ['Badge.tsx', 'screens/Team.tsx', 'screens/Memory.tsx', 'avatar.ts', 'theme.css']) {
    assert.ok(!/Mascot|mascotRow|crownOf|\.mascot/.test(readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8')), f);
  }
});
