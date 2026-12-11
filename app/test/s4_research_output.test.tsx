import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Encyclopedia } from '../src/screens/Encyclopedia.tsx';
import { Output } from '../src/screens/Output.tsx';

test('specs/151 AC-7: Research home renders Research title and recessed search input', () => {
  const html = renderToStaticMarkup(createElement(Encyclopedia, { bridge: null, info: null, light: false, searchKb: () => {} }));
  assert.ok(html.includes('>Research</h1>'), 'expected Research heading');
  assert.ok(html.includes('search-input'), 'expected recessed search-input');
});

test('specs/151 AC-8: Work Output renders Work Output heading', () => {
  const html = renderToStaticMarkup(createElement(Output, { bridge: null, info: null, state: null, light: false }));
  assert.ok(html.includes('>Work Output</h1>'), 'expected Work Output heading');
});

test('specs/151 AC-7 (S4-fix): the front page opens on its breadcrumb, then search, Bookmarked Pages and Topics & Knowledge Sources, with no back button', () => {
  const src = readFileSync(new URL('../src/screens/Encyclopedia.tsx', import.meta.url), 'utf8');
  const home = src.slice(src.indexOf('function Home('), src.indexOf('function ResearchCard('));
  const order = ['{way}', 'front-search', 'Bookmarked Pages', 'Recently built', 'Topics &amp; Knowledge Sources', 'New and changed'].map((w) => home.indexOf(w));
  assert.ok(order.every((i, k) => i > 0 && (k === 0 || i > order[k - 1]!)), `front-page order: ${order}`);
  // No "featured" flag is served: the section is named for what it is (specs/151 §9.3).
  assert.ok(!/Featured/.test(home));
  assert.ok(!src.includes('btn back'), 'breadcrumbs replace every back button');
  assert.ok(src.includes('<Crumbs trail={trail.map('), 'every level of the trail is a crumb');
  assert.ok(src.includes('className="wiki-infobox no-print"') && src.includes('cls="expand-sec-btn"'), 'sticky infobox and the + expand');
});

test('specs/151 AC-8 (S4-fix): Work Output opens on the grid and an item opens under breadcrumbs', () => {
  const html = renderToStaticMarkup(createElement(Output, { bridge: null, info: null, state: null, light: false }));
  assert.ok(html.includes('class="out-grid"'), 'the grid is the default');
  assert.ok(html.includes('class="narrow-col"'), 'a centred column');
  const src = readFileSync(new URL('../src/screens/Output.tsx', import.meta.url), 'utf8');
  assert.ok(!src.includes('btn back') && src.includes('<Crumbs trail='));
  // Approve Direction has no daemon method: it is drawn disabled and says so.
  assert.ok(src.includes('<NotLive label="Approve Direction"'));
});
