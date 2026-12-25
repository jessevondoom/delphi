// Spec 138b §19.9 to §19.11 (amendment 138b-A8, erratum E1), slice R2: Settings, edit and ratify in place. A setting is typed in place,
// the daemon's whole diff and "What changes if you apply this" are drawn, a Red change shows the banner and the same single Apply (no
// dialog, no default focus, a 500 ms guard after the diff is drawn), a secret has no Apply, and a key without `ratify` sees the terminal
// command. Mounted with `react-dom/client` in the small DOM of test/mount-dom.ts; a reply reaches the view through `inertBridge`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act } from 'react';
import type { Bridge, RatifyApplyArg, RatifyPreviewArg } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { diffLines, editable, previewOf, refusalOf } from '../src/ratify.ts';
import type { Conn } from '../src/types.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { all, click, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
// A browser's document has `oninput`; with it, React reads typing from the `input` event (without it, from an old IE fallback).
(doc as unknown as { oninput: null }).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const H = 'c'.repeat(64);
const ID = 'rp_0123456789abcdef01234567';
const methods = ['settings.get', 'ratify.preview', 'ratify.apply'];
const ratifier: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'ratify'], methods, epoch: 1 };
/** A Red preview whose diff is long, so a shortened one would show: 400 lines, every one drawn. */
const LONG = Array.from({ length: 400 }, (_, i) => `  line ${i}`).join('\n');
const reply = (over: Record<string, unknown> = {}) => ({
  preview_id: ID, hash: H, kind: 'setting', target: 'routing.max_cost_class', red: true, apply: true,
  diff: `- max_cost_class = "1x"\n+ max_cost_class = "3x"\n${LONG}\n`, what_changes: ['Widens what agents can reach.', '`routing.max_cost_class` changes from "1x" to "3x".'], expires_in: 600, ...over,
});

type Fake = { bridge: Bridge; previews: RatifyPreviewArg[]; applies: RatifyApplyArg[]; nonces: unknown[]; answer: { preview: () => Promise<unknown>; apply: () => Promise<unknown> } };
function fake(): Fake {
  const f = { previews: [], applies: [], nonces: [], answer: { preview: async () => reply(), apply: async () => ({ applied: true }) } } as unknown as Fake;
  const raw = {
    kind: 'app', session: async () => ({}), usage: async () => ({ rows: [] }), settings: async () => ({}),
    ratifyPreview: (a: RatifyPreviewArg) => { f.previews.push(a); return f.answer.preview(); },
    ratifyApply: (a: RatifyApplyArg) => { f.applies.push(a); return f.answer.apply(); },
    nonce: async (item: unknown) => { f.nonces.push(item); return 'n'.repeat(32); },
    guardRearm: async (item: unknown) => { f.nonces.push(item); return 'm'.repeat(32); },
  } as unknown as Bridge;
  f.bridge = inertBridge(raw);
  return f;
}

async function mount(bridge: Bridge | null, conn: Conn) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(<Settings bridge={bridge} info={fixtureInfo()} conn={conn} prefs={DEFAULTS} update={() => {}} tab="routing" />); await sleep(0); });
  const section = () => find(host as never, (e) => e.getAttribute('aria-label') === 'Edit and ratify in place')!;
  const btn = (text: string) => all(section() as never, (e) => e.tagName === 'button' && e.textContent === text);
  const press = async (el: unknown) => { await act(async () => { click(el as never); await sleep(0); }); };
  const type = async (label: string, value: string) => {
    const box = find(section() as never, (e) => e.getAttribute('aria-label') === label)!;
    await act(async () => { Object.assign(box, { value }); dispatch(box, 'input'); await sleep(0); });
  };
  return { host, section, btn, press, type, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/138b AC-27 (view): a Red change shows the banner and the whole diff, takes no focus, refuses Apply for 500 ms, and raises no dialog', async () => {
  const f = fake();
  const opened = { dialogs: 0 };
  const g = globalThis as Record<string, unknown>;
  const kept = { confirm: g.confirm, alert: g.alert, open: g.open, prompt: g.prompt };
  for (const k of ['confirm', 'alert', 'open', 'prompt']) g[k] = () => { opened.dialogs += 1; return true; };
  const m = await mount(f.bridge, ratifier);
  try {
    await m.press(m.btn('Edit')[0]);
    await m.type('New value for routing.max_cost_class', '"3x"');
    // The box holds focus as the operator types; the drawn preview takes it away (no default focus).
    (doc as unknown as { activeElement: unknown }).activeElement = find(m.section() as never, (e) => e.tagName === 'input');
    await m.press(m.btn('Preview')[0]);
    assert.deepEqual(f.previews, [{ kind: 'setting', target: 'routing.max_cost_class', proposed: '"3x"' }], 'the key and the typed value, nothing else');
    const card = find(m.host as never, (e) => e.getAttribute('aria-label') === 'What changes if you apply this')!;
    const page = html(card);
    assert.ok(page.includes('class="red-banner"') && page.includes('Widens what agents can reach'), 'the Red banner');
    const drawn = all(find(card as never, (e) => e.getAttribute('aria-label') === 'The whole diff') as never, (e) => e.tagName === 'div' && e.getAttribute('aria-label') === null);
    assert.equal(drawn.length, 402, 'every line of the diff, unshortened');
    assert.equal(drawn[0]!.getAttribute('class'), 'diff-del');
    assert.equal(drawn[1]!.getAttribute('class'), 'diff-add');
    assert.ok(page.includes('changes from &quot;1x&quot; to &quot;3x&quot;') || page.includes('changes from "1x" to "3x"'), 'what changes');
    assert.notEqual((doc as unknown as { activeElement: unknown }).activeElement, find(m.section() as never, (e) => e.tagName === 'input'), 'no default focus');
    assert.ok(!/autofocus/i.test(html(m.host)), 'no element asks for focus');
    const apply = () => all(card as never, (e) => e.tagName === 'button' && e.textContent === 'Apply')[0]!;
    assert.equal(apply().getAttribute('class'), 'btn small danger');
    // Within 500 ms of the draw: the click does not count, and nothing is sent.
    await m.press(apply());
    assert.deepEqual(f.applies, [], 'refused within 500 ms of the diff being drawn');
    assert.deepEqual(f.nonces[0], { id: `ratify:${ID}`, hash: H }, 'the nonce is the drawn preview\'s, bound to its hash');
    await act(async () => { await sleep(650); });
    await m.press(apply());
    assert.deepEqual(f.applies, [{ preview_id: ID, hash: H, nonce: 'n'.repeat(32) }], 'one Apply: the id, the hash and the nonce');
    assert.ok(html(m.section()).includes('Applied: routing.max_cost_class.'));
    // The same single click: no dialog, no window, no second step.
    assert.equal(opened.dialogs, 0);
    assert.equal(all(m.host as never, (e) => e.getAttribute('role') === 'dialog' || e.getAttribute('aria-modal') !== null).length, 0);
  } finally {
    Object.assign(g, kept);
    await m.unmount();
  }
});

test('specs/138b AC-28 (view): a secret has no Apply and is never previewed; specs/ is not editable; a key without ratify sees the terminal command', async () => {
  const f = fake();
  const m = await mount(f.bridge, ratifier);
  try {
    await m.type('Key', 'endpoints.openai.api_key');
    assert.ok(html(m.section()).includes('A secret is set at a terminal, never through the app.'));
    assert.equal(m.btn('Edit').length, 2, 'only the two named rows offer Edit; the secret offers none');
    assert.deepEqual(f.previews, []);
    for (const t of ['specs/138b.md', 'relay.token', 'harness.claude.client_secret', '../config']) assert.equal(editable(t), false, t);
    assert.ok(editable('harness.claude.command') && editable('seats.spread'));
    // A preview the daemon masked (apply false): the diff is shown, and no Apply.
    f.answer.preview = async () => reply({ target: 'endpoints.x.base_url', apply: false, diff: '`endpoints.x.base_url` (a secret; its value is not shown)\n', what_changes: ['A value here is a secret: it is shown masked and is set at a terminal, never through the app.'] });
    await m.type('Key', 'endpoints.x.base_url');
    await m.press(m.btn('Edit')[2]);
    await m.type('New value for endpoints.x.base_url', '"https://x"');
    await m.press(m.btn('Preview')[0]);
    const card = html(find(m.host as never, (e) => e.getAttribute('aria-label') === 'What changes if you apply this')!);
    assert.ok(!/>Apply</.test(card) && card.includes('No Apply here: set it at a terminal'), card);
    await act(async () => { await sleep(650); });
    assert.equal(f.nonces.length, 0, 'no nonce for a preview with no Apply');
  } finally { await m.unmount(); }
  // Without `ratify`: no Edit, no Apply; the command that gives it, as one line.
  const reader = await mount(fake().bridge, { ...ratifier, grants: ['read'] });
  try {
    const page = html(reader.section());
    assert.ok(!/>(Edit|Apply|Preview)</.test(page), page);
    assert.ok(page.includes('<code class="mono copy-line">delphi app grant \'app-0a1b2c\' ratify</code>'), page);
  } finally { await reader.unmount(); }
  // A daemon that predates R1: say to update, offer nothing.
  const old = await mount(fake().bridge, { ...ratifier, methods: ['settings.get'] });
  try { assert.match(html(old.section()), /must be updated/); assert.equal(old.btn('Edit').length, 0); } finally { await old.unmount(); }
});

test('specs/138b AC-26 (view): a stale apply shows the new preview; refusals are said in plain words, by the daemon\'s reason', async () => {
  const f = fake();
  const m = await mount(f.bridge, ratifier);
  try {
    await m.press(m.btn('Edit')[1]);
    await m.type('New value for seats.spread', '3');
    await m.press(m.btn('Preview')[0]);
    await act(async () => { await sleep(650); });
    f.answer.apply = async () => { throw new Error('ratify_stale: the file, config.toml or ratified.lock changed since the preview; preview again'); };
    f.answer.preview = async () => reply({ preview_id: 'rp_ffffffffffffffffffffffff', target: 'seats.spread' });
    const card = () => find(m.host as never, (e) => e.getAttribute('aria-label') === 'What changes if you apply this')!;
    await m.press(all(card() as never, (e) => e.tagName === 'button' && e.textContent === 'Apply')[0]);
    await act(async () => { await sleep(0); });
    assert.equal(f.previews.length, 2, 'previewed again, with the same key and value');
    assert.deepEqual(f.previews[1], { kind: 'setting', target: 'seats.spread', proposed: '3' });
    assert.ok(html(m.section()).includes('changed since this preview. Here is the new one.'));
    assert.ok(card(), 'the new preview is drawn');
  } finally { await m.unmount(); }
  assert.deepEqual(refusalOf(new Error('ratify_denied: a deny hook refused it')), { reason: 'ratify_denied', words: 'One of your deny hooks refused this change.', again: false, unsure: false });
  assert.equal(refusalOf('not a reason: x').reason, '');
  assert.equal(previewOf(reply({ red: 'yes' })), null, 'a Red flag that cannot be read is not drawn as not Red');
  assert.equal(previewOf(reply({ preview_id: 'rp_x' })), null);
  assert.deepEqual(diffLines('- a\n+ b\n  c\n').map((l) => l.sign), ['-', '+', ' ']);
});

test('specs/138b AC-33 (Settings): the preview is drawn inert, and nothing in ratification moves (reduce motion)', async () => {
  const f = fake();
  f.answer.preview = async () => reply({ diff: `+ command = "${HOSTILE}"\n`, what_changes: [HOSTILE] });
  const m = await mount(f.bridge, ratifier);
  try {
    await m.press(m.btn('Edit')[0]);
    await m.type('New value for routing.max_cost_class', '"3x"');
    await m.press(m.btn('Preview')[0]);
    assertInert(html(find(m.host as never, (e) => e.getAttribute('aria-label') === 'What changes if you apply this')!), 'the ratify preview');
  } finally { await m.unmount(); }
  for (const file of ['../src/screens/Ratify.tsx', '../src/ratify.ts']) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');
    assert.ok(!/setInterval|setTimeout|requestAnimationFrame|animation|transition|spinner|pulseOn/.test(src), `${file} keeps no clock and animates nothing`);
  }
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const block = css.split('/* Spec 138b R2')[1]!.split('\n').slice(1, 7).join('\n');
  assert.ok(block.includes('.red-banner') && !/animation|transition/.test(block), block);
});

test('specs/138b R2: the ratify methods are called from Settings\' ratify view alone, and the window names no daemon method', () => {
  // A file's code without its comments, so a comment that names a method is not taken for a use of it.
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/(^|[^:'"`\\])\/\/.*$/gm, '$1');
  const files = ['screens/Settings.tsx', 'screens/Ratify.tsx', 'screens/Decisions.tsx', 'screens/Work.tsx', 'screens/History.tsx', 'App.tsx'];
  const calls = files.filter((f) => /\.\s*ratify(Apply|Preview)\s*\(|invoke\s*(?:<[^>]*>)?\s*\(\s*['"`]ratify_/.test(src(f)));
  assert.deepEqual(calls, ['screens/Ratify.tsx']);
  assert.ok(/invoke<unknown>\('ratify_apply', \{ arg \}\)/.test(src('bridge-app.ts')));
  for (const f of [...files, 'ratify.ts']) assert.ok(!/['"`]app\.ratify_(preview|apply)['"`]/.test(src(f)), `${f} names a daemon method`);
});
