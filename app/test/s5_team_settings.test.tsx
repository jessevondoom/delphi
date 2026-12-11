import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { DEFAULTS } from '../src/prefs.ts';
import { Settings } from '../src/screens/Settings.tsx';
import { TeamBody } from '../src/screens/Team.tsx';

test('specs/151 AC-9: TeamBody renders Agents & Skills, layer pills, and recessed skill search', () => {
  const html = renderToStaticMarkup(
    createElement(TeamBody, {
      info: null,
      light: false,
      agents: [],
      skills: [{ name: 'spec-driven-build', path: 'skills/spec-driven-build/SKILL.md', source: 'system' }],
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
