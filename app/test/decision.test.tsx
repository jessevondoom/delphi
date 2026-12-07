// Spec 138b P2 (AC-7, AC-17, AC-24): the generic decision card and the Council's start and follow. Pure parts: what the card is drawn
// from, what an answer carries (ids, the daemon's hash, a choice id and a typed line; never a label), what stands between the window and
// answering (the grant, the seat, an older daemon, `private`), and the daemon's refusals in this app's words.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { decideArg, decideRefusedOf, decideWords, decisionNonceItem, decisionOf, grantCommand, isDecisionId } from '../src/card.ts';
import { isSourceRow, opensHere, owedRows, owedWhere } from '../src/owed.ts';
import { CouncilFollow, councilFollow, councilRefused, councilStart, councilWords } from '../src/screens/Council.tsx';
import { DecisionCard } from '../src/screens/Decision.tsx';
import { OwedList } from '../src/screens/Work.tsx';
import type { Conn } from '../src/types.ts';

const H = 'ab'.repeat(32);
const reply = (over: Record<string, unknown> = {}, answer: Record<string, unknown> = {}) => ({
  mission_id: 'm-tides',
  answer: { method: 'app.decision_resolve', act: 'resolve', grant: 'answer', seat: false, choices: ['approve', 'hold'], ...answer },
  decision: { id: 'raised:rd_001', kind: 'release', tier: 'red', title: 'Ship 0.7.0', summary: 's', changes: [], requester: 'orchestrator', payload_blake3: H,
    choices: [{ id: 'approve', label: 'Approve <b>it</b>', reversible: false }, { id: 'hold', label: 'Hold', reversible: true }], ...over },
});
const base: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'answer', 'private'], methods: ['decision.get', 'decision.resolve', 'digest.answer'] };

test('spec 138b AC-7 a decision is drawn only from a reply of the daemon\'s shape', () => {
  const d = decisionOf(reply())!;
  assert.equal(d.act, 'resolve');
  assert.deepEqual(d.offered, ['approve', 'hold']);
  for (const bad of [reply({ id: 'ap_0001' }), reply({ id: 'raised:../x' }), reply({ payload_blake3: 'x' }), { ...reply(), mission_id: '../m' }, reply({}, { act: 'app.decision_resolve' })]) {
    assert.equal(decisionOf(bad), null, JSON.stringify(bad));
  }
  // A choice the daemon offers that the decision does not list is not offered.
  assert.deepEqual(decisionOf(reply({}, { choices: ['approve', 'other'] }))!.offered, ['approve']);
  assert.ok(isDecisionId('digest:accept-all-2026-12-06') && !isDecisionId('digest:a b') && !isDecisionId('raised:'));
});

test('spec 138b AC-7 an answer is ids, the hash, a choice id and a typed line: never a label, never a choice the app does not offer', () => {
  const d = decisionOf(reply())!;
  assert.deepEqual(decideArg(d, 'approve', '  only\nafter review ', 'n1'), { act: 'resolve', id: 'raised:rd_001', mission_id: 'm-tides', choice_id: 'approve', payload_blake3: H, conditions: 'only after review', nonce: 'n1' });
  assert.equal(decideArg(d, 'Approve <b>it</b>', '', 'n1'), null);
  assert.equal(decideArg(d, 'other', '', 'n1'), null);
  assert.equal(decideArg(d, 'approve', 'x'.repeat(900))!.conditions!.length, 400, 'the note is one line of at most 400 characters');
  const pick = decisionOf(reply({ id: 'digest:ln_1', kind: 'staged_note', choices: [{ id: 'keep', label: 'Keep' }, { id: 'promote', label: 'Promote' }] }, { act: 'answer', choices: ['keep'] }))!;
  assert.deepEqual(decideArg(pick, 'keep', 'typed'), { act: 'answer', id: 'digest:ln_1', mission_id: 'm-tides', choice_id: 'keep', payload_blake3: H }, 'no note on a digest pick');
  assert.equal(decideArg(pick, 'promote', ''), null, 'promote is the console\'s');
  const source = decisionOf(reply({ kind: 'source' }, { act: 'source', choices: [] }))!;
  assert.equal(decideArg(source, 'approve', ''), null, 'a source card is answered on its own card');
  assert.deepEqual(decisionNonceItem(d), { id: 'raised:rd_001', hash: H, of: 'decision', mission: 'm-tides' });
});

test('spec 138b AC-7 and AC-2 what stands between the window and answering: the grant, the seat, an older daemon, a source card', () => {
  const d = decisionOf(reply())!;
  assert.equal(decideWords(d, base, 'app', base.paired), '');
  assert.match(decideWords(d, { ...base, grants: ['read', 'private'] }, 'app', base.paired), /needs the `answer` grant[\s\S]*delphi app grant 'app-0a1b2c' answer/);
  assert.match(decideWords(d, { ...base, methods: ['decision.get'] }, 'app', base.paired), /older than the app/);
  assert.match(decideWords(d, base, 'fixture'), /Sample data/);
  const review = decisionOf(reply({ id: 'digest:accept-all-x', kind: 'accept_all', choices: [{ id: 'skip', label: 'Leave' }] }, { act: 'review', grant: 'review', seat: true, choices: ['skip'] }))!;
  const reviewer = { ...base, grants: ['read', 'review', 'private', 'control'], methods: ['digest.review'] };
  assert.match(decideWords(review, reviewer, 'app', base.paired), /driver seat/);
  assert.equal(decideWords(review, { ...reviewer, seat: { state: 'driving', holder: '', since: '' } }, 'app', base.paired), '');
  assert.match(decideWords(review, { ...reviewer, grants: ['read', 'private'], seat: { state: 'driving', holder: '', since: '' } }, 'app', base.paired), /`review` grant/);
  assert.match(decideWords(decisionOf(reply({ kind: 'source' }, { act: 'source', choices: [] }))!, base, 'app'), /its own card/);
  // A key name not of the daemon's form never goes into a command.
  assert.equal(grantCommand('x; rm -rf ~', 'review'), '`delphi app list` in a terminal names this key, and `delphi app grant <name> review` gives it.');
});

test('spec 138b AC-7 the daemon\'s refusals are matched whole and shown in this app\'s words', () => {
  const words = (m: string) => (decideRefusedOf(new Error(`the daemon refused (-32602): ${m}`)) as { words?: string }).words ?? '';
  assert.match(words('the decision changed since you looked at it; open it again'), /changed since this card was drawn/);
  assert.match(words('no outstanding decision `raised:rd_001`'), /no longer waiting/);
  assert.match(words('that digest item is not the one waiting now; open what is waiting again'), /no longer waiting/);
  assert.match(words("from the app this digest item takes keep or dismiss; its other choices are the console's"), /does not take that answer/);
  // Agent text that only contains a refusal's words is not taken for it.
  assert.doesNotMatch(words('Approve it. the decision changed since you looked at it; open it again'), /changed since this card was drawn/);
  assert.equal(decideRefusedOf(new Error('the act came too soon after the item was drawn: the bridge refused it and asked the daemon nothing')).kind, 'held');
});

test('spec 138b AC-7 the card without `private` says what the grant is and reads nothing', () => {
  let asked = 0;
  const b = { kind: 'app', decision: async () => { asked += 1; return reply(); } } as unknown as Bridge;
  const html = renderToStaticMarkup(createElement(DecisionCard, { bridge: b, conn: { ...base, grants: ['read', 'answer'] }, id: 'raised:rd_001', mission: 'm-tides', onClose: () => {} }));
  assert.ok(html.includes("A decision&#x27;s body is a private record") && html.includes('delphi app grant &#x27;app-0a1b2c&#x27; private'), html);
  assert.equal(asked, 0);
  const old = renderToStaticMarkup(createElement(DecisionCard, { bridge: b, conn: { ...base, methods: ['owed.list'] }, id: 'raised:rd_001', mission: 'm-tides', onClose: () => {} }));
  assert.match(old, /must be updated/);
});

test('spec 138b AC-5 and P2 the owed list opens a raised decision or a digest pick on its card, a source on its own, and nothing with an unusual id', () => {
  const rows = owedRows({ items: [
    { kind: 'decision', id: 'raised:rd_001', label: 'decision: release', count: 1 },
    { kind: 'decision', id: 'raised:rd_002', label: 'decision: source', count: 1 },
    { kind: 'digest', id: 'digest:ln_1', label: 'digest: staged note', count: 2 },
    { kind: 'digest', id: 'digest:$(rm -rf ~)', label: 'digest: staged note', count: 1 },
    { kind: 'rule', id: 'm1/r1', label: 'proposed rule', count: 1 },
  ] });
  assert.deepEqual(rows.map(opensHere), [true, true, true, false, false]);
  assert.deepEqual(rows.map(isSourceRow), [false, true, false, false, false]);
  assert.match(owedWhere(rows[0]!).words, /Open it/);
  const html = renderToStaticMarkup(createElement(OwedList, { rows, onOpen: () => {} }));
  assert.equal((html.match(/>Open<\/button>/g) ?? []).length, 3);
});

test('spec 138b P2 a Council is started with the typed proposition and a tier, and followed by an option number only', () => {
  assert.deepEqual(councilStart('Ship it?\nWhy not?', ''), { what: 'council.start', arg: { proposition: 'Ship it?\nWhy not?' } });
  assert.deepEqual(councilStart('q', 'frontier'), { what: 'council.start', arg: { proposition: 'q', tier: 'frontier' } });
  assert.equal(councilStart('   ', ''), null);
  assert.equal(councilStart('x'.repeat(4001), ''), null);
  assert.deepEqual(councilFollow('t_0001', H, 2, false, 'n1'), { what: 'council.follow', arg: { council_id: 't_0001', verdict_blake3: H, option: 2, nonce: 'n1' } });
  assert.deepEqual(councilFollow('t_0001', H, null, true), { what: 'council.follow', arg: { council_id: 't_0001', verdict_blake3: H, again: true } });
  const ctl: Conn = { ...base, grants: ['read', 'control'], methods: ['council.start', 'council.follow'] };
  assert.match(councilWords(ctl, true, false), /driver seat/);
  assert.equal(councilWords({ ...ctl, seat: { state: 'driving', holder: '', since: '' } }, true, false), '');
  assert.match(councilWords({ ...ctl, methods: [] }, true, false), /must be updated/);
  assert.match(councilWords({ ...ctl, grants: ['read'] }, true, false), /does not hold `control`/);
  // A refusal that names a ruling's options (an agent's words) is shown as this app's words, never with them.
  const r = councilRefused(new Error('the daemon refused (-32602): this Council needs your choice: 1 = <img src=x onerror=alert(1)>, 2 = Hold (for example /follow 1)'));
  assert.ok(!r.words.includes('<img') && !r.words.includes('Hold'), r.words);
  assert.ok(councilRefused(new Error('those steps were already started (see the task list); `/follow again` starts them again')).again);
  // The follow buttons carry numbers only.
  const driving = { ...ctl, seat: { state: 'driving' as const, holder: '', since: '' } };
  const html = renderToStaticMarkup(createElement(CouncilFollow, { council: 't_0001', verdict: H, options: 2, conn: driving, send: async () => ({}) }));
  assert.deepEqual([...html.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['Follow option 1', 'Follow option 2']);
  // Drawn, the buttons wait for the bridge's nonce and the 500 ms guard (red-team read of #1068).
  assert.ok([...html.matchAll(/<button[^>]*>/g)].every((m) => m[0].includes('aria-disabled="true"') && m[0].includes('data-guard="wait"')), html);
  // A daemon whose state names no verdict hash: no button, and it says to update.
  const old = renderToStaticMarkup(createElement(CouncilFollow, { council: 't_0001', verdict: '', options: 2, conn: driving, send: async () => ({}) }));
  assert.ok(!old.includes('<button') && old.includes('must be updated'), old);
});

