// Spec 138b §21.2 item 5 and §22.1 item 4 (A10-S3): what Stop all sends from each conversation, the project every waiting card names, and
// a daemon that does not say what waits in all its projects.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { cardsOf, deadlineOf, fetchRequestsOf, placedOf, projectWords, raisedAt, sourceCardsOf } from '../src/card.ts';
import { cardState, NOT_SAID_WORDS, summaryLines, type DaemonList, type Summary } from '../src/daemons.ts';
import { inboxCount, inboxRows } from '../src/decisions.ts';
import { owedRows } from '../src/owed.ts';
import type { Request } from '../src/requests.ts';
import { CardBody, FetchRequestBody, FetchRequestView, SourceCardBody, SourceCardView } from '../src/screens/Card.tsx';
import { DecisionCard } from '../src/screens/Decision.tsx';
import { Decisions, openedKey, type Opened } from '../src/screens/Decisions.tsx';
import { RunStrip, Work } from '../src/screens/Work.tsx';
import type { Conn, OState } from '../src/types.ts';
import { cardsOf as refsOf, fetchRefsOf, needsFromDaemons, sourceRefsOf, stopAllConfirm, stopAllOf, unplacedWords, workRows } from '../src/work.ts';
import { click, find, html, installDom } from './mount-dom.ts';

const A = 'a'.repeat(32);
const H = '0'.repeat(64);
const NOW = 1_766_570_000_000;
const task = (id: string) => ({ id, flow: 'builder', prompt: 'go', status: 'running', started_ms: NOW - 1000, ended_ms: null });
const state = (over: Partial<OState> = {}): OState => ({ mission_id: 'm-1', tasks: { t_0001: task('t_0001') }, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [], ...over }) as unknown as OState;
const paired = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'answer'], methods: [] } as unknown as Conn;

test('spec 138b AC-A10-6 what Stop all sends, and where it is not offered', () => {
  // In a project it names it; with no project in the workspace, and with a daemon from before the field, it sends `all` alone, as before.
  assert.deepEqual(stopAllOf(state({ stop_all: { project_id: A, tasks: 3 } }), 1), { arg: { all: true, project_id: A }, tasks: 3 });
  assert.deepEqual(stopAllOf(state({ stop_all: { project_id: null, tasks: 2 } }), 1), { arg: { all: true }, tasks: 2 });
  assert.deepEqual(stopAllOf(state(), 1), { arg: { all: true }, tasks: 1, every: true });
  // A daemon's 0 is its count: the window's own, read earlier, does not take its place.
  assert.deepEqual(stopAllOf(state({ stop_all: { project_id: A, tasks: 0 } }), 1), { arg: { all: true, project_id: A }, tasks: 0 });
  // A conversation with no project in a workspace that has some.
  assert.equal(stopAllOf(state({ stop_all: null }), 1), null);
  // An answer that is not of the form never becomes "stop everything".
  for (const odd of [{ tasks: 1 }, { project_id: '', tasks: 1 }, { project_id: 'alpha', tasks: 1 }, { project_id: 7, tasks: 1 }, 'all', true]) assert.equal(stopAllOf(state({ stop_all: odd as never }), 1), null, JSON.stringify(odd));
  const inA = (tasks: number, over = {}) => ({ arg: { all: true as const, project_id: A }, tasks, ...over });
  assert.equal(stopAllConfirm(inA(1)), 'Stop the 1 running task in this project');
  assert.equal(stopAllConfirm(inA(3)), 'Stop all 3 running tasks in this project');
  assert.equal(stopAllConfirm(inA(0)), null);
  // An older daemon stops every conversation's tasks, which the count of this one would hide.
  assert.equal(stopAllConfirm(stopAllOf(state(), 1)), 'Stop everything Delphi is running, in every conversation');
  assert.equal(stopAllConfirm(stopAllOf(state(), 0)), null);
  assert.equal(unplacedWords(inA(1)), '');
  assert.match(unplacedWords(stopAllOf(state({ stop_all: { project_id: A, tasks: 1, unplaced: 2 } }), 1)), /^2 more running tasks are in conversations whose project cannot be read\. Stop all leaves them/);
});

/** The Work view's own Stop all and the strip's are the same act, so both are held to the same steps. */
const STOPS: [string, (s: OState, send: (r: Request) => Promise<never>) => React.ReactElement][] = [
  ['the strip', (s, send) => <RunStrip bridge={{ kind: 'app' } as Bridge} state={s} cards={[]} conn={paired} now={NOW} send={send} workOpen={false} onWork={() => {}} />],
  ['the Work view', (s, send) => <Work embedded bridge={{ kind: 'app', owed: async () => ({ items: [] }) } as unknown as Bridge} state={s} cards={[]} conn={paired} now={NOW} send={send} />],
];
for (const [where, drawn] of STOPS) test(`spec 138b AC-A10-6 ${where}: Stop all sends the project it was drawn in, and is not there in a conversation with none`, async () => {
  const doc = installDom();
  const { createRoot } = await import('react-dom/client');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const sent: Request[] = [];
  const send = async (r: Request) => { sent.push(r); return {}; };
  const show = (s: OState) => act(async () => { root.render(drawn(s, send as never)); });
  const button = (text: string) => find(host, (e) => e.tagName === 'button' && e.textContent === text);

  await show(state({ stop_all: { project_id: A, tasks: 2 } }));
  await act(async () => { click(button('Stop all')!); });
  assert.ok(button('Stop all 2 running tasks in this project'), html(host));
  // Another conversation is drawn while the confirmation is open: it closes, so the click is not for a scope that changed under it.
  await show(state({ mission_id: 'm-2', stop_all: { project_id: 'b'.repeat(32), tasks: 2 } }));
  assert.equal(button('Stop all 2 running tasks in this project'), null);
  await show(state({ stop_all: { project_id: A, tasks: 2 } }));
  await act(async () => { click(button('Stop all')!); });
  await act(async () => { click(button('Stop all 2 running tasks in this project')!); });
  assert.deepEqual(sent, [{ what: 'task.cancel', arg: { all: true, project_id: A } }]);
  assert.match(html(host), /Stopped every running task in this project\./);

  await show(state({ mission_id: 'm-3', stop_all: null }));
  assert.equal(button('Stop all'), null, 'each task has its own Stop in the Work view');
  await show(state({ mission_id: 'm-4', stop_all: { project_id: null, tasks: 1 } }));
  await act(async () => { click(button('Stop all')!); });
  await act(async () => { click(button('Stop the 1 running task')!); });
  assert.deepEqual(sent[1], { what: 'task.cancel', arg: { all: true } });

  // The conversation stays and what would be stopped changes: a project appears, or Stop all is no longer offered. What was asked for no
  // project is never sent once there is one, and it is asked again.
  for (const then of [{ project_id: A, tasks: 1 }, null, undefined]) {
    await show(state({ mission_id: 'm-4', stop_all: { project_id: null, tasks: 1 } }));
    await act(async () => { click(button('Stop all')!); });
    const old = button('Stop the 1 running task')!;
    assert.ok(old);
    await show(state({ mission_id: 'm-4', stop_all: then }));
    assert.equal(find(host, (e) => e.tagName === 'button' && /^Stop (the 1|all 1|everything)/.test(e.textContent ?? '')), null, JSON.stringify(then));
    await show(state({ mission_id: 'm-4', stop_all: { project_id: null, tasks: 1 } }));
    assert.equal(button('Stop the 1 running task'), null, 'closed, not only hidden');
  }
  await show(state({ mission_id: 'm-4' }));
  await act(async () => { click(button('Stop all')!); });
  assert.ok(button('Stop everything Delphi is running, in every conversation'), html(host));
  assert.equal(sent.length, 2);
  await show(state({ stop_all: { project_id: A, tasks: 1, unplaced: 1 } }));
  assert.match(html(host), /1 more running task is in a conversation whose project cannot be read/);
  await act(async () => { root.unmount(); });
});

const approval = (over: Record<string, unknown> = {}) => ({ approval_id: 'ap_9', task_id: 't_0001', span_id: 's1', role: 'builder', tier: 'red', tool: 'shell', pattern: 'shell make', summary: 'make', payload: { command: 'make' }, payload_blake3: H, workspace: 'ws_1', timeout_secs: 600, similar_allowed: false, session_allowed: false, mission_id: 'm-2', since_ms: NOW - 60_000, ...over });
const source = (over: Record<string, unknown> = {}) => ({ id: 'raised:rd_001', mission_id: 'm-2', host: 'tides.example', host_unicode: 'tides.example', payload_blake3: H, evidence: { host: 'tides.example', host_unicode: 'tides.example', runs: 2, pages: 2, claims: 4, quotes_found: 4, contested: 1, disproved: 0 }, choices: ['trust', 'reject', 'not_now'], kinds: ['journal'], raised: '2026-12-05T10:00:00Z', ...over });
const fetch = (over: Record<string, unknown> = {}) => ({ id: 'raised:rd_002', mission_id: 'm-2', topic_id: 'tp_tides', payload_blake3: H, raised_at: 1, items: [{ index: 0, type: 'query', query: 'tides', provider: 'brave' }], ...over });

test('spec 138b AC-A10-6 every card names its project, whichever mission is shown, and says when it has none', () => {
  const body = (c: Record<string, unknown>) => {
    const card = cardsOf([approval(c)])[0]!;
    return renderToStaticMarkup(<CardBody card={card} info={null} light={false} deadline={0} now={NOW} still can="answer" outcome={null} elsewhere={null} open={{}} reason="" armed onShowAll={() => {}} onReason={() => {}} onAnswer={() => {}} />);
  };
  const trust = (c: Record<string, unknown>) => renderToStaticMarkup(<SourceCardBody card={sourceCardsOf({ cards: [source(c)] })[0]!} can="answer" kind={null} sent={null} outcome={null} armed onKind={() => {}} onAnswer={() => {}} />);
  const pages = (c: Record<string, unknown>) => renderToStaticMarkup(<FetchRequestBody card={fetchRequestsOf({ fetch_requests: [fetch(c)] })[0]!} can="answer" ticked={[]} sent={null} outcome={null} armed onTick={() => {}} onAnswer={() => {}} />);
  const text = (s: string) => s.replace(/<[^>]+>/g, '|').replace(/\|+/g, '|');
  const state1 = state();
  for (const [project, words] of [[{ id: A, name: 'alpha', under: null }, 'alpha'], [{ id: A, name: 'alpha', under: 'work' }, 'alpha (work)'], [null, 'No project'], [{ id: A, name: null, under: null }, 'A project Delphi has no record of now']] as const) {
    assert.equal(projectWords(placedOf({ project }).project!), words);
    for (const draw of [body, trust, pages]) assert.ok(text(draw({ project })).includes(`|Project|${words}|`), `${words}: ${text(draw({ project }))}`);
    const rows = inboxRows({ state: state1, cards: refsOf([approval({ project })]), sources: sourceRefsOf({ cards: [source({ project })] }), fetches: fetchRefsOf({ fetch_requests: [fetch({ project })] }), owed: [], held: null, staged: null });
    assert.deepEqual(rows.map((r) => r.project && projectWords(r.project)).filter(Boolean).length, project ? 3 : 0);
    assert.deepEqual(rows.map((r) => projectWords(r.project!)), [words, words, words]);
  }
  // A daemon from before the field: nothing is claimed.
  for (const draw of [body, trust, pages]) assert.ok(!text(draw({})).includes('|Project|'));
  // The name is a folder's: marked where it hides a character, at most 80 characters, and never markup.
  const odd = body({ project: { id: A, name: `<b>x</b>\u202e${'y'.repeat(200)}`, under: null } });
  assert.ok(!odd.includes('<b>x') && !odd.includes('\u202e') && !odd.includes('y'.repeat(80)), odd);
});

test('spec 138b AC-A10-6 a card of another mission shows its own deadline and is not drawn on this mission\'s task of the same id', () => {
  const s = state();
  const card = cardsOf([approval()])[0]!;
  assert.equal(deadlineOf(raisedAt('ap_9', s, []) || card.since_ms, card), NOW - 60_000 + 600_000);
  const row = inboxRows({ state: s, cards: refsOf([approval()]), sources: [], fetches: [], owed: [], held: null, staged: null })[0]!;
  assert.equal(row.expires, NOW - 60_000 + 600_000);
  assert.equal(workRows(s, refsOf([approval()]), NOW)[0]!.card ?? null, null);
  assert.equal(workRows(s, refsOf([approval({ mission_id: 'm-1' })]), NOW)[0]!.card, 'ap_9');
});

test('spec 138b AC-A10-6 the Decisions list names each card\'s project', () => {
  const out = renderToStaticMarkup(<Decisions state={state()} info={null} light={false} cards={refsOf([approval({ project: { id: A, name: 'alpha', under: null } }), approval({ approval_id: 'ap_10', project: null })])} sources={[]} fetches={[]} owed={[]} opened={{ card: null, fetchCard: null, decision: null }} detail={null} />);
  assert.ok(out.includes('>alpha<') && out.includes('>No project<'), out);
});

test('spec 138b AC-A10-10 a daemon that does not say what waits in all its projects is not checked, never 0', () => {
  const s: Summary = { running: 1, waiting: 0, escalated: 0, approvals: null, oldest_approval_ms: null, mission: 'm', session: 's', tokens: 0 };
  const d = (hash: string, summary: Summary) => ({ hash, state: 'running' as const, answers: true, workspace_name: hash, workspace: '', home: '', version: '0.7.6', pid: 1, started: '', summary });
  const list: DaemonList = { held: false, current: 'a', app_version: '0.7.7', daemons: [d('a', s), d('b', { ...s, approvals: 2 })] };
  assert.deepEqual(needsFromDaemons(list), { cards: 2, not_checked: 1 });
  assert.equal(cardState(list.daemons[0]!), 'not checked');
  assert.ok(summaryLines(s, NOW).includes(NOT_SAID_WORDS), summaryLines(s, NOW).join('; '));
});

const place = (name: string) => ({ project: { id: A, name, under: null } });
const HF = '1'.repeat(64);
/** Three missions, each with an `rd_001`: a fetch card in two, a question in the one shown and in a fourth. */
const TWO_FETCHES = { cards: [], fetch_requests: [fetch({ id: 'raised:rd_001', mission_id: 'm-a', ...place('alpha') }), fetch({ id: 'raised:rd_001', mission_id: 'm-b', payload_blake3: HF, items: [{ index: 0, type: 'query', query: 'harbours', provider: 'brave' }], ...place('beta') })] };
const OWED = { mission_id: 'm-1', items: [{ kind: 'decision', id: 'raised:rd_001', label: 'decision: question', age_secs: 60, count: 1, project: null }], elsewhere: [
  { kind: 'decision', id: 'raised:rd_001', label: 'decision: spec', age_secs: 90, count: 1, mission_id: 'm-c', ...place('gamma') },
  // Only a decision that names its mission can be answered there: anything else here is not listed.
  { kind: 'decision', id: 'raised:rd_002', label: 'decision: spec', count: 1 }, { kind: 'rule', id: 'm-c/lp_1', label: 'proposed rule', count: 1, mission_id: 'm-c' },
] };

test('spec 138b AC-A10-6 cards of one id in several missions are each listed, counted and opened as their own', async () => {
  const s = state();
  const input = { state: s, cards: refsOf([approval()]), sources: sourceRefsOf(TWO_FETCHES), fetches: fetchRefsOf(TWO_FETCHES), owed: owedRows(OWED), held: null, staged: null };
  const rows = inboxRows(input);
  assert.deepEqual(rows.map((r) => [r.kind, r.id, r.mission ?? '', r.project === undefined ? '' : projectWords(r.project)]), [
    ['approval', 'ap_9', '', ''], ['fetch', 'raised:rd_001', 'm-a', 'alpha'], ['fetch', 'raised:rd_001', 'm-b', 'beta'],
    ['owed', 'raised:rd_001', 'm-1', 'No project'], ['owed', 'raised:rd_001', 'm-c', 'gamma'],
  ]);
  assert.equal(new Set(rows.map((r) => r.key)).size, 5);
  assert.equal(inboxCount(rows, false), '5');
  // The same card in the owed list and the cards' own is one row; an older daemon's card with no mission still matches by its id.
  const source1 = { cards: [source({ mission_id: 'm-1' })] };
  const owedSource = { mission_id: 'm-1', items: [{ kind: 'decision', id: 'raised:rd_001', label: 'decision: source', count: 1 }] };
  assert.equal(inboxRows({ ...input, cards: [], fetches: [], sources: sourceRefsOf(source1), owed: owedRows(owedSource) }).length, 1);
  assert.equal(inboxRows({ ...input, cards: [], fetches: [], sources: [{ id: 'raised:rd_001', host: 'tides.example' }], owed: owedRows(owedSource) }).length, 1);

  // Each row opens its own mission's.
  const doc = installDom();
  const { createRoot } = await import('react-dom/client');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const opens: string[] = [];
  const none: Opened = { card: null, fetchCard: null, decision: null };
  const draw = (opened: Opened) => act(async () => { root.render(<Decisions {...input} info={null} light={false} opened={opened} detail={null} openCard={() => {}} openFetch={(id, m) => { opens.push(`fetch ${m} ${id}`); }} openDecision={(id, m) => { opens.push(`decision ${m} ${id}`); }} />); });
  await draw({ ...none, card: 'ap_9' });
  for (const i of [1, 2, 3, 4]) await act(async () => { click(find(host, (e) => e.getAttribute('data-row') === String(i))!); });
  assert.deepEqual(opens, ['fetch m-a raised:rd_001', 'fetch m-b raised:rd_001', 'decision m-1 raised:rd_001', 'decision m-c raised:rd_001']);
  assert.equal(openedKey({ ...none, fetchCard: 'raised:rd_001', mission: 'm-b' }, rows), rows[2]!.key);
  assert.equal(openedKey({ ...none, decision: 'raised:rd_001', mission: 'm-c' }, rows), rows[4]!.key);
  await act(async () => { root.unmount(); });
});

test('spec 138b AC-A10-6 a card or a decision that is open is read, drawn and bound in its own mission', async () => {
  const doc = installDom();
  const { createRoot } = await import('react-dom/client');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const items: unknown[] = [], reads: unknown[] = [];
  const sources = { ...TWO_FETCHES, cards: [source({ mission_id: 'm-d', host: 'one.example', evidence: { ...source().evidence as object, host: 'one.example', host_unicode: null } }), source({ mission_id: 'm-e' })] };
  const bridge = { kind: 'app', sourceCards: async () => sources, nonce: async (i: unknown) => { items.push(i); return 'ab'.repeat(16); }, guardRearm: async (i: unknown) => { items.push(i); return 'ab'.repeat(16); }, decision: async (...a: unknown[]) => { reads.push(a); throw new Error('read'); } } as unknown as Bridge;
  const conn = { ...paired, grants: ['read', 'control', 'answer', 'private'], methods: ['answer', 'decision.get', 'owed.list', 'task.cancel'] } as unknown as Conn;
  const rest = { bridge, conn, oldDaemon: false, onOldDaemon: () => {}, onClose: () => {} };
  await act(async () => { root.render(<FetchRequestView {...rest} id="raised:rd_001" mission="m-b" />); });
  assert.ok(html(host).includes('harbours') && html(host).includes('beta') && !html(host).includes('alpha'), html(host));
  await act(async () => { root.render(<SourceCardView {...rest} id="raised:rd_001" mission="m-e" />); });
  assert.ok(html(host).includes('tides.example') && !html(host).includes('one.example'));
  assert.deepEqual((items as { mission?: string }[]).map((i) => i.mission), ['m-b', 'm-e']);
  await act(async () => { root.render(<DecisionCard bridge={bridge} conn={conn} id="raised:rd_001" mission="m-c" onClose={() => {}} />); });
  assert.deepEqual(reads, [['raised:rd_001', 'm-c']]);
  await act(async () => { root.unmount(); });
});
