// Spec 138b H1, AC-22: the shared hostile fixture (`test/hostile.ts`) renders inert in every existing view, by A2's rules: markup
// stays text, bidirectional, control and zero-width characters are escaped, stacked and enclosing marks are escaped, a look-alike
// is marked, and a cut field is cut by character with a count. Every view this spec adds joins `VIEWS` below and is drawn here.
import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureDaemons, fixtureInfo, inertBridge, type Bridge } from '../src/bridge.ts';
import { cardsOf as cardList } from '../src/card.ts';
import { addressShown, escapeDeep, escapeHidden, visible } from '../src/inert.ts';
import { Rich } from '../src/Rich.tsx';
import { UpdateBanner } from '../src/UpdateBanner.tsx';
import { Activity } from '../src/screens/Activity.tsx';
import { CardBody } from '../src/screens/Card.tsx';
import { Council } from '../src/screens/Council.tsx';
import { Orphans, SourceText } from '../src/screens/Encyclopedia.tsx';
import { Settings } from '../src/screens/Settings.tsx';
import { Cards } from '../src/screens/Start.tsx';
import { Work } from '../src/screens/Work.tsx';
import { Workspaces } from '../src/screens/Workspaces.tsx';
import type { Envelope, OState } from '../src/types.ts';
import { cardsOf } from '../src/work.ts';
import type { WorkspaceList } from '../src/workspaces.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { HOSTILE, LOOK_ALIKE_URL, assertEscaped, assertInert } from './hostile.ts';

const sim = JSON.parse(readFileSync(new URL('../src/fixture/sim.json', import.meta.url), 'utf8')) as { state: OState; events: Envelope[] };
/** The keys whose strings are words an agent, a page, a host or a daemon wrote: each gets the fixture. */
const TEXT = new Set(['text', 'prompt', 'flow', 'summary', 'proposition', 'synthesis', 'lens_note', 'files', 'error', 'workspace_name', 'name', 'detail', 'mission', 'note', 'by', 'resolution', 'path', 'workspace']);
function poison<T>(v: T, key = ''): T {
  if (typeof v === 'string') return (TEXT.has(key) ? `${v}\n${HOSTILE}` : v) as T;
  if (Array.isArray(v)) return v.map((x) => poison(x, key)) as T;
  if (v && typeof v === 'object') return Object.fromEntries(Object.entries(v).map(([k, x]) => [k, poison(x, k)])) as T;
  return v;
}
/** What a view is given: the fixture's words in every text field, through the one gate every daemon reply passes (`inertBridge`). */
const shown = <T,>(v: T): T => escapeDeep(poison(v));
const draw = (el: ReactElement): string => renderToStaticMarkup(el);
const H = 'cd'.repeat(32);
const conn = { connected: true, detail: `attached\n${HOSTILE}`, paired: 'mac', grants: ['read', 'answer', 'control'] };

/**
 * Every view of the app, and how this suite reaches it. `drawn`: rendered here with the fixture. `reads`: the view draws only what
 * it reads through the bridge after it is shown, so the fixture is put through every read of `inertBridge` (the next test) and
 * the view's own text is drawn as React text nodes (the source check). A new view file fails the suite until it is listed.
 */
const VIEWS: Record<string, 'drawn' | 'reads' | 'no text'> = {
  'screens/Card.tsx': 'drawn', 'screens/Work.tsx': 'drawn', 'screens/Activity.tsx': 'drawn', 'screens/Council.tsx': 'drawn',
  'screens/Encyclopedia.tsx': 'drawn', 'DocView.tsx': 'drawn', 'screens/Memory.tsx': 'drawn', 'Rich.tsx': 'drawn',
  'screens/Settings.tsx': 'drawn', 'screens/Start.tsx': 'drawn', 'screens/Workspaces.tsx': 'drawn', 'UpdateBanner.tsx': 'drawn',
  'screens/Team.tsx': 'reads', 'screens/Knowledge.tsx': 'reads', 'screens/Output.tsx': 'reads', 'RetrievalQuality.tsx': 'reads',
  'EncyParts.tsx': 'reads', 'Jobs.tsx': 'reads', 'App.tsx': 'reads',
  'Badge.tsx': 'no text', 'KindIcon.tsx': 'no text', 'PairCode.tsx': 'no text', 'main.tsx': 'no text',
};

test('spec 138b AC-22 every view of the app is in the suite', () => {
  const files = [...readdirSync(new URL('../src/', import.meta.url)).filter((f) => f.endsWith('.tsx')), ...readdirSync(new URL('../src/screens/', import.meta.url)).filter((f) => f.endsWith('.tsx')).map((f) => `screens/${f}`)];
  assert.deepEqual(files.sort(), Object.keys(VIEWS).sort(), 'a view was added or removed: list it in VIEWS and draw it with the fixture');
  // No view turns text into markup, runs a string, opens a window or moves the page; a link is a button that calls the bridge.
  for (const f of files) {
    const src = readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
    assert.ok(!/dangerouslySetInnerHTML|innerHTML|outerHTML|insertAdjacentHTML|document\.write|\beval\(|new Function|srcDoc|<(a|iframe|object|embed|base)[\s>]|<[a-z][\w-]*\s[^>]*\b(href|target|action|formAction)=|window\.open|location\.(href|assign|replace)\s*[=(]/.test(src), `${f} has a way for text to become markup or move the page`);
    // A form is the operator's typing, handled in the window: it is never submitted (the policy's `form-action 'none'`).
    for (const form of src.matchAll(/<form\b[^>]*>/g)) assert.match(form[0], /onSubmit=\{/, `${f}: ${form[0]}`);
  }
});

test('spec 138b AC-22 every read the window makes passes the fixture through inertBridge', async () => {
  const b = await fixtureBridge();
  const reply = () => Promise.resolve(poison({ text: 'x', nested: [{ summary: 'y', files: ['z'] }], name: 'n' }));
  // Every member of the bridge, by what it hands the window: a read (escaped here), the cards (drawn by the card view's own
  // marks, tested below), the operator's own marks, or an act that hands back no text of another's.
  const READS = ['info', 'state', 'snapshot', 'session', 'kb', 'ency', 'request', 'drive', 'daemons', 'workspaces'] as const;
  const OTHER = ['kind', 'needs', 'subscribe', 'approvals', 'answer', 'marks', 'saveMarks', 'exportPage', 'print', 'reveal', 'open', 'openUrl', 'attach', 'startWorkspace'];
  for (const k of Object.keys(b)) assert.ok([...READS, ...OTHER].includes(k), `the bridge gained ${k}: say what it hands the window and test it here`);
  for (const k of READS) assert.ok(k in b, k);
  const app = readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8');
  for (const k of app.matchAll(/^ {4}(\w+)(?::|\()/gm)) assert.ok([...READS, ...OTHER].includes(k[1]!), `the app's bridge gained ${k[1]}: say what it hands the window and test it here`);
  const raw = Object.fromEntries(Object.keys(b).map((k) => [k, typeof (b as unknown as Record<string, unknown>)[k] === 'function' ? reply : (b as unknown as Record<string, unknown>)[k]])) as unknown as Bridge;
  const gate = inertBridge(raw);
  for (const r of READS) assertEscaped(leaves(await (gate[r] as (...a: unknown[]) => Promise<unknown>)('x', {})), `the ${r} read`);
  // Events and the connection reach the window through the same gate.
  const seen: unknown[] = [];
  inertBridge({ ...raw, subscribe: (l) => { l.event({ type: 'task.output', timestamp: '', payload: poison({ text: 'x' }) }); l.conn(poison({ connected: true, detail: 'x' })); return () => {}; } })
    .subscribe({ event: (e) => seen.push(e), conn: (c) => seen.push(c), resync: () => {} })();
  assert.equal(seen.length, 2);
  for (const s of seen) assertEscaped(leaves(s), 'an event or the connection');
});

/** Every string in a value, one per line: what a view could draw from it. */
function leaves(v: unknown): string {
  if (typeof v === 'string') return v;
  if (Array.isArray(v)) return v.map(leaves).join('\n');
  if (v && typeof v === 'object') return Object.values(v).map(leaves).join('\n');
  return '';
}

test('spec 138b AC-22 the card draws the fixture inert, marks the look-alike and cuts by character', () => {
  const long = `${HOSTILE}\n${'😀'.repeat(1500)}`;
  const card = cardList([{ approval_id: 'ap_1', task_id: 't_1', role: 'builder', tier: 'red', tool: HOSTILE, pattern: HOSTILE, summary: HOSTILE, payload: { url: LOOK_ALIKE_URL, body: HOSTILE, long }, payload_blake3: H, workspace: 'ws_test', timeout_secs: 60 }])[0]!;
  const props = { card, info: fixtureInfo(), light: false, deadline: 0, now: 0, still: true, can: 'answer' as const, outcome: null, elsewhere: null, open: {}, reason: '', armed: true, onShowAll: () => {}, onReason: () => {}, onAnswer: () => {} };
  const html = draw(createElement(CardBody, props));
  assertInert(html, 'card');
  assert.match(html, /data-code="U\+0456"/, 'the look-alike host is marked');
  // A cut field says how much is hidden and never splits a character in two.
  assert.match(html, /characters hidden/);
  assert.ok(!/[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]/.test(html), 'no half of a character is drawn');
  assertInert(draw(createElement(CardBody, { ...props, open: { long: true, '\u0000summary': true } })), 'card, shown whole');
  // Everything a card escapes is escaped in every other view too.
  for (const p of visible(HOSTILE)) if (p.t === 'esc') assert.ok(!escapeHidden(HOSTILE).includes(String.fromCodePoint(parseInt(p.s.slice(3, -1), 16))) || /[‌‍︎️]/.test(String.fromCodePoint(parseInt(p.s.slice(3, -1), 16))), p.s);
});

test('spec 138b AC-22 Work, Activity and Council draw the fixture inert', () => {
  const state = shown(sim.state);
  const events = shown(sim.events);
  // The cards' ids come from `approval.list`, which the card view draws itself: Work shows them escaped.
  const task = Object.values(state.tasks).find((t) => !t.ended_ms && !['done', 'failed', 'cancelled'].includes(t.status)) ?? Object.values(state.tasks)[0]!;
  const cards = cardsOf([{ approval_id: `ap_1${HOSTILE}`, task_id: task.id }]);
  assertInert(draw(createElement(Work, { bridge: null, state, cards, conn, now: 0, events, openCard: () => {} })), 'Work');
  assertInert(draw(createElement(Work, { bridge: null, state, cards, conn, now: 0, events })), 'Work, without the card view');
  assertInert(draw(createElement(Activity, { bridge: null, info: fixtureInfo(), state, events, light: false, openCard: () => {} })), 'Activity');
  for (const pick of state.councils.keys()) assertInert(draw(createElement(Council, { info: fixtureInfo(), state, events, light: false, pick })), `Council ${pick}`);
  // A long reply is folded by character, with the count of characters.
  const reply: Envelope = { type: 'task.output', timestamp: '2026-12-05T00:00:00Z', task_id: task.id, agent: 'builder', payload: { text: escapeHidden(`${'😀'.repeat(700)}${HOSTILE}`) } };
  const folded = draw(createElement(Activity, { bridge: null, info: fixtureInfo(), state, events: [reply], light: false }));
  assertInert(folded, 'a folded reply', false);
  assert.ok(!/[\uD800-\uDBFF](?![\uDC00-\uDFFF])/.test(folded), 'the fold does not split a character');
  assert.match(folded, new RegExp(`Show all \\(${Array.from(reply.payload.text as string).length.toLocaleString('en')} characters\\)`));
});

test('spec 138b AC-22 the Encyclopedia, DocView, Memory and Mermaid draw the fixture inert, and a look-alike address is marked', async () => {
  const b = await fixtureBridge();
  const bridge: Bridge = { ...b, openUrl: async () => {} };
  const text = `# ${HOSTILE}\n\n${HOSTILE}\n\n\`\`\`mermaid\ngraph TD\n  A["${HOSTILE.replace(/\n/g, ' ')}"] --> B\n  click A href "javascript:alert(1)"\n\`\`\`\n`;
  for (const [view, ctx] of [['Encyclopedia', { bridge, cite: () => {}, openPage: () => {}, anchors: true }], ['DocView', { bridge, docPath: 'docs/notes.md', openDoc: () => {} }], ['Memory', undefined]] as const) {
    const html = draw(createElement(Rich, { text, ctx }));
    assertInert(html, view);
    // The look-alike host is written with its code point, in the open and on the link.
    assert.ok(html.includes('(address: https://gі[U+0456]thub.com/delphi)'), `${view}: ${html.slice(html.indexOf('the repo') - 40, html.indexOf('the repo') + 200)}`);
  }
  assert.equal(addressShown('https://github.com/x'), 'https://github.com/x', 'an ASCII address is shown as it is');
  assertInert(draw(createElement(SourceText, { text: shown({ text: 'source' }).text, quote: 'source' })), 'a source');
  assertInert(draw(createElement(Orphans, { orphans: [shown({ claim: 'c-0123456789ab', quote: 'q', version: '1', date: '', why: 'x', text: 'q' })].map((o) => ({ ...o, quote: o.text })) })), 'orphaned anchors');
});

test('spec 138b AC-22 Settings, the start screen, the workspace list and the update banner draw the fixture inert', () => {
  const info = shown({ ...fixtureInfo(), workspace: '~/w', workspace_name: 'w', version: '0.7.0' });
  assertInert(draw(createElement(Settings, { bridge: null, info, conn: shown(conn), prefs: DEFAULTS, update: () => {} })), 'Settings', false);
  const list = shown({ daemons: fixtureDaemons(0), home: '~/.delphi' });
  assertInert(draw(createElement(Cards, { list: list as never, now: 0, current: null, conn: null, onChoose: () => {} })), 'the start screen');
  const ws: WorkspaceList = shown({ home: '~/.delphi', not_shown: 0, overflow: null, workspaces: [{ hash: 'h1', name: 'w', state: 'running', path: '~/.delphi/workspaces/w', version: '0.7.0', needs_you: 1, started_from: 'launchd', pid: 4, selector: '--workspace w', command: 'delphi --workspace w' }] });
  assertInert(draw(createElement(Workspaces, { list: ws, current: null, conn: null, onChoose: () => {} })), 'the workspace list');
  assertInert(draw(createElement(UpdateBanner, { d: { ...list.daemons[0]!, update_available: '0.7.1' }, attached: false, paired: false })), 'the update banner', false);
});

test('spec 138b AC-22 every view escapes zero-width characters and stacked marks, and keeps the ones written languages need', () => {
  // Kept: two marks on a letter, the joiners of emoji and of Persian or Indic text, the text and emoji selectors.
  for (const ok of ['tiếng', 'ế', '👩‍💻', 'می‌خواهم', '❤️', 'क्षि']) assert.equal(escapeHidden(ok), ok, ok);
  // Escaped: what hides or smuggles text, a third mark, an enclosing mark, and a mark with no letter under it.
  assert.equal(escapeHidden('a​b⁠c﻿d\u{E0041}e'), 'a\\u{200B}b\\u{2060}c\\u{FEFF}d\\u{E0041}e');
  assert.equal(escapeHidden('ế̀'), 'e\\u{302}\\u{301}\\u{300}');
  assert.equal(escapeHidden('o⃝'), 'o\\u{20DD}');
  assert.equal(escapeHidden('́x y ́'), '\\u{301}x y \\u{301}');
  // Escaping twice changes nothing, so a view may escape what the bridge already escaped.
  assert.equal(escapeHidden(escapeHidden(HOSTILE)), escapeHidden(HOSTILE));
});
