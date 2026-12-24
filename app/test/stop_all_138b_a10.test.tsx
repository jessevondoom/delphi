// Spec 138b §21.2 item 5 and §22.1 item 4 (A10-S3): what Stop all sends from each conversation, the project every waiting card names, and
// a daemon that does not say what waits in all its projects.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { cardsOf, deadlineOf, fetchRequestsOf, placedOf, projectWords, raisedAt, sourceCardsOf } from '../src/card.ts';
import { cardState, NOT_SAID_WORDS, summaryLines, type DaemonList, type Summary } from '../src/daemons.ts';
import { inboxRows } from '../src/decisions.ts';
import type { Request } from '../src/requests.ts';
import { CardBody, FetchRequestBody, SourceCardBody } from '../src/screens/Card.tsx';
import { Decisions } from '../src/screens/Decisions.tsx';
import { RunStrip } from '../src/screens/Work.tsx';
import type { Conn, OState } from '../src/types.ts';
import { cardsOf as refsOf, fetchRefsOf, needsFromDaemons, sourceRefsOf, stopAllConfirm, stopAllOf, workRows } from '../src/work.ts';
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
  assert.deepEqual(stopAllOf(state(), 1), { arg: { all: true }, tasks: 1 });
  // A conversation with no project in a workspace that has some.
  assert.equal(stopAllOf(state({ stop_all: null }), 1), null);
  // An answer that is not of the form never becomes "stop everything".
  for (const odd of [{ tasks: 1 }, { project_id: '', tasks: 1 }, { project_id: 'alpha', tasks: 1 }, { project_id: 7, tasks: 1 }, 'all', true]) assert.equal(stopAllOf(state({ stop_all: odd as never }), 1), null, JSON.stringify(odd));
  assert.equal(stopAllConfirm(1, true), 'Stop the 1 running task in this project');
  assert.equal(stopAllConfirm(3, true), 'Stop all 3 running tasks in this project');
  assert.equal(stopAllConfirm(0, true), null);
});

test('spec 138b AC-A10-6 the strip\'s Stop all sends the project it was drawn in, and is not there in a conversation with none', async () => {
  const doc = installDom();
  const { createRoot } = await import('react-dom/client');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const sent: Request[] = [];
  const send = async (r: Request) => { sent.push(r); return {}; };
  const show = (s: OState) => act(async () => { root.render(<RunStrip bridge={{ kind: 'app' } as Bridge} state={s} cards={[]} conn={paired} now={NOW} send={send} workOpen={false} onWork={() => {}} />); });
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
