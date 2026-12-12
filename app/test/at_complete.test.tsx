// Spec 151-A3 §11.1 item 3 and §11.6 (slice S8): @ autocomplete in the composer. Pure tests of matching and picking, then the real
// Composer mounted with `react-dom/client` in the small DOM of test/mount-dom.ts, with a fake bridge: `@` first opens the list of the
// interactive roles by theme name and role ID, keys move and pick, a pick sets `To` and strips the leading `@word`, Esc closes, a later
// `@` stays literal, and the text box keeps focus and points at the active option.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { createElement } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { atMatches, atMove, atPick, atQuery, atRoles } from '../src/atComplete.ts';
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

const NAMES = { orchestrator: { name: 'Athena' }, builder: { name: 'Hephaestus' }, 'red-team': { name: 'Eris' }, scout: { name: 'Hermes-Scout' } };
const ROWS = atRoles(['orchestrator', 'builder', 'red-team', 'scout'], NAMES);

test('specs/151 S8: the list opens only on a leading @, while the caret is in that word', () => {
  assert.equal(atQuery('@'), '');
  assert.equal(atQuery('@bu'), 'bu');
  assert.equal(atQuery('@bu do it', 3), 'bu');
  assert.equal(atQuery('@bu do it'), null, 'caret past the word: closed');
  assert.equal(atQuery('@bu do it', 0), null, 'caret before the @: closed');
  assert.equal(atQuery('hi @bu'), null, 'a later @ is literal');
  assert.equal(atQuery(' @bu'), null);
  assert.equal(atQuery(''), null);
});

test('specs/151 S8: roles carry the theme name (role ID when none) and filter by ID or name, prefix first', () => {
  assert.deepEqual(atRoles(['builder', 'writer'], NAMES), [{ role: 'builder', name: 'Hephaestus' }, { role: 'writer', name: 'writer' }]);
  assert.deepEqual(atRoles(['builder'], null), [{ role: 'builder', name: 'builder' }]);
  assert.deepEqual(atMatches(ROWS, '').map((r) => r.role), ['orchestrator', 'builder', 'red-team', 'scout']);
  assert.deepEqual(atMatches(ROWS, 'bu').map((r) => r.role), ['builder']);
  assert.deepEqual(atMatches(ROWS, 'HEPH').map((r) => r.role), ['builder'], 'by display name, case ignored');
  assert.deepEqual(atMatches(ROWS, 'er').map((r) => r.role), ['red-team', 'builder', 'scout'], 'prefix (Eris) before contains');
  assert.deepEqual(atMatches(ROWS, 'zzz'), []);
});

test('specs/151 S8: a pick removes the leading @word and one following space; arrows wrap', () => {
  assert.equal(atPick('@bu'), '');
  assert.equal(atPick('@bu fix the build', 3), 'fix the build');
  assert.equal(atPick('@bu  two spaces', 3), ' two spaces', 'only one space is removed');
  assert.equal(atPick('@bu\nnext line', 3), '\nnext line', 'a newline is not a space');
  assert.equal(atPick('@bu mail a@b.c', 3), 'mail a@b.c', 'a later @ is kept');
  // Never delete text after the caret (red-team read of #1133, P2-1): only the `@` through the caret goes.
  assert.equal(atPick('@red flags in the plan', 1), 'red flags in the plan', '@ typed before existing text: the text stays');
  assert.equal(atPick('@builder now', 3), 'ilder now', 'caret mid-word: what follows it stays, and no space is removed');
  assert.equal(atQuery('@red flags', 1), '', 'the query is only what is before the caret');
  assert.equal(atQuery('@builder', 3), 'bu');
  assert.equal(atPick('hi @bu', 6), 'hi @bu', 'no leading @: nothing removed');
  assert.equal(atMove(0, 3, 'ArrowDown'), 1);
  assert.equal(atMove(2, 3, 'ArrowDown'), 0);
  assert.equal(atMove(0, 3, 'ArrowUp'), 2);
  assert.equal(atMove(-1, 3, 'ArrowUp'), 2);
  assert.equal(atMove(0, 0, 'ArrowDown'), -1);
});

test('specs/151 S8: the list is a listbox of options, each the theme name and the role ID, the active one selected', () => {
  const html = renderToStaticMarkup(createElement(AtList, { id: 'at-x', rows: ROWS, active: 1, onPick: () => {} }));
  assert.match(html, /<ul class="at-list" role="listbox" id="at-x"/);
  assert.equal((html.match(/role="option"/g) ?? []).length, 4);
  assert.match(html, /<li id="at-x-1" role="option" aria-selected="true" class="at-option active"><span class="at-name">Hephaestus<\/span> <span class="time">builder<\/span>/);
  assert.match(html, /id="at-x-0" role="option" aria-selected="false"/);
  assert.doesNotMatch(html, /animation|transition/);
});

// ---- the real Composer, mounted ----

const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['session.snapshot', 'task.submit'], seat: { state: 'driving', holder: 'app:app-0a1b2c', since: '' } };
const bridge = {
  kind: 'app',
  session: async () => ({ interactive_agents: ['orchestrator', 'builder', 'red-team', 'scout'] }),
  info: async () => { throw new Error('the composer reads no info of its own: App passes it'); },
  drive: async () => ({}),
} as unknown as Bridge;
let sent = 0;
const info = { workspace_name: 'w', version: 'x', roles: { orchestrator: { name: 'Athena', chassis: '', face: '' }, builder: { name: 'Hephaestus', chassis: '', face: '' }, 'red-team': { name: 'Eris', chassis: '', face: '' }, scout: { name: 'Hermes-Scout', chassis: '', face: '' } } } as never;
const status = (host: Element) => find(host, (e) => e.getAttribute('role') === 'status' && e.getAttribute('aria-live') === 'polite')?.textContent ?? null;
const send = async () => { sent += 1; return { ok: true } as never; };

async function mount() {
  const host = (document as unknown as { createElement(t: string): Element }).createElement('div');
  (document as unknown as { body: Element }).body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(createElement(Composer, { bridge, conn, send, info })); });
  await act(async () => { await new Promise((r) => setTimeout(r, 0)); });
  const box = find(host, (e) => e.tagName === 'textarea')!;
  const select = find(host, (e) => e.tagName === 'select')! as Element & { value: string };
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
  return { host, box, select, type, key, options, root };
}

test('specs/151 S8: in the Composer, @ first opens the roles; keys move and pick; a pick sets To and strips the @word', async () => {
  const m = await mount();
  assert.equal(m.select.value, 'orchestrator', 'To starts on the first interactive role');
  assert.equal(m.options().length, 0);
  await m.type('@');
  assert.equal(m.options().length, 4, 'every interactive role');
  assert.equal(m.options()[1].textContent, 'Hephaestus builder', 'theme name and role ID');
  assert.equal(m.box.getAttribute('role'), null, 'the text box keeps its own textbox role');
  assert.equal(m.box.getAttribute('aria-autocomplete'), 'list');
  assert.equal(status(m.host), '4 roles match; arrows move, Enter or Tab picks, Esc closes', 'a polite count');
  const list = find(m.host, (e) => e.getAttribute('role') === 'listbox')!;
  assert.equal(m.box.getAttribute('aria-controls'), list.getAttribute('id'));
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[0].getAttribute('id'));
  await m.type('@e');
  assert.deepEqual(m.options().map((o) => o.textContent), ['Eris red-team', 'Athena orchestrator', 'Hephaestus builder', 'Hermes-Scout scout']);
  await m.type('@bu fix it', 3);
  assert.equal(m.options().length, 1);
  await m.key('ArrowDown');
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[0].getAttribute('id'), 'one row: the arrow stays on it');
  await m.key('Enter');
  assert.equal(m.select.value, 'builder', 'To is set as the picker sets it');
  assert.equal((m.box as unknown as { value: string }).value, 'fix it', 'the @word and one space are gone');
  assert.equal(m.options().length, 0, 'closed after the pick');
  assert.equal(m.box.getAttribute('aria-autocomplete'), null, 'no list ARIA while closed');
  assert.equal(m.box.getAttribute('aria-controls'), null);
  assert.equal(status(m.host), '', 'the status line stays, empty');
  assert.equal(m.box.getAttribute('aria-activedescendant'), null);
  assert.equal(sent, 0, 'nothing is sent on a pick (§11.1 item 3, Limits)');
  await act(async () => { m.root.unmount(); });
});

test('specs/151 S8: Tab picks the active row after the arrows; Esc closes; a later @ stays literal and never changes To', async () => {
  const m = await mount();
  await m.type('@');
  await m.key('ArrowDown');
  await m.key('ArrowDown');
  assert.equal(m.box.getAttribute('aria-activedescendant'), m.options()[2].getAttribute('id'));
  await m.key('ArrowUp');
  await m.key('Tab');
  assert.equal(m.select.value, 'builder');
  assert.equal((m.box as unknown as { value: string }).value, '');
  await m.type('@sc');
  assert.equal(m.options().length, 1);
  await m.key('Escape');
  assert.equal(m.options().length, 0, 'Esc closes');
  assert.equal(m.select.value, 'builder', 'Esc changes nothing');
  await m.type('ask @scout about it');
  assert.equal(m.options().length, 0, 'an @ later in the text opens nothing');
  await m.key('Enter');
  assert.equal(m.select.value, 'builder', 'and To is unchanged');
  // A click on an option picks it and does not take focus away from the text box.
  await m.type('@at');
  const opt = m.options()[0];
  const down = dispatch(opt, 'mousedown', { button: 0 });
  assert.equal(down.defaultPrevented, true, 'the text box keeps focus');
  await act(async () => { click(opt); });
  assert.equal(m.select.value, 'orchestrator');
  await act(async () => { m.root.unmount(); });
});

test('specs/151 S8 (review of #1133): keys pass through while closed; an IME composition never picks; a mid-text pick keeps what follows the caret', async () => {
  const m = await mount();
  await m.type('plain text');
  for (const k of ['Enter', 'Tab', 'ArrowDown', 'Escape']) assert.equal((await m.key(k)).defaultPrevented, false, `${k} with the list closed is the text box's own`);
  // An input method composing (keyCode 229, or isComposing): Enter confirms the composition and picks nothing.
  await m.type('@bu');
  assert.equal(m.options().length, 1);
  assert.equal((await m.key('Enter', { keyCode: 229 })).defaultPrevented, false);
  assert.equal((await m.key('ArrowDown', { keyCode: 229 })).defaultPrevented, false);
  assert.equal(m.select.value, 'orchestrator', 'no pick during composition');
  assert.equal(m.options().length, 1, 'still open');
  // The operator puts the caret before existing text and types `@`: picking keeps their text whole.
  await m.type('@red flags in the plan', 1);
  assert.equal(m.options().length, 4, 'the query is what is before the caret: empty, every role');
  await m.key('ArrowDown');
  await m.key('Enter');
  assert.equal(m.select.value, 'builder');
  assert.equal((m.box as unknown as { value: string }).value, 'red flags in the plan');
  // A caret mid-word: only the `@` through the caret goes.
  await m.type('@scoutish now', 3);
  assert.deepEqual(m.options().map((o) => o.textContent), ['Hermes-Scout scout']);
  await m.key('Tab');
  assert.equal(m.select.value, 'scout');
  assert.equal((m.box as unknown as { value: string }).value, 'outish now');
  await act(async () => { m.root.unmount(); });
});
