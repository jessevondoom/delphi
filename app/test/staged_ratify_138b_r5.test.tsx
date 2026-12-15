// Spec 138b §19.9 item 6 (138b-A8), the app's half: a change an agent staged for `/ratify` waits in Decisions → Ratify, read whole from
// `app.pending_list`'s `staged` rows (the `private` read), and is ratified with `app.pending_ratify` (its id and the daemon's hash, with
// the item's nonce, after the 500 ms guard; `review` and, by GOVERNANCE §5.7, `ratify`) or rejected with `app.pending_discard`. A Red one
// shows the banner and every line of its diff before Ratify; nothing raises a dialog. Mounted with `react-dom/client` in the small DOM of
// test/mount-dom.ts; the bridge is a fake behind `inertBridge`.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act, createElement } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { inboxCount, inboxRows } from '../src/decisions.ts';
import type { OwedRow } from '../src/owed.ts';
import { stagedOf, stagedRatifyArg, stagedRejectArg } from '../src/review.ts';
import type { Conn, OState } from '../src/types.ts';
import { all, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Decisions, STAGED_ACCEPT } = await import('../src/screens/Decisions.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const SP = 'sp-0123456789abcdef01234567';
const SP2 = 'sp-89abcdef0123456789abcdef';
const H = 'e'.repeat(64);
const H2 = 'f'.repeat(64);
const state = { mission_id: 'm', agents: {}, tasks: {}, councils: [], nodes: {}, approvals: {}, changes: [] } as unknown as OState;
const methods = ['ratify.preview', 'ratify.apply', 'pending.list', 'pending.ratify', 'pending.discard', 'pending.pass', 'owed.list'];
const both: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'answer', 'private', 'review', 'ratify'], methods, epoch: 1 };
const LONG = Array.from({ length: 300 }, (_, i) => `+ Rule ${i}.`).join('\n');
const red = { entry_id: SP, kind: 'changed', proposal: 'ws:GOVERNANCE.md', target: 'GOVERNANCE.md', summary: 'changed GOVERNANCE.md', diff: `- Rule one.\n${LONG}\n`, red: true, secret: false, apply: true, content_blake3: H };
const plain = { entry_id: SP2, kind: 'changed', proposal: 'ws:agents/x/AGENT.md', target: 'agents/x/AGENT.md', summary: 'changed agents/x/AGENT.md', diff: '  # X\n+ More body.\n', red: false, secret: false, apply: true, content_blake3: H2 };

type Fake = { bridge: Bridge; acts: unknown[]; reads: string[] };
function fake(staged: unknown[] = [red, plain]): Fake {
  const f = { acts: [], reads: [] } as unknown as Fake;
  const raw = {
    kind: 'app', session: async () => ({}), settings: async () => ({}),
    workRead: async (what: string) => { f.reads.push(what); return what === 'held' ? { items: [], staged } : {}; },
    workAct: async (a: unknown) => { f.acts.push(a); return { ratified: SP }; },
    nonce: async () => 'n'.repeat(32), guardRearm: async () => 'm'.repeat(32),
  } as unknown as Bridge;
  f.bridge = inertBridge(raw);
  return f;
}

async function mount(bridge: Bridge, conn: Conn, owed: OwedRow[] = []) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const props = { state, info: fixtureInfo(), light: false, cards: [], sources: [], fetches: [], owed, opened: { card: null, fetchCard: null, decision: null }, detail: null, bridge, conn };
  await act(async () => { root.render(createElement(Decisions, props)); await sleep(0); });
  const btn = (text: string | RegExp) => all(host as never, (e) => e.tagName === 'button' && (typeof text === 'string' ? e.textContent === text : text.test(e.textContent ?? '')));
  const press = async (el: unknown) => { await act(async () => { click(el as never); await sleep(0); }); };
  const row = (title: string) => find(host as never, (e) => e.getAttribute('class')?.startsWith('split-row') === true && (e.textContent ?? '').includes(title))!;
  return { host, btn, press, row, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/138b §19.9 item 6: a staged change is parsed by its own id and hash only; a path, a preview id or a bad hash is left out', () => {
  const got = stagedOf({ staged: [red, { ...red, entry_id: 'ws:GOVERNANCE.md' }, { ...red, entry_id: 'rp_0123456789abcdef01234567' }, { ...red, content_blake3: 'x' }, { ...red, entry_id: SP2, diff: 3 }] });
  assert.deepEqual(got.map((e) => e.id), [SP]);
  assert.equal(stagedOf({ items: [] }).length, 0, 'an older daemon sends no `staged`');
  // Red unless the daemon says otherwise; a secret has no Ratify.
  assert.equal(stagedOf({ staged: [{ ...plain, red: undefined }] })[0]!.red, true);
  const secret = stagedOf({ staged: [{ ...plain, secret: true, apply: true }] })[0]!;
  assert.equal(stagedRatifyArg(secret, 'n'.repeat(32)), null, 'no ratify of a secret');
  const e = stagedOf({ staged: [plain] })[0]!;
  assert.deepEqual(stagedRatifyArg(e, 'n'.repeat(32)), { act: 'pending_ratify', entry_id: SP2, content_blake3: H2, nonce: 'n'.repeat(32) });
  assert.deepEqual(stagedRejectArg(e), { act: 'pending_discard', entry_id: SP2 });
});

test('specs/138b §19.9 item 6 with AC-27: a Red staged change shows the banner and its whole diff, and Ratify sends its id and hash once, after the guard, with no dialog', async () => {
  const f = fake();
  const dialogs = { n: 0 };
  const g = globalThis as Record<string, unknown>;
  const kept = { confirm: g.confirm, alert: g.alert, prompt: g.prompt };
  for (const k of ['confirm', 'alert', 'prompt']) g[k] = () => { dialogs.n += 1; return true; };
  // The owed list's `proposal` row for the same change is not drawn twice.
  const m = await mount(f.bridge, both, [{ kind: 'proposal', id: 'ws:GOVERNANCE.md', label: 'proposal: changed', age: '5m', count: 1 }]);
  try {
    assert.deepEqual(f.reads, ['held']);
    assert.equal(m.btn(/^Ratify \(\d+\)$/)[0]!.textContent, 'Ratify (2)', 'the two staged changes, the proposal row not again');
    await m.press(m.btn('Ratify (2)')[0]);
    await m.press(m.row('changed GOVERNANCE.md'));
    const card = find(m.host as never, (e) => e.getAttribute('aria-label') === 'A staged change')!;
    const page = html(card);
    assert.ok(page.includes('Widens what agents can reach'), 'the Red banner');
    const lines = all(find(card as never, (e) => e.getAttribute('aria-label') === 'The whole diff') as never, (e) => e.tagName === 'div' && e.getAttribute('aria-label') === null);
    assert.equal(lines.length, 301, 'every line of the diff, before Ratify');
    assert.ok(html(m.host).includes(STAGED_ACCEPT), 'If you accept, from code');
    const ratify = () => all(card as never, (e) => e.tagName === 'button' && e.textContent === 'Ratify')[0]!;
    assert.equal(ratify().getAttribute('class'), 'btn small danger', 'the single Red action');
    assert.equal(ratify().hasAttribute('autofocus'), false, 'no default focus');
    await m.press(ratify());
    assert.deepEqual(f.acts, [], 'refused within 500 ms of the diff being drawn');
    await act(async () => { await sleep(650); });
    await m.press(ratify());
    assert.deepEqual(f.acts, [{ act: 'pending_ratify', entry_id: SP, content_blake3: H, nonce: 'n'.repeat(32) }]);
    assert.equal(dialogs.n, 0, 'no dialog, no second step');
  } finally { Object.assign(g, kept); await m.unmount(); }
});

test('specs/138b §19.9 item 6: Reject sends the id alone; a key without `ratify` has no Ratify and is given the one terminal line', async () => {
  const f = fake([plain]);
  const m = await mount(f.bridge, { ...both, grants: ['read', 'answer', 'private', 'review'] });
  try {
    await m.press(m.btn(/^Ratify \(\d+\)$/)[0]);
    await m.press(m.row('changed agents/x/AGENT.md'));
    const card = find(m.host as never, (e) => e.getAttribute('aria-label') === 'A staged change')!;
    assert.equal(all(card as never, (e) => e.tagName === 'button' && e.textContent === 'Ratify').length, 0, 'no Ratify without `ratify`');
    assert.ok(html(card).includes('delphi app grant'), html(card));
    await m.press(all(card as never, (e) => e.tagName === 'button' && e.textContent === 'Reject')[0]);
    assert.deepEqual(f.acts, [{ act: 'pending_discard', entry_id: SP2 }]);
  } finally { await m.unmount(); }
});

test('specs/138b §19.5 (the sidebar badge): held research and staged changes are counted with the rest', () => {
  const held = [{ id: 'he-0123456789abcdef01234567', hash: H, host: 'pub.example', url: '', cls: 'web', retrieved: '', taint: 'web', summary: 'held page' }];
  const rows = inboxRows({ state, cards: [], sources: [], fetches: [], owed: [], held, staged: stagedOf({ staged: [red, plain] }) });
  assert.equal(inboxCount(rows, false), '3');
  assert.equal(rows.filter((r) => r.kind === 'staged' && r.red).length, 1);
});
