// Spec 138a §2.2, AC-5 and AC-9: the fixes from the red-team read of #990 (P1 combining marks, P2 direction, look-alike letters,
// the description's length, every view, reduce motion; P3 one answer at a time, the guard on focus, the pattern's words, copying
// and numbers, scoped styles).
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureInfo, inertBridge, type Bridge } from '../src/bridge.ts';
import { cardFields, cardsOf, fieldsOf, sessionStill, stillMotion, watchMotion, type Card } from '../src/card.ts';
import { MARKS_MAX, SUMMARY_MAX, escapeDeep, visible } from '../src/inert.ts';
import { CardBody, type BodyProps } from '../src/screens/Card.tsx';
import type { Envelope } from '../src/types.ts';

const H = 'cd'.repeat(32);
const card = (over: Record<string, unknown> = {}): Card => cardsOf([{
  approval_id: 'ap_1', task_id: 't_1', role: 'builder', tier: 'amber', tool: 'shell', pattern: 'shell rm', summary: 'clean up',
  payload: { command: 'rm -rf ./build' }, payload_blake3: H, workspace: 'ws_test', timeout_secs: 600, similar_allowed: true, session_allowed: true, ...over,
}])[0]!;
const draw = (c: Card, over: Partial<BodyProps> = {}): string => renderToStaticMarkup(createElement(CardBody, {
  card: c, info: fixtureInfo(), light: false, deadline: 0, now: 0, still: true, can: 'answer', outcome: null, elsewhere: null, open: {}, reason: '', armed: true,
  onShowAll: () => {}, onReason: () => {}, onAnswer: () => {}, ...over,
}));
const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
const rule = (selector: string): string => {
  const at = css.indexOf(`${selector} {`);
  assert.ok(at >= 0, `${selector} has a rule`);
  return css.slice(at, css.indexOf('}', at));
};
const view = readFileSync(new URL('../src/screens/Card.tsx', import.meta.url), 'utf8');

test('spec 138a AC-5 red-team P1: stacked combining marks, enclosing marks and invisible characters are escaped, and the card clips its text', () => {
  // Zalgo text over a command: every mark of a run longer than two is escaped, so the command reads as written.
  const zalgo = 'r\u0336\u0337\u0338\u0321\u0322\u0327\u0328\u0334\u0335m -\u0489rf ~';
  const html = draw(card({ payload: { command: zalgo } }));
  for (const ch of Array.from(zalgo).filter((c) => /[\p{Mn}\p{Me}]/u.test(c))) assert.ok(!html.includes(ch), `U+${ch.codePointAt(0)!.toString(16)} is drawn raw`);
  assert.ok(html.includes('\\u{336}') && html.includes('\\u{328}'), html);
  assert.ok(html.includes('\\u{489}'), 'an enclosing mark is escaped even alone');
  // Two marks on one letter (Vietnamese, for one) are written text; a third is not.
  assert.equal(MARKS_MAX, 2);
  assert.deepEqual(visible('e\u0302\u0301'), [{ t: 'text', s: 'e\u0302\u0301' }]);
  assert.deepEqual(visible('e\u0302\u0301\u0300').map((p) => p.t), ['text', 'esc', 'esc', 'esc']);
  assert.deepEqual(visible('\u0301x').map((p) => p.t), ['esc', 'text'], 'a mark with no letter under it is escaped');
  // Always escaped: variation selectors, the combining grapheme joiner, the blank Braille pattern.
  for (const ch of ['\uFE00', '\uFE0F', '\u{E0100}', '\u{E01EF}', '\u034F', '\u2800']) {
    const p = visible(`a${ch}b`);
    assert.deepEqual(p.map((x) => x.t), ['text', 'esc', 'text'], `U+${ch.codePointAt(0)!.toString(16)}`);
  }
  // What a field, a pattern or the description could draw outside its box is clipped there.
  for (const sel of ['.answer-card .arg-value', '.answer-card .covers', '.answer-card .quoted']) assert.match(rule(sel), /overflow: hidden/, sel);
});

test('spec 138a AC-5 red-team P2: the action is laid out in the order it is held, whatever its direction', () => {
  for (const sel of ['.answer-card .arg-value', '.answer-card .covers .mono', '.answer-card .card-facts dd']) assert.match(rule(sel), /unicode-bidi: bidi-override; direction: ltr/, sel);
  // `/etc/א 1 ב/x`: the letters are drawn in the order they are held and each is marked as not ASCII.
  const html = draw(card({ payload: { path: '/etc/א 1 ב/x' } }));
  assert.match(html, /<span>\/etc\/<\/span><span class="letter-mark" data-code="U\+05D0"[^>]*>א<\/span><span> 1 <\/span><span class="letter-mark" data-code="U\+05D1"[^>]*>ב<\/span><span>\/x<\/span>/);
});

test('spec 138a AC-5 red-team P2: a letter that is not ASCII is marked in the tool, the pattern, the argument names and values', () => {
  const html = draw(card({ tool: 'shеll', pattern: 'shell curl gіthub.com', payload: { 'сwd': '/tmp', url: 'https://gіthub.com/x' } }));
  // Cyrillic і (U+0456) in a host, Cyrillic с (U+0441) in a key, Cyrillic е (U+0435) in the tool.
  assert.equal((html.match(/data-code="U\+0456"/g) ?? []).length, 3, 'the pattern, beside both answers it covers, and the argument');
  assert.match(html, /<div class="arg-name"><span class="letter-mark" data-code="U\+0441"[^>]*>с<\/span><span>wd<\/span>/);
  assert.match(html, /<dd class="mono"><span>sh<\/span><span class="letter-mark" data-code="U\+0435"/);
  // The agent's own words are not marked letter by letter: they are labelled as the agent's.
  assert.ok(!draw(card({ summary: 'Ελληνικά' })).includes('letter-mark'));
  assert.deepEqual(visible('gіthub').map((p) => p.t), ['text'], 'only where asked');
});

test('spec 138a AC-5 red-team P2: a long description is cut with its head, its tail and a count, under the action', () => {
  const long = 'A'.repeat(300) + 'm'.repeat(2000) + 'Z'.repeat(150);
  const html = draw(card({ summary: long }));
  assert.ok(SUMMARY_MAX < 1200);
  assert.match(html, /\[… 2,110 characters hidden …\]/);
  assert.ok(!html.includes('m'.repeat(2000)) && html.includes('Z'.repeat(100)));
  assert.match(html, /<button[^>]*>Show all \(2,450 characters\)<\/button>/);
  const action = html.indexOf('The action, as the daemon built it');
  const said = html.indexOf('Agent&#x27;s description');
  const buttons = html.indexOf('class="answers"');
  assert.ok(action < said && said < buttons, 'the action, then the description, then the buttons');
  assert.ok(draw(card({ summary: long }), { open: { '\u0000summary': true } }).includes('m'.repeat(2000)), 'shown whole once opened');
});

test('spec 138a AC-5 red-team P2: every view draws what the daemon sends with hidden characters escaped', async () => {
  const hostile = 'run \u202Etxt.exe\u0007';
  const b = await fixtureBridge();
  const raw: Bridge = {
    ...b,
    state: async () => ({ ...(await b.state()), approvals: { ap_1: { role: 'builder', summary: hostile, since_ms: 1 } } }),
    ency: async () => ({ title: hostile, nested: [{ text: hostile }] }),
    approvals: async () => [{ summary: hostile }],
  };
  const seen: Envelope[] = [];
  const shown = inertBridge(raw);
  const s = await shown.state();
  assert.equal(s.approvals!.ap_1!.summary, 'run \\u{202E}txt.exe\\u{7}');
  assert.deepEqual(await shown.ency('pages.get', {}), { title: 'run \\u{202E}txt.exe\\u{7}', nested: [{ text: 'run \\u{202E}txt.exe\\u{7}' }] });
  // The cards are the card view's to draw: each hidden character as a mark of its own, from the text the hash covers.
  assert.deepEqual(await shown.approvals(), [{ summary: hostile }]);
  const off = inertBridge({ ...raw, subscribe: (l) => { l.event({ type: 'task.output', timestamp: '', payload: { text: hostile, files: [hostile] } }); return () => {}; } })
    .subscribe({ event: (e) => seen.push(e), conn: () => {}, resync: () => {} });
  off();
  assert.deepEqual(seen[0]!.payload, { text: 'run \\u{202E}txt.exe\\u{7}', files: ['run \\u{202E}txt.exe\\u{7}'] });
  assert.equal(escapeDeep('already \\u{202E} escaped'), 'already \\u{202E} escaped', 'escaping twice changes nothing');
  // The window opens its bridge through this; the Decisions list's waiting rows and Activity's file lines escape as well.
  const src = readFileSync(new URL('../src/bridge.ts', import.meta.url), 'utf8');
  assert.match(src, /return inertBridge\(appBridge\(\)\);/);
  assert.match(src, /return inertBridge\(await fixtureBridge\(\)\);/);
  const activity = readFileSync(new URL('../src/screens/Activity.tsx', import.meta.url), 'utf8');
  assert.match(readFileSync(new URL('../src/screens/Decisions.tsx', import.meta.url), 'utf8'), /\{escapeHidden\(r\.title\)\}/);
  assert.match(activity, /\{escapeHidden\(e\.code\)\}/);
});

test('spec 138a AC-9 red-team P2: the workspace setting and a change of the system setting still the card', () => {
  assert.equal(sessionStill({ reduce_motion: true }), true);
  assert.equal(sessionStill({ reduce_motion: false }), false);
  assert.equal(sessionStill(null), false);
  assert.equal(sessionStill({ reduce_motion: 'yes' }), false);
  // The system setting is listened to: a change calls back, and stopping removes the listener.
  let matches = false;
  const listeners = new Set<() => void>();
  const list = { get matches() { return matches; }, addEventListener: (_: 'change', f: () => void) => listeners.add(f), removeEventListener: (_: 'change', f: () => void) => listeners.delete(f) };
  const asked: string[] = [];
  const media = (q: string) => { asked.push(q); return list; };
  let changes = 0;
  const stop = watchMotion(media, () => { changes++; });
  assert.deepEqual(asked, ['(prefers-reduced-motion: reduce)']);
  assert.equal(stillMotion(false, media), false);
  matches = true;
  listeners.forEach((f) => f());
  assert.equal(changes, 1);
  assert.equal(stillMotion(false, media), true);
  stop();
  assert.equal(listeners.size, 0);
  assert.doesNotThrow(() => watchMotion(undefined, () => {})());
  assert.doesNotThrow(() => watchMotion(() => { throw new Error('no media'); }, () => {})());
  // The view reads the workspace's setting from the session's snapshot and listens for the system's.
  assert.match(view, /stillMotion\(info\?\.reduce_motion \|\| workspaceStill, media\(\)\)/);
  assert.match(view, /bridge\.session\(\)\.then\(\(s\) => \{ if \(!gone\) setWorkspaceStill\(sessionStill\(s\)\); \}/);
  assert.match(view, /useEffect\(\(\) => watchMotion\(media\(\), \(\) => tick\(\(n\) => n \+ 1\)\), \[\]\);/);
});

test('spec 138a AC-5 red-team P3: one answer at a time, and the guard waits again on focus and when the window is shown', () => {
  assert.match(view, /inFlight\.current \|\| outcome\?\.kind === 'sending'\) return;\n\s+inFlight\.current = true;\n\s+setOutcome\(\{ kind: 'sending', decision: d \}\);\n\s+setNonce\(null\);\n\s+bridge\.answer\(/);
  // The view listens through `watchMoves` (spec 138a-A1), on the window and the document, which listens for each of them.
  assert.match(view, /return watchMoves\(moved, \{ win: window, doc: document, /);
  const moves = readFileSync(new URL('../src/card.ts', import.meta.url), 'utf8').split('export function watchMoves(')[1] ?? '';
  for (const ev of [/s\.win\?\.addEventListener\('resize', moved\)/, /s\.win\?\.addEventListener\('focus', moved\)/, /s\.doc\?\.addEventListener\('visibilitychange', moved\)/]) assert.match(moves, ev);
});

test('spec 138a AC-5 red-team P3: numbers are the daemon\'s digits, copying keeps the whitespace, and the styles stay on the card', () => {
  // The bridge sends each field's text; the card draws it rather than what JavaScript made of the number.
  const c = cardsOf([{ approval_id: 'ap_1', payload: { n: 12345678901234567000 }, payload_fields: [['n', '12345678901234567891']], payload_blake3: H, workspace: 'ws_test' }])[0]!;
  assert.deepEqual(cardFields(c), [{ name: 'n', value: '12345678901234567891' }]);
  const html = draw(c);
  assert.ok(html.includes('12345678901234567891') && !html.includes('may not show to the last digit'));
  // Without the bridge's text (the sample bridge), a number JavaScript may have changed is marked.
  assert.deepEqual(fieldsOf({ big: 2 ** 60, small: 7, f: { x: 0.1 } }).map((f) => [f.name, !!f.approx]), [['big', true], ['f', true], ['small', false]]);
  assert.match(draw(card({ payload: { big: 2 ** 60 } })), /may not show to the last digit/);
  assert.equal(cardsOf([{ approval_id: 'ap_1', payload: {}, payload_fields: [['n', 5]], payload_blake3: H, workspace: 'ws_test' }])[0]!.fields, undefined, 'fields of another shape are not used');
  // A mark is drawn by the style sheet and the real whitespace is in the page: nothing of the card is unselectable.
  assert.match(rule('.answer-card .ws-mark::before'), /content: attr\(data-mark\)/);
  assert.ok(!/user-select:\s*none/.test(css.slice(css.indexOf('/* The card view (spec 138a'))), 'no rule of the card drops text from a copy');
  // Every rule of the card is scoped to it, and the encyclopedia's `.quoted` is the one it had.
  const block = css.slice(css.indexOf('/* The card view (spec 138a'));
  const selectors = block.split('}').map((r) => r.replace(/\/\*[\s\S]*?\*\//g, '').split('{')[0]!.trim()).filter((s) => s && !s.startsWith('@media'));
  const cardRules = selectors.slice(0, selectors.findIndex((s) => !s.startsWith('.answer-card')));
  assert.ok(cardRules.length >= 20, 'the card\'s rules were found');
  assert.equal((css.match(/^\.quoted \{/gm) ?? []).length, 1, 'one unscoped .quoted rule: the encyclopedia\'s');
});
