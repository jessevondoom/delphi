import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { Activity } from '../src/screens/Activity.tsx';
import { Decisions, HereDetail, openedKey, opensWith } from '../src/screens/Decisions.tsx';
import { NavButton, NAV_GROUPS } from '../src/components/Chrome.tsx';
import { entryPick, inboxCount, inboxRows, newWords, ordered } from '../src/decisions.ts';
import { insertAtCursor, POINTER_MAX } from '../src/compose.ts';
import { cardsOf } from '../src/work.ts';
import type { OwedRow } from '../src/owed.ts';
import type { Council, Envelope, Info, OState } from '../src/types.ts';

const info: Info = {
  workspace: '~/code/delphi',
  workspace_name: 'delphi',
  version: '0.7.1',
  roles: {
    orchestrator: { name: 'Athena', chassis: '•─•', face: '•─•' },
  },
  reduce_motion: false,
};

const state: OState = {
  mission_id: '2026-10-23-foundational-design',
  agents: {},
  tasks: {},
  councils: [],
  nodes: {},
  approvals: {},
  changes: [],
};
const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');

test('specs/151 AC-3: Chat renders right-aligned operator bubbles and folded tool details', () => {
  const events: Envelope[] = [
    { seq: 1, timestamp: '2026-12-10T10:00:00Z', type: 'task.created', agent: 'operator', task_id: 't1', payload: { source: 'operator', target: 'orchestrator', prompt: 'hello team' } },
    { seq: 2, timestamp: '2026-12-10T10:01:00Z', type: 'task.output', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', text: 'Working on it.' } },
    { seq: 3, timestamp: '2026-12-10T10:02:00Z', type: 'change.recorded', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', summary: 'Checked files', files: ['app/src/App.tsx'] } },
  ];
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events, light: false }));
  assert.ok(html.includes('>Chat</h1>'), 'expected Chat heading');
  assert.ok(html.includes('msg me'), 'expected right-aligned operator bubble');
  assert.ok(html.includes('Working on it.'), 'expected agent reply');
});

test('specs/151 AC-3 (S2-fix): Chat is a group-text stream with no rail, chips kept, the strip and composer under it, and empty seams', () => {
  const events: Envelope[] = [
    { seq: 1, timestamp: '2026-12-10T10:00:00Z', type: 'task.created', agent: 'operator', task_id: 't1', payload: { source: 'operator', target: 'orchestrator', prompt: 'first' } },
    { seq: 2, timestamp: '2026-12-10T10:01:00Z', type: 'task.output', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', text: 'second' } },
    { seq: 3, timestamp: '2026-12-10T10:02:00Z', type: 'approval.requested', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', summary: 'run it', approval_id: 'ap_1' } },
  ];
  const s = { ...state, approvals: { ap_1: { role: 'orchestrator', summary: 'run it', since_ms: 1 } } };
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state: s, events, light: false, openCard: () => {}, composer: createElement('div', { id: 'the-composer' }) }));
  assert.ok(!/<aside/.test(html) && !/<aside/.test(src('screens/Activity.tsx')), 'no right rail');
  assert.ok(html.indexOf('first') < html.indexOf('second'), 'oldest at the top, as a group text reads');
  // The head sits outside the bubble; the role's three-cell chip is kept (operator 2026-12-11: badge-only keeps the chips).
  assert.match(html, /class="msg-head"><span class="bdg"[^>]*><i>•<\/i><i>─<\/i><i>•<\/i><\/span><span class="msg-who"[^>]*>Athena<\/span><span class="msg-role">orchestrator<\/span>/);
  assert.match(html, /class="msg-bubble"/);
  // A waiting entry keeps its inline "Open the card" (spec 151 §9.2 item 2); the stream says the card waits, never answers it.
  assert.match(html, />Open the card<\/button>/);
  assert.match(html, /aria-label="Running tasks"[\s\S]*>Work view<\/button>/);
  assert.ok(html.includes('id="the-composer"'), 'the composer under the stream');
  assert.match(html, /class="restart-slot" data-slot="restart-banner"><\/div>/);
  // Spec 138b-A8 §19.4 item 1: the reply's acts are in its ⋯ menu, beside the bubble; no Pin or Save until it is opened.
  assert.match(html, /class="reply-actions" data-slot="reply-actions"><div class="reply-more"><button type="button" class="msg-more-btn" aria-haspopup="menu" aria-expanded="false" aria-label="Reply actions">⋯<\/button><\/div><\/div>/);
  // The Work view keeps a timers place and its own restart slot.
  assert.match(src('screens/Work.tsx'), /data-slot="timers"/);
  assert.match(src('screens/Work.tsx'), /data-slot="restart-banner"/);
});

test('specs/151 §9.2: compose.ts inserts a valid pointer at the cursor, and refuses anything else', () => {
  assert.deepEqual(insertAtCursor('see here', 4, 4, 'specs/151.md#L10'), { text: 'see specs/151.md#L10 here', cursor: 20 });
  assert.deepEqual(insertAtCursor('', 0, 0, 'kb:abc'), { text: 'kb:abc', cursor: 6 });
  assert.deepEqual(insertAtCursor('a XX b', 2, 4, 'p'), { text: 'a p b', cursor: 3 });
  for (const bad of ['', 'two words', 'line\nbreak', 'bidi\u202E', 'x'.repeat(POINTER_MAX + 1)]) assert.equal(insertAtCursor('t', 0, 0, bad), null, JSON.stringify(bad));
  for (const [a, b] of [[-1, 0], [2, 1], [0, 9]]) assert.equal(insertAtCursor('text', a!, b!, 'p'), null);
});

const owed = (kind: OwedRow['kind'], id: string, label: string): OwedRow => ({ kind, id, label, age: '5m', count: 1 });
const escalated: Council = { task_id: 't_7', proposition: 'Which way?', seats: [], homogeneous: false, phase: 'escalated', stances: [], critiques: [], escalation: 'Split 2-2.', path: '', unresolved: [], options: [['Left', []], ['Right', []]], synthesis: '', lenses: [], lens_note: '' };
const all = {
  state: { ...state, approvals: { ap_1: { role: 'orchestrator', summary: 'run tests', since_ms: 1_000 }, ap_2: { role: 'orchestrator', summary: 'merge 1103', since_ms: 2_000 } }, councils: [escalated] },
  cards: cardsOf([{ approval_id: 'ap_1', task_id: 't_1', tier: 'amber', timeout_secs: 600 }, { approval_id: 'ap_2', task_id: 't_2', tier: 'red', timeout_secs: 600 }]),
  sources: [{ id: 'raised:rd_1', host: 'pub.example' }],
  fetches: [{ id: 'raised:rd_2', items: 2 }],
  owed: [owed('proposal', 'p1', 'proposed lesson'), owed('decision', 'raised:rd_3', 'decision: spec'), owed('decision', 'raised:rd_1', 'decision: source')],
};

test('specs/151 AC-4 (S2-fix): every waiting card kind has a row in Decisions, opened on its own card view', () => {
  const rows = inboxRows(all);
  assert.deepEqual(rows.map((r) => [r.kind, r.id]), [['approval', 'ap_2'], ['approval', 'ap_1'], ['source', 'raised:rd_1'], ['fetch', 'raised:rd_2'], ['owed', 'p1'], ['owed', 'raised:rd_3'], ['council', 't_7']], 'the owed source row is the source card already listed');
  assert.deepEqual(rows.map(opensWith), ['card', 'card', 'card', 'fetch', 'here', 'decision', 'here']);
  assert.deepEqual(rows.map((r) => r.group), ['approvals', 'approvals', 'approvals', 'approvals', 'ratify', 'approvals', 'approvals'], 'v2 has no Sources tab: a source or fetch card is an approval; a staged change waits in Ratify (151 §1, v2)');
  const none = { card: null, fetchCard: null, decision: null };
  // Each kind the frame opens is the active row with the frame's card view in the detail.
  for (const [opened, key] of [[{ ...none, card: 'ap_2' }, 'approval:ap_2'], [{ ...none, card: 'raised:rd_1' }, 'source:raised:rd_1'], [{ ...none, fetchCard: 'raised:rd_2' }, 'fetch:raised:rd_2'], [{ ...none, decision: 'raised:rd_3' }, 'owed:decision:raised:rd_3']] as const) {
    assert.equal(openedKey(opened, rows), key);
    const html = renderToStaticMarkup(createElement(Decisions, { ...all, info, light: false, opened, detail: createElement('div', { id: 'card-view' }) }));
    assert.match(html, /class="split-row active"/);
    assert.ok(html.includes('id="card-view"'), key);
  }
  // The kinds answered elsewhere say where, or carry the Council's own Follow.
  const lesson = renderToStaticMarkup(createElement(HereDetail, { ...all, info, light: false, opened: none, detail: null, row: rows[4]! }));
  assert.equal(rows[4]!.kind, 'owed');
  assert.match(lesson, /Review it with \/ratify in<div class="mono-box">delphi chat<\/div>/);
  const council = renderToStaticMarkup(createElement(HereDetail, { ...all, info, light: false, opened: none, detail: null, row: rows[6]!, onOpenCouncil: () => {} }));
  assert.ok(council.includes('Split 2-2.') && council.includes('Open in Councils') && council.includes('Right'), council);
  // The list: every kind drawn, pills counting each group.
  const html = renderToStaticMarkup(createElement(Decisions, { ...all, info, light: false, opened: none, detail: null }));
  assert.ok(html.includes('>Decisions</h1>'));
  for (const t of ['run tests', 'merge 1103', 'pub.example', '2 items to fetch', 'proposed lesson', 'decision: spec', 'Which way?']) assert.ok(html.includes(t), t);
  assert.ok(html.includes('>All (7)</button>') && html.includes('>Approvals (6)</button>') && html.includes('>Ratify (1)</button>') && html.includes('>Digest (0)</button>') && html.includes('>Lessons (0)</button>') && !html.includes('>Sources ('), html);
});

test('specs/151 AC-4 (S2-fix): a Red card shows when it expires, Defer only moves it down, and new Red cards are named', () => {
  const rows = inboxRows(all);
  const red = rows.find((r) => r.id === 'ap_2')!;
  assert.ok(red.red && red.expires === 2_000 + 600_000 && red.tag.includes('CANNOT BE UNDONE'));
  assert.equal(rows.find((r) => r.id === 'ap_1')!.expires, 0, 'an amber card carries no expiry line');
  const html = renderToStaticMarkup(createElement(Decisions, { ...all, info, light: false, opened: { card: 'ap_2', fetchCard: null, decision: null }, detail: null }));
  assert.match(html, /RED · CANNOT BE UNDONE<\/span><span class="rel-time">expires \d\d:\d\d<\/span>/);
  assert.match(html, /RED ACTION · CANNOT BE UNDONE<\/span><span class="rel-time">expires \d\d:\d\d<\/span>/);
  // Defer: the row goes to the end of the operator's list; its expiry is the daemon's, unchanged.
  const moved = ordered(rows, ['approval:ap_2']);
  assert.equal(moved.at(-1)!.key, 'approval:ap_2');
  assert.equal(moved.at(-1)!.expires, red.expires);
  assert.ok(!/expires|timeout/.test(src('screens/Decisions.tsx').slice(src('screens/Decisions.tsx').indexOf('setDeferred((d)'), src('screens/Decisions.tsx').indexOf('setDeferred((d)') + 60)));
  assert.equal(newWords(2, 1), '2 new, 1 Red: show');
  assert.equal(newWords(3, 0), '3 new: show');
  assert.equal(newWords(0, 0), '');
});

test('specs/151 AC-4 (S2-fix review): tier unknown, unknown expiry, Red first, arrival order, the entry pick, gone rows and read-only', () => {
  // A card `approval.list` has not tiered yet is neither Red nor Amber (red-team P2a).
  const untiered = inboxRows({ ...all, cards: [] });
  assert.deepEqual(untiered.filter((r) => r.kind === 'approval').map((r) => [r.tag, r.tone]), [['TIER UNKNOWN', ''], ['TIER UNKNOWN', '']]);
  // A Red card whose time is not known: its expiry is said to be unknown, never "no deadline" (P2b), and it sorts last in its group (P2e).
  const late = inboxRows({ ...all, state: { ...all.state, approvals: { ...all.state.approvals, ap_3: { role: 'orchestrator', summary: 'late', since_ms: 0 }, ap_4: { role: 'orchestrator', summary: 'later', since_ms: 3_000 } } },
    cards: cardsOf([...['ap_1', 'ap_2', 'ap_3', 'ap_4'].map((id, i) => ({ approval_id: id, task_id: `t_${i}`, tier: id === 'ap_1' ? 'amber' : 'red', timeout_secs: 600 }))]) });
  assert.deepEqual(late.filter((r) => r.kind === 'approval').map((r) => r.id), ['ap_2', 'ap_4', 'ap_3', 'ap_1'], 'Red first (A3), each in arrival order, unknown time last');
  const html = renderToStaticMarkup(createElement(Decisions, { ...all, state: { ...all.state, approvals: { ap_3: { role: 'orchestrator', summary: 'late', since_ms: 0 } } }, cards: cardsOf([{ approval_id: 'ap_3', task_id: 't', tier: 'red', timeout_secs: 600 }]), info, light: false, opened: { card: 'ap_3', fetchCard: null, decision: null }, detail: createElement('div', { id: 'card-view' }) }));
  assert.ok(html.includes('expiry not known; unanswered, it is denied') && !html.includes('no deadline given'));
  // Read-only (A4): one line at the top of the detail.
  assert.ok(html.indexOf('Read-only: pair a key from a terminal to answer.') < html.indexOf('id="card-view"'));
  assert.ok(!renderToStaticMarkup(createElement(Decisions, { ...all, conn: { connected: true, detail: '', paired: 'k' }, info, light: false, opened: { card: 'ap_2', fetchCard: null, decision: null }, detail: null })).includes('Read-only'));
  // The entry pick: a Red card first; and it runs once, on entry only, so an arriving card never changes the selection (A1).
  assert.equal(entryPick(inboxRows(all))!.id, 'ap_2');
  assert.equal(entryPick(inboxRows({ ...all, cards: [] }))!.id, 'ap_1');
  assert.equal(entryPick([]), null);
  const view = src('screens/Decisions.tsx');
  assert.match(view, /if \(entered\.current \|\| !state\) return;\s*entered\.current = true;\s*const first = active \? null : entryPick\(steady\.rows\);/);
  // A row that went while the list was held opens nothing: disabled, and `open` returns first (P2c).
  assert.match(view, /<SplitRow key=\{r\.key\} active=\{r\.key === active\} disabled=\{steady\.gone\.has\(r\.key\)\}/);
  assert.match(view, /const open = \(r: InboxRow\) => \{\s*\/\/[^\n]*\n\s*if \(steady\.gone\.has\(r\.key\)\) return;/);
  // The Defer note sits below the card view, so the card's buttons never move (P2d).
  assert.ok(view.indexOf("{opensWith(sel) === 'here'") < view.indexOf('{deferred.includes(sel.key) && <div className="time">Deferred'));
});

test('specs/151 AC-3 (S2-fix review): a waiting entry whose card was answered says so and offers no card', () => {
  const ev: Envelope[] = [{ seq: 1, timestamp: '2026-12-10T10:02:00Z', type: 'approval.requested', agent: 'orchestrator', task_id: 't1', payload: { role: 'orchestrator', summary: 'run it', approval_id: 'ap_9' } }];
  const gone = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events: ev, light: false, openCard: () => {} }));
  assert.ok(gone.includes('<span class="tag">answered</span>') && !gone.includes('Open the card') && !gone.includes('waiting on you'));
});

test('specs/151 §9.2 item 2: the Decisions badge counts every kind, says ? when it cannot, and never 0', () => {
  const rows = inboxRows(all);
  assert.equal(inboxCount(rows, false), '7');
  assert.equal(inboxCount([], false), undefined, 'nothing waiting: no badge, never 0');
  assert.equal(inboxCount([], true), '?');
  assert.equal(inboxCount(rows.slice(0, 2), true), '2+?');
  // The badge on the sidebar item, its accessible name, and on the toggle while the sidebar is hidden.
  const work = NAV_GROUPS[0]!.items[1]!;
  const html = renderToStaticMarkup(createElement(NavButton, { item: work, current: false, count: '?', onOpen: () => {} }));
  assert.match(html, /aria-label="Decisions, \? waiting for you"/);
  assert.match(src('App.tsx'), /\{!prefs\.menu && decisionsCount !== undefined && <span className="menu-badge toggle-badge"/);
  // Spec 146 row 44: the roster lives in Agents & Skills (151 S5-fix); Chat no longer draws a copy (151-A2 §10.5, S6-fix).
  assert.doesNotMatch(src('screens/Activity.tsx'), /Roster/);
  assert.match(src('team.ts'), /roster\(/);
});
