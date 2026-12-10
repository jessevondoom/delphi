import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { FOOTER_ITEM, NAV_GROUPS } from '../src/components/Chrome.tsx';

test('specs/151 AC-1: Option B sidebar defines the 4 groups and Settings footer', () => {
  assert.deepEqual(
    NAV_GROUPS.map((g) => ({ id: g.id, title: g.title, labels: g.items.map((i) => i.label) })),
    [
      { id: 'now', title: 'NOW', labels: ['Chat', 'Decisions', 'Councils'] },
      { id: 'knowledge', title: 'KNOWLEDGE', labels: ['Research', 'Missions', 'Work Output'] },
      { id: 'archive', title: 'ARCHIVE', labels: ['History', 'Handoffs'] },
      { id: 'team', title: 'TEAM', labels: ['Agents & Skills'] },
    ],
  );
  assert.deepEqual(FOOTER_ITEM, { key: 'settings', label: 'Settings' });
});

test('specs/151 AC-2: theme.css defines recessed input tokens for dark and light modes', () => {
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  for (const token of ['--field-bg:', '--field-border:', '--field-shadow:', '--focus-ring:']) {
    assert.ok(css.includes(token), `missing ${token} in theme.css`);
  }
  assert.ok(css.includes('.search-input'), 'missing .search-input rule');
});
