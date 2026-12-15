// Spec 151 §1 (151-A1: prototype v2 is normative for layout, grouping and flow) and spec 138b §19.5, §19.9 (138b-A8): the Decisions
// screen in v2's tabs (All, Approvals, Ratify, Digest, Lessons), with a real Ratify tab. Ratify lists what waits for ratification (a
// change staged for `/ratify`, a provisional decision, research held back from the knowledge base) and opens the in-place change of a
// setting, which asks `app.ratify_preview`, draws the daemon's whole diff (Red unshortened, the single Red Apply) and applies with the
// preview's hash (`app.ratify_apply`). Without `ratify` it gives the one terminal line that grants it. Mounted with `react-dom/client`
// in the small DOM of test/mount-dom.ts; the bridge is a fake behind `inertBridge`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge, RatifyApplyArg, RatifyPreviewArg } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { decisionOf } from '../src/card.ts';
import { inboxRows, type InboxGroup } from '../src/decisions.ts';
import type { OwedRow } from '../src/owed.ts';
import type { Conn, OState } from '../src/types.ts';
import { all, click, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
(doc as unknown as { oninput: null }).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Decisions, PILLS, opensWith, PROPOSAL_ELSEWHERE, HELD_ACCEPT, ratifyNote } = await import('../src/screens/Decisions.tsx');
const { DecisionBody } = await import('../src/screens/Decision.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const H = 'c'.repeat(64);
const HELD_H = 'd'.repeat(64);
const ID = 'rp_0123456789abcdef01234567';
const HELD_ID = 'he-0123456789abcdef01234567';
const state = { mission_id: 'm', agents: {}, tasks: {}, councils: [], nodes: {}, approvals: {}, changes: [] } as unknown as OState;
const methods = ['ratify.preview', 'ratify.apply', 'pending.list', 'pending.ratify', 'pending.discard', 'pending.pass', 'owed.list'];
const ratifier: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'answer', 'private', 'review', 'ratify'], methods, epoch: 1 };
const owed = (kind: OwedRow['kind'], id: string, label: string, over: Partial<OwedRow> = {}): OwedRow => ({ kind, id, label, age: '5m', count: 1, ...over });
const LONG = Array.from({ length: 400 }, (_, i) => `  line ${i}`).join('\n');
const preview = { preview_id: ID, hash: H, kind: 'setting', target: 'routing.max_cost_class', red: true, apply: true,
  diff: `- max_cost_class = "1x"\n+ max_cost_class = "3x"\n${LONG}\n`, what_changes: ['`routing.max_cost_class` changes from "1x" to "3x".'], expires_in: 600 };
const heldItem = { entry_id: HELD_ID, content_blake3: HELD_H, summary: 'A page on cold starts', taint: 'web', source: { host: 'pub.example', url: 'https://pub.example/a', class: 'web', retrieved: '2026-12-15' } };

type Fake = { bridge: Bridge; previews: RatifyPreviewArg[]; applies: RatifyApplyArg[]; acts: unknown[]; reads: string[] };
function fake(): Fake {
  const f = { previews: [], applies: [], acts: [], reads: [] } as unknown as Fake;
  const raw = {
    kind: 'app', session: async () => ({}), settings: async () => ({}),
    ratifyPreview: async (a: RatifyPreviewArg) => { f.previews.push(a); return preview; },
    ratifyApply: async (a: RatifyApplyArg) => { f.applies.push(a); return { applied: true }; },
    workRead: async (what: string) => { f.reads.push(what); return what === 'held' ? { items: [heldItem] } : {}; },
    workAct: async (a: unknown) => { f.acts.push(a); return { ratified: 'x', standing: 'noted' }; },
    nonce: async () => 'n'.repeat(32), guardRearm: async () => 'm'.repeat(32),
  } as unknown as Bridge;
  f.bridge = inertBridge(raw);
  return f;
}

async function mount(bridge: Bridge | null, conn: Conn, owedRows: OwedRow[] = []) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const props = { state, info: fixtureInfo(), light: false, cards: [], sources: [], fetches: [], owed: owedRows, opened: { card: null, fetchCard: null, decision: null }, detail: null, bridge, conn };
  await act(async () => { root.render(createElement(Decisions, props)); await sleep(0); });
  const btn = (text: string | RegExp) => all(host as never, (e) => e.tagName === 'button' && (typeof text === 'string' ? e.textContent === text : text.test(e.textContent ?? '')));
  const press = async (el: unknown) => { await act(async () => { click(el as never); await sleep(0); }); };
  const row = (title: string) => find(host as never, (e) => e.getAttribute('class')?.startsWith('split-row') === true && (e.textContent ?? '').includes(title))!;
  const type = async (label: string, value: string) => {
    const box = find(host as never, (e) => e.getAttribute('aria-label') === label)!;
    await act(async () => { Object.assign(box, { value }); dispatch(box, 'input'); await sleep(0); });
  };
  return { host, btn, press, row, type, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/151 conformance (151 §1, 138b AC-33): the Decisions tabs are prototype v2\'s, in its order, with its subtitle', () => {
  const v2 = readFileSync(new URL('../../specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html', import.meta.url), 'utf8');
  const seg = v2.slice(v2.indexOf('id="decisions-filter-seg"'), v2.indexOf('</div>', v2.indexOf('id="decisions-filter-seg"')));
  const want = [...seg.matchAll(/data-df="[a-z]+">([^<]+)</g)].map((m) => m[1]);
  assert.deepEqual(want, ['All', 'Approvals', 'Ratify', 'Digest', 'Lessons'], 'what v2 draws');
  assert.deepEqual(PILLS.map(([, label]) => label), want);
  const page = renderToStaticMarkup(createElement(Decisions, { state, info: null, light: false, cards: [], sources: [], fetches: [], owed: [], opened: { card: null, fetchCard: null, decision: null }, detail: null }));
  const drawn = [...page.matchAll(/class="seg-btn"[^>]*>([A-Za-z]+) \(\d+\)</g)].map((m) => m[1]);
  assert.deepEqual(drawn, want, 'drawn in that order');
  assert.ok(page.includes('Keyboard inbox · ↑↓ move, one key per answer'), 'v2\'s subtitle');
});

test('specs/151 conformance: no source or fetch item is lost when the Sources tab goes; every row lands in one of v2\'s tabs', () => {
  const rows = inboxRows({
    state, cards: [], sources: [{ id: 'raised:rd_1', host: 'pub.example' }], fetches: [{ id: 'raised:rd_2', items: 2 }],
    owed: [owed('decision', 'raised:rd_1', 'decision: source'), owed('decision', 'raised:rd_9', 'decision: source'), owed('decision', 'raised:rd_8', 'decision: fetch_request'),
      owed('digest', 'digest:ln_1', 'digest: staged note'), owed('proposal', 'cfg', 'proposal: config'), owed('provisional', 'provisional:d1', 'provisional decision of a build'),
      owed('rule', 'm1/r1', 'proposed rule'), owed('notes', 'learn', 'staged learn notes')],
    held: [{ id: HELD_ID, hash: HELD_H, host: 'pub.example', url: '', cls: 'web', retrieved: '', taint: 'web', summary: 'held page' }],
  });
  const tabs = new Set<string>(PILLS.map(([k]) => k));
  for (const r of rows) assert.ok(tabs.has(r.group), `${r.key} is in a tab (${r.group})`);
  const group = (g: InboxGroup) => rows.filter((r) => r.group === g).map((r) => r.id);
  // Every source and fetch card, from `sources.cards` or only from the owed list, is in Approvals (and so in All), once.
  assert.deepEqual(group('approvals'), ['raised:rd_1', 'raised:rd_2', 'raised:rd_9', 'raised:rd_8']);
  assert.deepEqual(rows.filter((r) => r.id === 'raised:rd_1').length, 1, 'never listed twice');
  assert.deepEqual(group('ratify'), ['cfg', 'provisional:d1', HELD_ID]);
  assert.deepEqual(group('digest'), ['digest:ln_1']);
  assert.deepEqual(group('lessons'), ['m1/r1', 'learn']);
  assert.equal(rows.length, 4 + 3 + 1 + 2, 'All holds every row');
});

test('specs/138b AC-30 (§19.5 item 3, erratum item 10): a digest entry waits in Digest and is answered with the choices app.decision_get gives', () => {
  const [row] = inboxRows({ state, cards: [], sources: [], fetches: [], owed: [owed('digest', 'digest:ln_1', 'digest: staged note', { ifAccept: 'The note is kept.', ifDecline: 'The note is dropped.' })] });
  assert.equal(row!.group, 'digest');
  assert.equal(row!.tag, 'DIGEST');
  assert.equal(opensWith(row!), 'decision', 'opened on the decision card, which draws the daemon\'s choices');
  const d = decisionOf({ mission_id: 'm', answer: { method: 'app.digest_answer', act: 'answer', grant: 'answer', seat: false, choices: ['approve', 'dismiss'] },
    decision: { id: 'digest:ln_1', kind: 'staged_note', tier: 'amber', title: 'Keep the note?', summary: 'A staged note', changes: [], requester: 'orchestrator', raised_at: '2026-12-15T10:00:00Z',
      payload_blake3: H, choices: [{ id: 'approve', label: 'Accept', reversible: true }, { id: 'dismiss', label: 'Drop', reversible: true }], if_accept: 'The note is kept.', if_decline: 'The note is dropped.', says: null, notify: null } })!;
  const t = renderToStaticMarkup(createElement(DecisionBody, { d, cannot: '', outcome: null, note: '', armed: false, onNote: () => {}, onChoose: () => {}, unsnoozable: '', menu: false, onMenu: () => {}, onSnooze: () => {} }))
    .replace(/<[^>]+>/g, ' ').replace(/&#x27;/g, "'").replace(/\s+/g, ' ');
  assert.ok(t.includes('If you accept: The note is kept.') && t.includes("If you don't: The note is dropped."), t);
  assert.ok(t.indexOf('Accept') > t.indexOf("If you don't") && t.includes('Drop'), 'the daemon\'s choices after the two lines');
  assert.ok(/Defer|Snooze|Later today/i.test(t), 'Defer (the snooze) is offered');
});

test('specs/138b AC-27 (Ratify tab): a setting is previewed, its Red diff drawn whole, and Apply sends the preview\'s hash once, after the guard', async () => {
  const f = fake();
  const dialogs = { n: 0 };
  const g = globalThis as Record<string, unknown>;
  const kept = { confirm: g.confirm, alert: g.alert, prompt: g.prompt };
  for (const k of ['confirm', 'alert', 'prompt']) g[k] = () => { dialogs.n += 1; return true; };
  const m = await mount(f.bridge, ratifier);
  try {
    await m.press(m.btn(/^Ratify \(\d+\)$/)[0]);
    await m.press(m.row('Change a setting'));
    await m.press(m.btn('Edit')[0]);
    await m.type('New value for routing.max_cost_class', '"3x"');
    await m.press(m.btn('Preview')[0]);
    assert.deepEqual(f.previews, [{ kind: 'setting', target: 'routing.max_cost_class', proposed: '"3x"' }], 'app.ratify_preview, with the key and the typed value');
    const card = find(m.host as never, (e) => e.getAttribute('aria-label') === 'What changes if you apply this')!;
    assert.ok(html(card).includes('Widens what agents can reach'), 'the Red banner');
    const lines = all(find(card as never, (e) => e.getAttribute('aria-label') === 'The whole diff') as never, (e) => e.tagName === 'div' && e.getAttribute('aria-label') === null);
    assert.equal(lines.length, 402, 'the whole Red diff, unshortened, before Apply');
    const apply = () => all(card as never, (e) => e.tagName === 'button' && e.textContent === 'Apply')[0]!;
    assert.equal(apply().getAttribute('class'), 'btn small danger', 'the single Red action');
    await m.press(apply());
    assert.deepEqual(f.applies, [], 'refused within 500 ms of the diff being drawn');
    await act(async () => { await sleep(650); });
    await m.press(apply());
    assert.deepEqual(f.applies, [{ preview_id: ID, hash: H, nonce: 'n'.repeat(32) }], 'app.ratify_apply with the preview\'s id and hash');
    assert.equal(dialogs.n, 0, 'no dialog, no second step');
  } finally { Object.assign(g, kept); await m.unmount(); }
});

test('specs/138b AC-28 (Ratify tab): without the ratify grant the tab says so and gives the one terminal line, copyable; nothing is previewed', async () => {
  const f = fake();
  const m = await mount(f.bridge, { ...ratifier, grants: ['read', 'answer'] });
  try {
    await m.press(m.btn(/^Ratify \(\d+\)$/)[0]);
    const note = find(m.host as never, (e) => e.getAttribute('aria-label') === 'Ratify from this window')!;
    const page = html(note);
    assert.ok(page.includes('does not hold `ratify`'), page);
    assert.ok(page.includes('<code class="mono copy-line">delphi app grant &#x27;app-0a1b2c&#x27; ratify</code>') || page.includes("<code class=\"mono copy-line\">delphi app grant 'app-0a1b2c' ratify</code>"), page);
    assert.equal(all(note as never, (e) => e.tagName === 'button' && e.textContent === 'Copy').length, 1, 'one Copy');
    assert.equal((page.match(/copy-line/g) ?? []).length, 1, 'one terminal line');
    await m.press(m.row('Change a setting'));
    assert.equal(m.btn('Edit').length, 0, 'no Edit without the grant');
    assert.deepEqual(f.previews, []);
  } finally { await m.unmount(); }
  // A key's name not of the daemon's form is never put in the line.
  assert.equal(ratifyNote('app', { ...ratifier, paired: 'x; rm -rf', grants: ['read'] })?.line, 'delphi app grant <name> ratify');
  assert.equal(ratifyNote('app', ratifier), null, 'a key that holds ratify sees no note');
});

test('specs/138b §2.3 C3, §19.9 item 6 (Ratify tab): held research waits in Ratify and is ratified with app.pending_ratify and its hash; a staged change is not applied here', async () => {
  const f = fake();
  const m = await mount(f.bridge, ratifier, [owed('proposal', 'cfg', 'proposal: config', { ifAccept: 'The proposed change is applied and recorded as ratified.', ifDecline: 'The proposal is rejected; the file stays as last ratified.' })]);
  try {
    assert.deepEqual(f.reads, ['held']);
    assert.equal(m.btn(/^Ratify \(\d+\)$/)[0]!.textContent, 'Ratify (2)', 'the staged change and the held entry');
    await m.press(m.btn('Ratify (2)')[0]);
    await m.press(m.row('A page on cold starts'));
    assert.ok(html(m.host).includes(HELD_ACCEPT), 'If you accept, from code');
    await act(async () => { await sleep(650); });
    await m.press(m.btn('Ratify (noted, not validated)')[0]);
    assert.deepEqual(f.acts, [{ act: 'pending_ratify', entry_id: HELD_ID, content_blake3: HELD_H, nonce: 'n'.repeat(32) }]);
    // The staged change: its two lines and where it is answered; no Apply and no preview (`app.ratify_preview` refuses a staged target).
    await m.press(m.row('proposal: config'));
    const page = html(m.host);
    assert.ok(page.includes('The proposed change is applied and recorded as ratified.') && page.includes(PROPOSAL_ELSEWHERE.slice(0, 40)), page);
    assert.equal(m.btn('Apply').length, 0);
    assert.deepEqual(f.previews, []);
  } finally { await m.unmount(); }
});
