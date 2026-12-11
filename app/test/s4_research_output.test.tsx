import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Crumbs } from '../src/components/Page.tsx';
import { NotLive } from '../src/components/NotLive.tsx';
import type { Topic } from '../src/ency.ts';
import { EMPTY } from '../src/marks.ts';
import type { Item } from '../src/output.ts';
import { Encyclopedia, Home } from '../src/screens/Encyclopedia.tsx';
import { Output, Tile } from '../src/screens/Output.tsx';

test('specs/151 AC-7: Research home renders Research title and recessed search input', () => {
  const html = renderToStaticMarkup(createElement(Encyclopedia, { bridge: null, info: null, light: false, searchKb: () => {} }));
  assert.ok(html.includes('>Research</h1>'), 'expected Research heading');
  assert.ok(html.includes('search-input'), 'expected recessed search-input');
});

test('specs/151 AC-8: Work Output renders Work Output heading', () => {
  const html = renderToStaticMarkup(createElement(Output, { bridge: null, info: null, state: null, light: false }));
  assert.ok(html.includes('>Work Output</h1>'), 'expected Work Output heading');
});

test('specs/151 AC-7 (S4-fix): the front page draws its breadcrumb, search, Bookmarked Pages, Recently built and Topics & Knowledge Sources in order', () => {
  const t = (slug: string, title: string, built: number | null, due?: string) => ({ slug, title, built, version: 2, change: null, due }) as unknown as Topic;
  const topics = [t('tides', 'Tides', 1_765_000_000), t('lamps', 'Lighthouse lamps', 1_765_100_000, 'its sources changed')];
  const html = renderToStaticMarkup(createElement(Home, {
    bridge: null, go: () => {}, way: createElement(Crumbs, { trail: [{ label: 'Research' }] }), topics, marksSaid: '', problem: '', loaded: true,
    research: [], marks: EMPTY, mark: () => {}, searchKb: () => {},
  }));
  const order = ['class="breadcrumbs"', 'front-search', '>Bookmarked Pages<', '>Recently built<', '>Topics &amp; Knowledge Sources<', '>New and changed'].map((w) => html.indexOf(w));
  assert.ok(order.every((i, k) => i > 0 && (k === 0 || i > order[k - 1]!)), `front-page order: ${order}`);
  assert.ok(!/Featured/.test(html), 'no featured flag is served (specs/151 §9.3)');
  assert.match(html, /2 pages · [^<]*<\/span><\/span><span class="tag">Browse →<\/span>/, 'a topic group row with its page count and Browse');
  assert.ok(!html.includes('chip warn">due'), 'due is one colour (amber)');
  const src = readFileSync(new URL('../src/screens/Encyclopedia.tsx', import.meta.url), 'utf8');
  assert.ok(!src.includes('btn back') && src.includes('className="wiki-infobox no-print"') && src.includes('cls="expand-sec-btn"'));
});

test('specs/151 AC-8 (S4-fix): Work Output opens on the grid; a picture gets a large thumbnail, a recorded change a compact tile with relative time', () => {
  const html = renderToStaticMarkup(createElement(Output, { bridge: null, info: null, state: null, light: false }));
  assert.ok(html.includes('class="out-grid"') && html.includes('class="narrow-col"'));
  const now = Date.parse('2026-12-11T12:00:00Z');
  const tile = (files: string[]) => renderToStaticMarkup(createElement(Tile, { x: { key: 'k', group: 'change', title: 'x', detail: '', at_ms: now - 4 * 60_000, files, status: 'done' } as Item, by: null, now, canBrowse: true, pick: () => {}, act: () => {} }));
  assert.ok(tile(['a.png']).includes('class="out-thumb"') && tile(['a.png']).includes('tag kind blue') && tile(['a.png']).includes('>Review Inline<'));
  const change = tile(['src/x.rs']);
  assert.ok(change.includes('card out-tile compact') && !change.includes('out-thumb') && change.includes('tag kind amber'));
  assert.match(change, /title="[^"]+">4m ago</, 'relative, the absolute time on hover');
  assert.match(renderToStaticMarkup(createElement(NotLive, { label: 'Approve Direction', tone: 'primary' })), /<button[^>]*disabled=""[^>]*>Approve Direction<\/button><span class="tag not-live">Not live yet/);
  assert.ok(readFileSync(new URL('../src/screens/Output.tsx', import.meta.url), 'utf8').includes('<NotLive label="Approve Direction"'));
});
