// Spec 138b-A8 §19.5, slice V2 (AC-30 app side, AC-33 Decisions): the keyboard inbox, the two effect lines, the snooze and the notices.
// Pure parts and static markup: what the item draws and in what order, what a key does, what a snooze carries, and which items notify.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { SNOOZES, choiceForKey, decisionOf, noticeOf, snoozeArg, snoozeWords, snoozedWords, type DecisionView } from '../src/card.ts';
import { inboxRows, moveForKey, nextAfter, noticesFor, stepFrom, type InboxRow } from '../src/decisions.ts';
import { owedRows, owedSnoozed } from '../src/owed.ts';
import { DecisionBody, fromField } from '../src/screens/Decision.tsx';
import { Decisions, HereDetail, NOTHING_NEEDS_YOU } from '../src/screens/Decisions.tsx';
import type { Conn, OState } from '../src/types.ts';
import { HOSTILE, assertInert } from './hostile.ts';

const H = 'cd'.repeat(32);
const reply = (over: Record<string, unknown> = {}, answer: Record<string, unknown> = {}) => ({
  mission_id: 'm-tides',
  answer: { method: 'app.decision_resolve', act: 'resolve', grant: 'answer', seat: false, choices: ['approve', 'hold'], ...answer },
  decision: { id: 'raised:rd_007', kind: 'question', tier: 'amber', title: 'Use the cache?', summary: 'Turn the cache on for cold starts', changes: [], requester: 'architect',
    raised_at: '2026-12-13T10:00:00Z', payload_blake3: H, choices: [{ id: 'approve', label: 'Yes', reversible: true }, { id: 'hold', label: 'Not yet', reversible: true }],
    if_accept: 'Cold starts read the cache.', if_decline: 'Cold starts stay as they are.', says: 'architect says', notify: null, ...over },
});
const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'answer', 'private'], methods: ['decision.get', 'decision.resolve', 'decision.snooze'] };
const body = (d: DecisionView, over: Record<string, unknown> = {}) => renderToStaticMarkup(createElement(DecisionBody, {
  d, cannot: '', outcome: null, note: '', armed: false, onNote: () => {}, onChoose: () => {}, unsnoozable: snoozeWords(d, conn, 'app'), menu: false, onMenu: () => {}, onSnooze: () => {}, ...over,
}));
const text = (html: string) => html.replace(/<[^>]+>/g, '').replace(/&#x27;/g, "'").replace(/&amp;/g, '&');

test('specs/138b AC-30 the effect lines are drawn, a raiser\'s labelled and inert, code\'s not', () => {
  const d = decisionOf(reply())!;
  assert.equal(d.ifAccept, 'Cold starts read the cache.');
  const html = body(d);
  const t = text(html);
  // In order: the proposer's one line, then "If you accept", then "If you don't", then the controls.
  const at = (s: string) => t.indexOf(s);
  assert.ok(at('Proposed by architect') >= 0 && at('Proposed by architect') < at('Turn the cache on') && at('Turn the cache on') < at('architect says')
    && at('architect says') < at('If you accept: Cold starts read the cache.') && at('If you accept') < at("If you don't: Cold starts stay as they are.")
    && at("If you don't") < at('Choose 1'), t);
  // A raiser's lines are inert: hostile text is drawn as text, hidden characters marked.
  const hostile = decisionOf(reply({ if_accept: HOSTILE, if_decline: HOSTILE, says: 'architect says' }))!;
  assertInert(body(hostile), 'the raiser\'s effect lines');
  // Code's lines (a digest pick): no "says" label, even if the daemon sent one with no lines.
  const pick = decisionOf(reply({ id: 'digest:ln_1', kind: 'staged_note', says: null, if_accept: 'The note is kept.', if_decline: 'The note is dropped.' }, { act: 'answer', choices: ['approve'] }))!;
  assert.equal(pick.says, '');
  assert.ok(!text(body(pick)).includes('says'), 'code\'s lines carry no raiser\'s label');
  // A raised decision without lines shows its title and choices as before, and no effect box.
  const bare = decisionOf(reply({ if_accept: null, if_decline: null }))!;
  const bh = body(bare);
  assert.equal(bare.says, '', 'no label without lines');
  assert.ok(!bh.includes('If you accept') && text(bh).includes('Use the cache?') && text(bh).includes('Choice 2'), bh);
});

test('specs/138b AC-30 the owed list keeps its lines, its notice and the snoozed count only in the daemon\'s shape', () => {
  const v = { snoozed: 2, items: [
    { kind: 'rule', id: 'm1/r1', label: 'proposed rule', count: 1, if_accept: 'The rule joins memory.', if_decline: 'The rule is dropped.', notify: null },
    { kind: 'decision', id: 'raised:rd_1', label: 'decision: release', count: 1, if_accept: null, if_decline: null, notify: { kind: 'release', role: 'orchestrator' } },
    { kind: 'decision', id: 'raised:rd_2', label: 'decision: spec', count: 1, if_accept: 7, notify: { kind: 'Spec <b>', role: 'orchestrator' } },
  ] };
  const rows = owedRows(v);
  assert.deepEqual(rows.map((r) => [r.ifAccept, r.ifDecline, r.notify]), [
    ['The rule joins memory.', 'The rule is dropped.', null], ['', '', { kind: 'release', role: 'orchestrator' }], ['', '', null],
  ]);
  assert.equal(owedSnoozed(v), 2);
  for (const bad of [null, {}, { snoozed: -1 }, { snoozed: 'x' }, { snoozed: Infinity }]) assert.equal(owedSnoozed(bad), 0);
  assert.equal(noticeOf({ kind: 'release', role: 'red-team' })?.role, 'red-team');
  for (const bad of [{ kind: 'release' }, { kind: 'release', role: 'A' }, { kind: 'a b', role: 'x' }, 'release', null]) assert.equal(noticeOf(bad), null);
  // An owed row answered elsewhere draws code's lines first and its id and command behind Details.
  const row = inboxRows({ state: null, cards: [], sources: [], fetches: [], owed: rows }).find((r) => r.id === 'm1/r1')!;
  const html = renderToStaticMarkup(createElement(HereDetail, { row, state: null, info: null, light: false, cards: [], sources: [], fetches: [], owed: rows, opened: { card: null, fetchCard: null, decision: null }, detail: null }));
  const details = html.indexOf('<details');
  assert.ok(details > 0 && html.indexOf('If you accept') < details && html.indexOf('m1/r1') > details && html.indexOf('Where it is answered') > details, html);
});

test('specs/138b AC-30 a snooze carries ids, the hash and one of three words, and is never offered on Red', () => {
  const d = decisionOf(reply())!;
  assert.deepEqual(SNOOZES.map(([, label]) => label), ['Later today', 'Tomorrow', "Until I'm back"]);
  assert.deepEqual(snoozeArg(d, 'tomorrow', 'n1'), { act: 'snooze', id: 'raised:rd_007', mission_id: 'm-tides', payload_blake3: H, until: 'tomorrow', nonce: 'n1' });
  assert.equal(snoozeArg(d, 'forever' as never), null);
  const red = decisionOf(reply({ tier: 'red', kind: 'release' }))!;
  assert.equal(snoozeArg(red, 'back', 'n1'), null);
  assert.match(snoozeWords(red, conn, 'app'), /never snoozed/);
  assert.ok(!body(red).includes('>Snooze</button>'), 'a Red item has no Snooze button');
  const source = decisionOf(reply({ kind: 'source' }, { act: 'source', choices: [] }))!;
  assert.equal(snoozeArg(source, 'back'), null);
  assert.equal(snoozeWords(d, conn, 'app'), '');
  assert.match(snoozeWords(d, { ...conn, grants: ['read', 'private'] }, 'app'), /`answer` grant/);
  assert.match(snoozeWords(d, { ...conn, methods: ['decision.get'] }, 'app'), /older than the app/);
  assert.match(snoozeWords(d, conn, 'fixture'), /paired key/);
  // The menu lists the three snoozes with their keys; drawn, every button waits for the guard.
  const open = body(d, { menu: true });
  assert.ok(open.includes('Later today') && open.includes('Tomorrow') && open.includes('Until I&#x27;m back'), open);
  assert.ok([...open.matchAll(/<button[^>]*class="btn[^"]*"[^>]*>/g)].every((m) => m[0].includes('data-guard="wait"')), 'every answer and snooze button waits for the guard');
  assert.match(snoozedWords('back'), /until you're back\. Nothing else changed/);
});

test('specs/138b AC-30 only Red items notify, with the kind and the role, once each', () => {
  const s: OState = { mission_id: 'm', agents: {}, tasks: {}, councils: [], nodes: {}, approvals: {
    ap_red: { summary: 'Delete <b>prod</b>', role: 'builder', since_ms: 1 }, ap_amber: { summary: 'Write a file', role: 'builder', since_ms: 2 },
  } } as unknown as OState;
  const cards = [{ approval_id: 'ap_red', tier: 'red', role: 'builder', summary: 'x' }, { approval_id: 'ap_amber', tier: 'amber', role: 'builder', summary: 'y' }] as never;
  const owed = owedRows({ items: [
    { kind: 'decision', id: 'raised:rd_1', label: 'decision: release', count: 1, notify: { kind: 'release', role: 'orchestrator' } },
    { kind: 'decision', id: 'raised:rd_2', label: 'decision: question', count: 1, notify: null },
    { kind: 'rule', id: 'm1/r1', label: 'proposed rule', count: 1 },
  ] });
  const rows = inboxRows({ state: s, cards, sources: [], fetches: [], owed });
  const n = noticesFor(rows, new Set());
  assert.deepEqual(n.map((x) => [x.key, x.notice]), [['approval:ap_red', { kind: 'approval', role: 'builder' }], ['owed:decision:raised:rd_1', { kind: 'release', role: 'orchestrator' }]]);
  // Never the item's text.
  assert.ok(!JSON.stringify(n).includes('prod') && !JSON.stringify(n).includes('Delete'));
  // Once each.
  assert.deepEqual(noticesFor(rows, new Set(n.map((x) => x.key))), []);
  // The window calls the bridge's notice from App.tsx alone.
  const files = ['App.tsx', 'screens/Decisions.tsx', 'screens/Decision.tsx', 'decisions.ts'].map((f) => [f, readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8')] as const);
  assert.deepEqual(files.filter(([, t]) => /\.notify\(/.test(t)).map(([f]) => f), ['App.tsx']);
});

const row = (key: string): InboxRow => ({ key, kind: 'owed', id: key, title: key, role: '', tag: '', tone: '', red: false, since: 0, expires: 0, group: 'approvals' });

test('specs/138b AC-33 the inbox moves with arrows and j/k, never from a text field, and says Nothing needs you', () => {
  assert.equal(moveForKey({ key: 'ArrowDown' }, false), 1);
  assert.equal(moveForKey({ key: 'j' }, false), 1);
  assert.equal(moveForKey({ key: 'ArrowUp' }, false), -1);
  assert.equal(moveForKey({ key: 'k' }, false), -1);
  assert.equal(moveForKey({ key: 'j' }, true), 0, 'typing in a field is typing');
  assert.equal(moveForKey({ key: 'j', metaKey: true }, false), 0);
  assert.equal(moveForKey({ key: 'Enter' }, false), 0);
  assert.ok(fromField({ tagName: 'INPUT' } as never) && fromField({ tagName: 'TEXTAREA' } as never) && fromField({ isContentEditable: true } as never) && !fromField({ tagName: 'BUTTON' } as never));
  const rows = ['a', 'b', 'c', 'd'].map(row);
  const gone = new Set(['c']);
  assert.equal(stepFrom(rows, null, 1, gone)?.key, 'a');
  assert.equal(stepFrom(rows, 'b', 1, gone)?.key, 'd', 'a row no longer waiting is skipped');
  assert.equal(stepFrom(rows, 'a', -1, gone), null);
  assert.equal(nextAfter(rows, 'b', gone)?.key, 'd', 'after an answer the next waiting item opens');
  assert.equal(nextAfter(rows, 'd', gone)?.key, 'b', 'at the end, the one before');
  assert.equal(nextAfter([row('a')], 'a', new Set()), null);
  const empty = renderToStaticMarkup(createElement(Decisions, { state: { mission_id: 'm', agents: {}, tasks: {}, councils: [], nodes: {}, approvals: {}, changes: [] } as unknown as OState,
    info: null, light: false, cards: [], sources: [], fetches: [], owed: [], opened: { card: null, fetchCard: null, decision: null }, detail: null, snoozed: 3 }));
  assert.ok(empty.includes(`${NOTHING_NEEDS_YOU}.`) && empty.includes('3 snoozed'), empty);
});

test('specs/138b AC-33 a key answers only through the guard and the nonce, and Enter never answers', () => {
  const d = decisionOf(reply({}, { choices: ['hold'] }))!;
  assert.equal(choiceForKey(d, { key: '2' }), 'hold');
  assert.equal(choiceForKey(d, { key: '1' }), null, 'a choice the app does not offer has no key');
  for (const e of [{ key: 'Enter' }, { key: '2', metaKey: true }, { key: '2', ctrlKey: true }, { key: '2', altKey: true }, { key: '2', repeat: true }, { key: '0' }, { key: '3' }]) {
    assert.equal(choiceForKey(d, e), null, JSON.stringify(e));
  }
  // The key goes through the same `choose` and `snooze` as a click, which check the guard and the nonce first.
  const src = readFileSync(new URL('../src/screens/Decision.tsx', import.meta.url), 'utf8');
  assert.match(src, /const choose = \(choice: string\) => \{\s*if \(!bridge \|\| !d \|\| d === 'gone' \|\| !guard\.current\?\.accepts\(\) \|\| !nonce/);
  assert.match(src, /const snooze = \(until: Until\) => \{\s*if \(!bridge \|\| !d \|\| d === 'gone' \|\| unsnoozable \|\| !guard\.current\?\.accepts\(\) \|\| !nonce/);
  assert.match(src, /const choice = choiceForKey\(d, e\);\s*if \(choice\) \{ e\.preventDefault\(\); choose\(choice\); \}/);
  assert.match(src, /if \(fromField\(e\.target\) \|\| !d \|\| d === 'gone' \|\| cannot\) return;/);
  // The menu's opening re-arms the guard: it is part of the layout the guard watches.
  assert.match(src, /JSON\.stringify\(\[d\.id, d\.payload_blake3, cannot, outcome\?\.kind \?\? '', menu\]\)/);
  // Drawn, each answer button names its key and waits.
  const html = body(d);
  assert.match(html, /aria-keyshortcuts="2"[^>]*>Choose 2</);
});

test('specs/138b AC-33 ids, the hash and where it is answered are behind Details', () => {
  const d = decisionOf(reply())!;
  const html = body(d);
  const details = html.indexOf('<details');
  assert.ok(details > 0, html);
  for (const s of ['raised:rd_007', H, '2026-12-13T10:00:00Z']) {
    const i = text(html.slice(0, details)).indexOf(s);
    assert.equal(i, -1, `${s} is not in the item's first lines`);
  }
  assert.ok(html.slice(details).includes(H) && text(html.slice(details)).includes('rd_007'), 'they are in Details');
  // No transition or animation is added for the inbox, the menu or Details (reduce motion, 138a AC-9).
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const v2 = css.slice(css.indexOf('Spec 138b §19.5 (V2)'));
  assert.ok(v2.length > 0 && !/transition|animation|@keyframes/.test(v2), v2);
  const src = ['screens/Decisions.tsx', 'screens/Decision.tsx'].map((f) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8')).join('\n');
  assert.ok(!/behavior:\s*['"]smooth['"]|setInterval|requestAnimationFrame/.test(src), 'no smooth scroll or private clock');
});
