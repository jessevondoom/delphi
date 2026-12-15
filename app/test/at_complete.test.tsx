// Spec 138a §13.5 item 1 (slice D4), first spec 151-A3 §11.6 (slice S8): @ mentions in the composer, which has no "To" field. Pure
// tests of matching and picking, then the real Composer mounted with `react-dom/client` in the small DOM of test/mount-dom.ts, with a
// fake bridge: `@` at the start or after a space opens the interactive roles by badge, theme name and role ID, keys move and pick, a
// pick writes `@<name> ` into the text, Esc closes, an `@` inside a word stays literal, and the text box keeps focus and points at the
// active option. Send carries the text as typed and no target: the daemon routes it.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { createElement } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { atMatches, atMove, atPick, atQuery, atRoles, mentionOf } from '../src/atComplete.ts';
import { faceOf } from '../src/avatar.ts';
import type { Conn } from '../src/types.ts';
import { all, click, dispatch, find, installDom, type Element } from './mount-dom.ts';

const doc = installDom();
// The small DOM has no <select>: give each select its `options` and `value`, and each option its `value`, as a browser does (test-only).
const make = doc.createElement.bind(doc);
doc.createElement = (tag: string) => {
  const el = make(tag) as Element & Record<string, unknown>;
  if (tag === 'option') {
    Object.defineProperty(el, 'value', { get: () => el.getAttribute('value') ?? el.textContent, configurable: true });
    // One option of a single select is selected: selecting one clears the others.
    let on = false;
    Object.defineProperty(el, 'selected', { get: () => on, set: (v: boolean) => { if (v) for (const o of el.parentNode?.childNodes ?? []) if (o !== el) (o as unknown as { selected: boolean }).selected = false; on = v; }, configurable: true });
  }
  if (tag === 'select') {
    const opts = () => el.childNodes.filter((n) => (n as Element).tagName === 'option') as (Element & { selected?: boolean; value: string })[];
    Object.defineProperty(el, 'options', { get: opts, configurable: true });
    Object.defineProperty(el, 'value', { get: () => (opts().find((o) => o.selected) ?? opts()[0])?.value ?? '', set: (v: string) => { for (const o of opts()) o.selected = o.value === v; }, configurable: true });
  }
  return el;
};
// React reads `oninput` on the document to choose real input events over its old polyfill; the small DOM has none.
(doc as unknown as Record<string, unknown>).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Composer } = await import('../src/screens/Work.tsx');
const { AtList } = await import('../src/components/AtList.tsx');

const NAMES = { orchestrator: { name: 'Athena' }, builder: { name: 'Hephaestus' }, 'red-team': { name: 'Eris' }, scout: { name: 'Hermes-Scout' }, writer: { name: 'The Scribe' } };
const ROWS = atRoles(['orchestrator', 'builder', 'red-team', 'scout'], NAMES, (r) => `[${r[0]}]`);

test('spec 138a §13.5 the list opens on an @ at the start or after whitespace, while the caret is in that word', () => {
  assert.equal(atQuery('@'), '');
  assert.equal(atQuery('@bu'), 'bu');
  assert.equal(atQuery('@bu do it', 3), 'bu');
  assert.equal(atQuery('@bu do it'), null, 'caret past the word: closed');
  assert.equal(atQuery('@bu do it', 0), null, 'caret before the @: closed');
  assert.equal(atQuery('hi @bu'), 'bu', 'after a space: a mention');
  assert.equal(atQuery('hi\n@'), '', 'after a newline: a mention');
  assert.equal(atQuery('mail ops@bu'), null, 'inside a word (an address): literal');
  assert.equal(atQuery('@@bu'), null);
  assert.equal(atQuery(''), null);
});

test('spec 138a §13.5 roles carry their badge and theme name (role ID when none) and filter by ID or name, prefix first', () => {
  assert.deepEqual(atRoles(['builder', 'writer'], NAMES, () => '•_•'), [{ role: 'builder', name: 'Hephaestus', badge: '•_•' }, { role: 'writer', name: 'The Scribe', badge: '•_•' }]);
  assert.deepEqual(atRoles(['builder'], null), [{ role: 'builder', name: 'builder', badge: '' }]);
  assert.deepEqual(atMatches(ROWS, '').map((r) => r.role), ['orchestrator', 'builder', 'red-team', 'scout']);
  assert.deepEqual(atMatches(ROWS, 'bu').map((r) => r.role), ['builder']);
  assert.deepEqual(atMatches(ROWS, 'HEPH').map((r) => r.role), ['builder'], 'by display name, case ignored');
  assert.deepEqual(atMatches(ROWS, 'er').map((r) => r.role), ['red-team', 'builder', 'scout'], 'prefix (Eris) before contains');
  assert.deepEqual(atMatches(ROWS, 'zzz'), []);
});

test('spec 138a §13.5 a pick writes @<name> and one space in place of the @word, keeping what follows the caret; arrows wrap', () => {
  const builder = ROWS[1]!;
  assert.deepEqual(atPick('@bu', 3, builder), { text: '@Hephaestus ', caret: 12 });
  assert.deepEqual(atPick('@bu fix the build', 3, builder), { text: '@Hephaestus fix the build', caret: 12 }, 'a space already there is not doubled');
  assert.deepEqual(atPick('ask @bu', 7, builder), { text: 'ask @Hephaestus ', caret: 16 });
  assert.deepEqual(atPick('@red flags in the plan', 1, ROWS[2]!), { text: '@Eris red flags in the plan', caret: 6 }, '@ typed before existing text: the text stays');
  assert.deepEqual(atPick('@builder now', 3, builder), { text: '@Hephaestus ilder now', caret: 12 }, 'caret mid-word: what follows it stays');
  // A theme name that is not one plain word is written as the role ID, which the daemon reads as well.
  assert.equal(mentionOf({ role: 'writer', name: 'The Scribe', badge: '' }), 'writer');
  assert.equal(mentionOf({ role: 'scout', name: 'Hermes-Scout', badge: '' }), 'Hermes-Scout');
  assert.deepEqual(atPick('mail a@b', 8, builder), { text: 'mail a@b', caret: 8 }, 'no mention there: nothing changes');
  assert.equal(atMove(0, 3, 'ArrowDown'), 1);
  assert.equal(atMove(2, 3, 'ArrowDown'), 0);
  assert.equal(atMove(0, 3, 'ArrowUp'), 2);
  assert.equal(atMove(-1, 3, 'ArrowUp'), 2);
  assert.equal(atMove(0, 0, 'ArrowDown'), -1);
});

test('spec 138a §13.5 the list is a listbox of options, each the badge, the theme name and the role ID, the active one selected', () => {
  const html = renderToStaticMarkup(createElement(AtList, { id: 'at-x', rows: ROWS, active: 1, onPick: () => {} }));
  assert.match(html, /<ul class="at-list" role="listbox" id="at-x"/);
  assert.equal((html.match(/role="option"/g) ?? []).length, 4);
  assert.match(html, /<li id="at-x-1" role="option" aria-selected="true" class="at-option active"><span class="at-badge" aria-hidden="true">\[b\]<\/span><span class="at-name">Hephaestus<\/span> <span class="time">builder<\/span>/);
  assert.match(html, /id="at-x-0" role="option" aria-selected="false"/);
  assert.doesNotMatch(html, /animation|transition/);
});

// ---- the real Composer, mounted ----

const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['session.snapshot', 'task.submit'] };
const bridge = {
  kind: 'app',
  session: async () => ({ interactive_agents: ['orchestrator', 'builder', 'red-team', 'scout'] }),
  info: async () => { throw new Error('the composer reads no info of its own: App passes it'); },
} as unknown as Bridge;
const sent: unknown[] = [];
const info = { workspace_name: 'w', version: 'x', roles: { orchestrator: { name: 'Athena', chassis: '', face: '' }, builder: { name: 'Hephaestus', chassis: '', face: '' }, 'red-team': { name: 'Eris', chassis: '', face: '' }, scout: { name: 'Hermes-Scout', chassis: '', face: '' } } } as never;
const face = (r: string) => faceOf(info, r, 'idle').cells.join('');
const status = (host: Element) => find(host, (e) => e.getAttribute('role') === 'status' && e.getAttribute('aria-live') === 'polite')?.textContent ?? null;
let reply: () => Promise<never> = async () => ({ task_id: 't_1', seq: 1 }) as never;
const send = async (r: unknown) => { sent.push(r); return reply(); };

async function mount() {
  const host = (document as unknown as { createElement(t: string): Element }).createElement('div');
  (document as unknown as { body: Element }).body.appendChild(host);
  const root = createRoot(host as never);
  let redraws = 0;
  await act(async () => { root.render(createElement(Composer, { bridge, conn, send, info, onSent: () => { redraws += 1; } })); });
  await act(async () => { await new Promise((r) => setTimeout(r, 0)); });
  const box = find(host, (e) => e.tagName === 'textarea')!;
  // The text box has focus, as when the operator types in it; React then reports caret moves as `select`.
  await act(async () => { box.focus(); dispatch(box, 'focusin'); });
  const type = async (text: string, caret = text.length) => {
    await act(async () => {
      Object.assign(box, { value: text, selectionStart: caret, selectionEnd: caret });
      dispatch(box, 'input');
      dispatch(document as never, 'selectionchange');
    });
  };
  const key = async (k: string, extra: Record<string, unknown> = {}) => { let ev: { defaultPrevented: boolean } | null = null; await act(async () => { ev = dispatch(box, 'keydown', { key: k, ...extra }); }); return ev! as { defaultPrevented: boolean }; };
  const options = () => all(host, (e) => e.getAttribute('role') === 'option');
  const value = () => (box as unknown as { value: string }).value;
  const sendBtn = () => find(host, (e) => e.tagName === 'button' && e.textContent === 'Send')!;
  return { host, box, type, key, options, value, sendBtn, root, redraws: () => redraws };
}

test('spec 138a §13.5 in the Composer there is no To field; @ opens the roles; keys move and pick; a pick writes the mention', async () => {
  const m = await mount();
  assert.equal(find(m.host, (e) => e.tagName === 'select'), null, 'no To picker');
  assert.equal(m.options().length, 0);
  await m.type('@');
  assert.equal(m.options().length, 4, 'every interactive role');
  assert.equal(m.options()[1].textContent, `${face('builder')}Hephaestus builder`, 'badge, theme name and role ID');
  assert.equal(m.box.getAttribute('role'), null, 'the text box keeps its own textbox role');
  assert.equal(m.box.getAttribute('aria-autocomplete'), 'list');
  assert.equal(status(m.host), '4 roles match; arrows move, Enter or Tab picks, Esc closes', 'a polite count');
  const list = find(m.host, (e) => e.getAttribute('role') === 'listbox')!;
  assert.equal(m.box.getAttribute('aria-controls'), list.getAttribute('id'));
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[0].getAttribute('id'));
  await m.type('@e');
  assert.deepEqual(m.options().map((o) => o.textContent), [`${face('red-team')}Eris red-team`, `${face('orchestrator')}Athena orchestrator`, `${face('builder')}Hephaestus builder`, `${face('scout')}Hermes-Scout scout`]);
  await m.type('@bu fix it', 3);
  assert.equal(m.options().length, 1);
  await m.key('ArrowDown');
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[0].getAttribute('id'), 'one row: the arrow stays on it');
  await m.key('Enter');
  assert.equal(m.value(), '@Hephaestus fix it', 'the mention is written in');
  assert.equal(m.options().length, 0, 'closed after the pick');
  assert.equal(m.box.getAttribute('aria-autocomplete'), null, 'no list ARIA while closed');
  assert.equal(status(m.host), '', 'the status line stays, empty');
  assert.equal(sent.length, 0, 'nothing is sent on a pick');
  await act(async () => { m.root.unmount(); });
});

test('spec 138a §13.5 Tab picks after the arrows; Esc closes; an @ inside a word stays literal; a click picks without taking focus', async () => {
  const m = await mount();
  await m.type('@');
  await m.key('ArrowDown');
  await m.key('ArrowDown');
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[2].getAttribute('id'));
  await m.key('ArrowUp');
  await m.key('Tab');
  assert.equal(m.value(), '@Hephaestus ');
  await m.type('@sc');
  assert.equal(m.options().length, 1);
  await m.key('Escape');
  assert.equal(m.options().length, 0, 'Esc closes');
  await m.type('mail ops@sc');
  assert.equal(m.options().length, 0, 'an @ inside a word opens nothing');
  await m.type('ask @at');
  const opt = m.options()[0];
  const down = dispatch(opt, 'mousedown', { button: 0 });
  assert.equal(down.defaultPrevented, true, 'the text box keeps focus');
  await act(async () => { click(opt); });
  assert.equal(m.value(), 'ask @Athena ');
  await act(async () => { m.root.unmount(); });
});

test('spec 138a §13.5 keys pass through while closed and during an IME composition; Send carries the text as typed and no target', async () => {
  const m = await mount();
  await m.type('plain text');
  // Enter left this list in 151-A5 (spec 151 §13): with the list closed it sends; Shift+Enter is the text box's own.
  for (const k of ['Tab', 'ArrowDown', 'Escape']) assert.equal((await m.key(k)).defaultPrevented, false, `${k} with the list closed is the text box's own`);
  assert.equal((await m.key('Enter', { shiftKey: true })).defaultPrevented, false, 'spec 151 §13 rule 2: Shift+Enter is the text box\'s own new line');
  sent.length = 0;
  assert.equal((await m.key('Enter')).defaultPrevented, true, 'spec 151 §13 rule 1: Enter with the list closed sends');
  await act(async () => { await new Promise((r) => setTimeout(r, 0)); });
  assert.deepEqual(sent, [{ what: 'task.submit', arg: { prompt: 'plain text' } }], 'spec 151 §13 rule 1: Enter sends the text once');
  assert.equal(m.value(), '', 'cleared once the daemon took it');
  await m.type('@bu');
  assert.equal(m.options().length, 1);
  assert.equal((await m.key('Enter', { keyCode: 229 })).defaultPrevented, false);
  assert.equal(m.value(), '@bu', 'no pick during composition');
  sent.length = 0;
  await m.type('  @Hermes-Scout look  ');
  await act(async () => { click(m.sendBtn()); await new Promise((r) => setTimeout(r, 0)); });
  assert.deepEqual(sent, [{ what: 'task.submit', arg: { prompt: '  @Hermes-Scout look  ' } }], 'the text as typed; the daemon routes it');
  assert.equal(m.value(), '', 'cleared once the daemon took it');
  assert.equal(m.redraws(), 2, 'one redraw for each send: Enter, then the button');
  await act(async () => { m.root.unmount(); });
});

test('spec 138a §13.5 item 2 on thread_seq_mismatch the thread is redrawn and the text stays in the composer, unsent', async () => {
  const m = await mount();
  reply = async () => { throw new Error('the thread moved on since this window drew it; nothing was sent: send it again'); };
  try {
    sent.length = 0;
    await m.type('@Eris check the plan');
    await act(async () => { click(m.sendBtn()); await new Promise((r) => setTimeout(r, 0)); });
    assert.equal(sent.length, 1, 'one send, never retried on its own');
    assert.equal(m.value(), '@Eris check the plan', 'the operator text is kept');
    assert.equal(m.redraws(), 1, 'the thread is read again');
    assert.ok((m.host.textContent ?? '').includes('The thread moved on since this was drawn'), m.host.textContent ?? '');
  } finally {
    reply = async () => ({ task_id: 't_1', seq: 1 }) as never;
    await act(async () => { m.root.unmount(); });
  }
});
