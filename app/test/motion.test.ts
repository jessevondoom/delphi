// Spec 138a AC-9: under the system's reduce-motion setting or `DELPHI_REDUCE_MOTION=1`, the card's deadline is a static time and
// nothing on the card moves. (The Work view and the title row's count are slice L1's.)
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { cardsOf, deadlineWords, stillMotion } from '../src/card.ts';
import { CardBody } from '../src/screens/Card.tsx';
import { clock } from '../src/view.ts';

test('spec 138a AC-9', () => {
  const deadline = Date.UTC(2026, 11, 4, 9, 14);
  const now = deadline - 200_000;
  // Still: the time alone. Moving: the time and what is left.
  assert.equal(deadlineWords(deadline, now, true, (ms) => clock(ms, 'UTC')), 'expires 09:14');
  assert.equal(deadlineWords(deadline, now, false, (ms) => clock(ms, 'UTC')), 'expires 09:14 · 3 min 20 s left');
  // Still when the bridge says the operator asked for it (`DELPHI_REDUCE_MOTION=1`, `NO_COLOR`), or the system does.
  const media = (reduce: boolean) => (q: string) => ({ matches: reduce && q === '(prefers-reduced-motion: reduce)' });
  assert.equal(stillMotion(true, media(false)), true);
  assert.equal(stillMotion(false, media(true)), true);
  assert.equal(stillMotion(undefined, media(false)), false);
  assert.equal(stillMotion(undefined, undefined), false);
  assert.equal(stillMotion(undefined, () => { throw new Error('no media'); }), false);
  // The card under reduce motion draws the time alone.
  const card = cardsOf([{ approval_id: 'ap_1', task_id: 't_1', role: 'builder', tier: 'red', tool: 'shell', pattern: 'shell *', summary: 's', payload: { command: 'x' }, payload_blake3: 'a'.repeat(64), workspace: 'ws_test', timeout_secs: 600 }])[0]!;
  const html = renderToStaticMarkup(createElement(CardBody, { card, info: fixtureInfo(), light: false, deadline, now, still: true, can: 'answer', outcome: null, elsewhere: null, open: {}, reason: '', armed: true, onShowAll: () => {}, onReason: () => {}, onAnswer: () => {} }));
  assert.match(html, /data-still="yes">expires \d\d:\d\d</);
  assert.ok(!html.includes('left<') && !/class="[^"]*\bbdg\b[^"]*"[^>]*data-anim/.test(html));
  // The view ticks once a second only when motion is allowed.
  const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');
  assert.match(view, /useEffect\(\(\) => \{\n\s+if \(still\) return;\n\s+const t = setInterval/);
  // No rule of the card's styles animates or transitions.
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const rules = css.split('}').filter((r) => /\.(answer-card|answers|answer|arg|arg-name|arg-value|arg-cut|ws-mark|quoted|covers|reason|card-facts|card-why|hash|outcome|cannot)\b/.test(r.split('{')[0] ?? ''));
  assert.ok(rules.length >= 10, 'the card\'s rules were found');
  for (const r of rules) assert.ok(!/animation|transition/.test(r), r);
});
