import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { inertBridge, type Bridge, type Listener } from '../src/bridge.ts';
import type { DaemonList, Summary } from '../src/daemons.ts';
import { LiveReply, liveOf, OwedList, Work } from '../src/screens/Work.tsx';
import { appended, droppedWords, LIVE_MAX, LiveText, type LiveEntry } from '../src/live.ts';
import { HOSTILE, assertInert } from './hostile.ts';
import { owedRows, owedWhere, shellQuote, UNUSUAL_ID, type OwedRow } from '../src/owed.ts';
import type { Conn, Envelope, OState } from '../src/types.ts';
import { badgeFor, canControl, cardsOf, composer, elapsedWords, interactiveRoles, liveCount, MOVED_ON, needsFromDaemons, needsLine, needsOf, PROMPT_MAX, stopAllConfirm, stopOne, titleFor, turnArg, workRows } from '../src/work.ts';

const NOW = Date.parse('2026-12-04T12:00:00Z');
const tokens = { input: 100, cache_read: 0, cache_write: 0, output: 20, thinking: 3 };
const task = (id: string, flow: string, status: string, started: number, ended: number | null = null) => ({ id, flow, prompt: `do ${id}`, status, tokens, started_ms: started, ended_ms: ended });
const state = (tasks: ReturnType<typeof task>[], extra: Partial<OState> = {}): OState => ({ agents: {}, nodes: {}, councils: [], tasks: Object.fromEntries(tasks.map((t) => [t.id, t])), mission_id: 'm-1', ...extra });
const controlled: Conn = { connected: true, detail: '', paired: 'laptop', grants: ['read', 'request', 'control'] };
const appBridge = () => ({ kind: 'app' }) as unknown as Bridge;
const send = async () => ({});
const draw = (s: OState | null, conn: Conn = controlled, bridge: Bridge | null = appBridge()) => renderToStaticMarkup(createElement(Work, { bridge, state: s, cards: [], conn, now: NOW, send }));

test('spec 138a AC-8 the Work view lists every task with role, state, elapsed time, tokens and its waiting card', () => {
  const s = state([task('t_1', 'builder', 'running', NOW - 252_000), task('t_2', 'scout', 'done', NOW - 3_600_000, NOW - 3_000_000), task('t_3', 'architect', 'running', NOW - 5_000)], {
    approvals: { ap_9: { role: 'builder', summary: 'run tests', since_ms: NOW - 1000, task_id: 't_1' } },
    nodes: { n3: { id: 'n3', role: 'architect', parent: null, depth: 0, task_id: 't_3', state: 'pending', started_ms: NOW, ended_ms: null, after: [] } },
  });
  const rows = workRows(s, [], NOW);
  assert.deepEqual(rows.map((r) => [r.id, r.role, r.state, r.elapsed, r.tokens, r.card]), [
    ['t_3', 'architect', 'queued', '5s', 123, null],
    ['t_1', 'builder', 'waiting on a card', '4m 12s', 123, 'ap_9'],
    ['t_2', 'scout', 'done', '10m 00s', 123, null],
  ]);
  assert.deepEqual([elapsedWords(45_000), elapsedWords(7_500_000), elapsedWords(-1)], ['45s', '2h 05m', '']);
  // A daemon from before L1 sends no times: the row has no elapsed time, and still a state.
  assert.equal(workRows(state([{ ...task('t_4', 'scout', 'running', 0), started_ms: undefined } as never]), [], NOW)[0]!.elapsed, '');
  const html = draw(s);
  for (const want of ['t_1', 'builder', 'waiting on a card', '4m 12s', '123 tokens', 'ap_9']) assert.ok(html.includes(want), want);
});

test('spec 138a AC-8 the view is rebuilt on resync and never shows an ended task running', () => {
  // `approval.list` read before the task ended still names its card: the daemon's end wins, and it is not waiting.
  const stale = cardsOf([{ approval_id: 'ap_1', task_id: 't_1' }, { approval_id: 'ap_2', task_id: 't_2' }, { nonsense: true }, 'x']);
  assert.equal(stale.length, 2);
  const s = state([task('t_1', 'builder', 'cancelled', NOW - 60_000, NOW - 30_000), task('t_2', 'scout', 'failed', NOW - 60_000, NOW - 1_000), task('t_3', 'red-team', 'escalated', NOW - 60_000, NOW - 2_000), task('t_4', 'writer', 'running', NOW - 60_000, NOW - 3_000)]);
  const rows = workRows(s, stale, NOW);
  assert.deepEqual(rows.map((r) => [r.id, r.state, r.card]).sort(), [['t_1', 'cancelled', null], ['t_2', 'failed', null], ['t_3', 'blocked', null], ['t_4', 'done', null]]);
  assert.ok(rows.every((r) => r.state !== 'running'));
  assert.equal(rows.find((r) => r.id === 't_1')!.elapsed, '30s', 'an ended task counts to its end, not to now');
  assert.equal(liveCount(rows), 0);
  // The window rebuilds from `observe.state` and `approval.list` on a reconnect, a resync and focus (App.tsx): not from the fold.
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  const all = app.slice(app.indexOf('const all = (): Promise<boolean> => {'), app.indexOf('};', app.indexOf('const all = (): Promise<boolean> => {')));
  assert.ok(all.includes('refetch()') && all.includes('cardsNow()'), all);
  assert.match(app, /else if \(ready\.current && was\.connected && was\.epoch === c\.epoch\) void all\(\);\s*else void reopen\(\);/);
  assert.match(app, /resync: \(\) => \{ void all\(\); \}/);
  assert.match(app, /focus: \(\) => \{ void all\(\); needsNow\(\); \}/);
  // And the bridge tells the window of focus, of the 30-second total, and of the cards it read while the window was hidden.
  const bridge = readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8');
  for (const ev of ['delphi://focus', 'delphi://needs', 'delphi://approvals', 'delphi://resync']) assert.ok(bridge.includes(ev), ev);
});

test('spec 138a AC-7 Stop all confirms with the running count only when any run, other Stops never confirm', () => {
  const all = (tasks: number) => ({ arg: { all: true as const }, tasks });
  assert.equal(stopAllConfirm(all(0)), null);
  assert.equal(stopAllConfirm(all(1)), 'Stop the 1 running task');
  assert.equal(stopAllConfirm(all(3)), 'Stop all 3 running tasks');
  const running = state([task('t_1', 'builder', 'running', NOW - 1000), task('t_2', 'scout', 'running', NOW - 2000), task('t_3', 'writer', 'done', NOW - 9000, NOW - 5000)]);
  const html = draw(running);
  assert.equal((html.match(/>Stop<\/button>/g) ?? []).length, 2, 'a Stop on each live task, none on an ended one');
  assert.ok(html.includes('>Stop all</button>'));
  assert.ok(!html.includes('Stop all 2 running tasks'), 'the confirmation is not open until Stop all is pressed');
  // Nothing running: no Stop all, so nothing to confirm.
  const idle = draw(state([task('t_3', 'writer', 'done', NOW - 9000, NOW - 5000)]));
  assert.ok(!idle.includes('Stop all') && !idle.includes('>Stop<'));
  // A Stop on a task sends its id at once; only Stop all goes through `confirming`.
  const src = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  const one = src.slice(src.indexOf('const stop = (id: string) => {'), src.indexOf('// Stop all, after'));
  assert.ok(one.includes("send({ what: 'task.cancel', arg })") && !one.includes('setConfirming') && !/confirm\(/.test(one), one);
  assert.match(src, /onClick=\{\(\) => setConfirming\(what\)\}>Stop all</);
  assert.match(src, /onClick=\{stopAll\}>\{ask\}</);
  assert.deepEqual(stopOne('t_0004'), { task_id: 't_0004' });
  for (const bad of ['', 't_', 'x_1', 't_1; rm', 't_1\n', '../t_1']) assert.equal(stopOne(bad), null, bad);
});

test('spec 138a AC-7 a window without `control` offers no Stop and says how to get it', () => {
  assert.ok(canControl(controlled));
  assert.ok(!canControl({ ...controlled, grants: ['read', 'request'] }) && !canControl({ ...controlled, paired: null }) && !canControl({ ...controlled, connected: false }));
  const running = state([task('t_1', 'builder', 'running', NOW - 1000)]);
  const withoutGrant = draw(running, { ...controlled, grants: ['read'] });
  assert.ok(!withoutGrant.includes('>Stop<') && !withoutGrant.includes('Stop all'));
  assert.ok(withoutGrant.includes('delphi app grant &lt;name&gt; control') && !withoutGrant.includes('laptop control'), withoutGrant);
  const fixture = draw(running, controlled, { kind: 'fixture' } as unknown as Bridge);
  assert.ok(!fixture.includes('>Stop<') && fixture.includes('Sample data'));
});

test('spec 138a AC-5 text not typed by the operator renders inert in the Work view', () => {
  const hostile = '<img src=x onerror=alert(1)><script>alert(2)</script>[click](javascript:alert(3))‮gnp.exe';
  const s = state([{ ...task('t_1', hostile, 'running', NOW - 1000), prompt: hostile }], { mission_id: hostile, approvals: { [hostile]: { role: hostile, summary: hostile, since_ms: 1, task_id: 't_1' } } });
  const html = draw(s);
  assert.ok(!html.includes('<script') && !html.includes('<img') && !html.includes('href='), html);
  assert.ok(html.includes('&lt;script&gt;') && html.includes('&lt;img'));
  // The only controls are buttons, and what a Stop sends is the daemon's task id, never the text around it.
  assert.deepEqual([...html.matchAll(/<(a|form|input|iframe)\b/g)], []);
});

const summary = (approvals: number): Summary => ({ running: 1, waiting: approvals, escalated: 0, approvals, oldest_approval_ms: approvals ? 1 : null, mission: 'm', session: 's', tokens: 0 });
const daemon = (hash: string, state: 'running' | 'stopped' | 'older', s: Summary | null) => ({ hash, state, answers: state !== 'stopped', workspace_name: hash, workspace: '', home: '', version: '0.6.6', pid: 1, started: '', summary: s });

test('spec 138a AC-8 total across workspaces', () => {
  const list: DaemonList = { held: false, current: 'a', app_version: '0.6.6', daemons: [daemon('a', 'running', summary(2)), daemon('b', 'running', summary(1)), daemon('c', 'running', summary(0)), daemon('d', 'running', null), daemon('e', 'stopped', null), daemon('f', 'older', null)] };
  const n = needsFromDaemons(list);
  // Cards, not agents: a waiting agent is the same card. One not summarized is `not checked`, never 0, and adds nothing.
  assert.deepEqual(n, { cards: 3, not_checked: 1 });
  assert.equal(needsLine(n), '3 waiting on you · 1 not checked');
  assert.equal(needsLine({ cards: 0, not_checked: 2 }), '2 not checked');
  assert.equal(needsLine(null), '');
  // What the bridge sends is read as counts only; anything else is nothing.
  assert.deepEqual(needsOf({ cards: 4, not_checked: 1, role: 'builder' }), { cards: 4, not_checked: 1 });
  assert.deepEqual(needsOf({ cards: '4', not_checked: -1 }), { cards: 0, not_checked: 0 });
  assert.deepEqual(needsOf(null), { cards: 0, not_checked: 0 });
});

test('spec 138a AC-8 the inert bridge passes focus, the needs-you total and the hidden-window cards on to the window', async () => {
  let inner: Listener | null = null;
  const raw = { kind: 'app', needs: async () => ({ cards: 2, not_checked: 1, role: 'x' }), subscribe: (l: Listener) => { inner = l; return () => {}; } } as unknown as Bridge;
  const b = inertBridge(raw);
  const got: unknown[] = [];
  b.subscribe({ event: () => {}, conn: () => {}, resync: () => {}, focus: () => got.push('focus'), needs: (n) => got.push(n), approvals: (l, from) => got.push(l, from) });
  inner!.focus!();
  inner!.needs!({ cards: 3, not_checked: 0, extra: 'text' } as never);
  inner!.approvals!([{ approval_id: 'ap_1', task_id: 't_1' }], 'h1');
  assert.deepEqual(got, ['focus', { cards: 3, not_checked: 0 }, [{ approval_id: 'ap_1', task_id: 't_1' }], 'h1']);
  assert.deepEqual(await b.needs(), { cards: 2, not_checked: 1 }, 'counts only, whatever else came with them');
});

test('spec 138a AC-16 no waiting card clears the badge and the title count', () => {
  assert.deepEqual([titleFor({ cards: 3, not_checked: 0 }), badgeFor({ cards: 3, not_checked: 0 })], ['Delphi (3)', 3]);
  for (const none of [null, { cards: 0, not_checked: 0 }, { cards: 0, not_checked: 4 }]) {
    assert.deepEqual([titleFor(none), badgeFor(none)], ['Delphi', null], JSON.stringify(none));
  }
  assert.equal(needsLine({ cards: 0, not_checked: 0 }), '', 'the title row says nothing when nothing waits');
});

// ---- Spec 138a D4: the composer without the driver seat (§13.5; AC-10, AC-11, the app's halves) ----

const composerOf = (html: string) => html.slice(html.indexOf('aria-label="Send a turn"'), html.indexOf('</section>'));
const drawComposer = (c: Conn, s: OState = state([task('t_1', 'scout', 'running', NOW - 1000)])) =>
  renderToStaticMarkup(createElement(Work, { bridge: appBridge(), state: s, cards: [], conn: c, now: NOW, send }));

test('spec 138a AC-10 the composer has no To field and no seat: no Drive here, Release the seat, Take over or seat footer', () => {
  const html = composerOf(drawComposer(controlled));
  for (const gone of ['Drive here', 'Release the seat', 'Take over', 'driver seat', 'composer-role', '>To<', '<select', 'data-seat']) assert.ok(!html.includes(gone), `${gone}: ${html}`);
  // The box is empty, never filled from a task's prompt, and enabled; Send waits for text.
  assert.match(html, /<textarea[^>]*><\/textarea>/);
  assert.ok(!/<textarea[^>]*disabled/.test(html) && !html.includes('do t_1'));
  assert.match(html, /<button type="button" class="btn" disabled="">Send<\/button>/);
  // Without `control`, or with sample data, there is no composer: it says how to get one.
  assert.ok(composerOf(drawComposer({ ...controlled, grants: ['read'] })).includes('delphi app grant &lt;name&gt; control'));
  // No view of the app names the seat any more: every refusal that sent the operator to "Drive here" is gone (§13.5 item 1).
  for (const f of ['screens/Work.tsx', 'screens/Council.tsx', 'screens/Missions.tsx', 'screens/Handoff.tsx', 'screens/Restart.tsx', 'screens/ResearchRun.tsx', 'research.ts', 'restart.ts', 'sessions.ts', 'team.ts', 'card.ts', 'work.ts', 'bridge.ts', 'bridge-app.ts', 'types.ts', 'requests.ts']) {
    const src = readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
    assert.ok(!/Drive here|Take over|Release the seat|seat\.release|seat\?\.|conn\.seat\b|\.drive\(/.test(src), f);
  }
});

test('spec 138a AC-11 a turn is the operator text as typed, with no target, sent once per press; a moved-on thread keeps the text', async () => {
  const typed = '  @Hermes look at the tides.\n\n\tThen   write ‮ it up.  ';
  const sent: unknown[] = [];
  let release: (v: unknown) => void = () => {};
  const ctl = composer(() => (arg) => { sent.push(arg); return new Promise((ok) => { release = ok; }); });
  const one = ctl.send(typed);
  // A second press while the first is in flight sends nothing.
  assert.equal(await ctl.send('again'), null);
  release({ task_id: 't_9', seq: 1 });
  assert.deepEqual(await one, { task_id: 't_9', seq: 1 });
  assert.deepEqual(sent, [{ prompt: typed }]);
  assert.equal(ctl.busy, false);
  // Blank or too long is not sent; the prompt is never trimmed.
  assert.equal(turnArg('x'.repeat(PROMPT_MAX))!.prompt.length, PROMPT_MAX);
  for (const text of ['', ' \n\t', 'é'.repeat(PROMPT_MAX + 1)]) assert.equal(turnArg(text), null, text.slice(0, 5));
  assert.deepEqual(interactiveRoles({ interactive_agents: ['orchestrator', 'scout', '<b>x</b>', 7, 'red-team'] }), ['orchestrator', 'scout', 'red-team']);
  assert.deepEqual(interactiveRoles(null), []);
  // The bridge's moved-on refusal (`thread_seq_mismatch`) is known by its fixed words; the composer redraws and keeps the text (§13.5 item 2).
  assert.ok(MOVED_ON.test('the thread moved on since this window drew it; nothing was sent: send it again'));
  const src = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  const onSend = src.slice(src.indexOf('const sendTurn = () => {'), src.indexOf('const ready ='));
  const refused = onSend.slice(onSend.indexOf('(e: unknown) =>'));
  assert.ok(refused.includes('MOVED_ON.test(raw)') && refused.includes('setLine(MOVED_ON_WORDS); onSent?.();') && !refused.includes('setTyped('), refused);
  assert.ok(onSend.indexOf("setTyped('')") < onSend.indexOf('(e: unknown) =>'), 'the text is cleared only once the daemon took the turn');
  // What runs when the composer is shown is a read of the roles, and nothing else.
  const effect = src.slice(src.indexOf('useEffect(() => {', src.indexOf('export function Composer')), src.indexOf('}, [may, bridge, conn.connected]);'));
  assert.ok(effect.includes('bridge.session()') && !/send\(|submit|ctl\./.test(effect), effect);
});

test('spec 138b K1 the Work view lists the open source cards by host, steady as its task rows are (AC-18)', () => {
  const conn: Conn = { connected: true, detail: 'x' };
  const sources = [{ id: 'raised:rd_001', host: 'pub.example' }, { id: 'raised:rd_002', host: 'xn--mnchen-3ya.example' }];
  const html = renderToStaticMarkup(createElement(Work, { bridge: null, state: state([]), cards: [], sources, conn, now: NOW, openCard: () => {} }));
  assert.match(html, /aria-label="Sources asking for your trust"/);
  assert.equal([...html.matchAll(/>Open the card</g)].length, 2);
  assert.match(html, /pub\.example[\s\S]*xn--mnchen-3ya\.example/);
  assert.ok(!renderToStaticMarkup(createElement(Work, { bridge: null, state: state([]), cards: [], sources: [], conn, now: NOW })).includes('Sources asking'));
  // The rows go through H3's `useSteadyRows`, so a source card raised or answered never moves a button under the pointer.
  const view = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  assert.match(view, /const steadySources = useSteadyRows\(sources \?\? \[\], cardKey\);/);
  assert.match(view, /\{\.\.\.steadySources\.listProps\}/);
  assert.match(view, /steadySources\.rows\.map\(/);
  assert.ok(!/\bsources\.map\(/.test(view), 'no source row is drawn but through the steady list');
});

// ── Spec 138b P1 (AC-5): what the operator owes besides the cards. ──────────────────────────────────────────────────────────

const OWED = { mission_id: 'm-1', items: [
  { kind: 'decision', id: 'raised:rd_001', label: 'decision: release', at: '2026-12-04T11:00:00Z', age_secs: 3600, count: 1 },
  { kind: 'digest', id: 'digest:2026-12-04', label: 'digest: claim review', at: null, age_secs: null, count: 3 },
  { kind: 'digest', id: 'accept-all-b1', label: 'digest: vetted claims to accept', at: null, age_secs: null, count: 2 },
  { kind: 'provisional', id: 'provisional:dec_a', label: 'provisional decision of a build', at: null, age_secs: 90, count: 1 },
  { kind: 'proposal', id: 'ws:agents/builder/AGENT.md', label: 'proposal: changed', at: null, age_secs: null, count: 1 },
  { kind: 'rule', id: 'm-1/lp_7', label: 'proposed rule (workspace)', at: null, age_secs: 200_000, count: 1 },
  { kind: 'notes', id: 'learn', label: 'staged learn notes', at: null, age_secs: null, count: 4 },
  // Not of the daemon's shape: left out.
  { kind: 'card', id: 'ap_1', label: 'x' }, { kind: 'rule', id: 7, label: 'x' }, { kind: 'rule', id: 'm-1/x', label: 'x', title: 'a body that must not be drawn', summary: 'nor this' },
] };

test('spec 138b AC-5 the owed list draws every kind with its label, id, age and count, and where it is acted on', () => {
  const rows = owedRows(OWED);
  assert.deepEqual(rows.map((r) => [r.kind, r.id, r.age, r.count]), [
    ['decision', 'raised:rd_001', '1h', 1], ['digest', 'digest:2026-12-04', '', 3], ['digest', 'accept-all-b1', '', 2], ['provisional', 'provisional:dec_a', '1m', 1],
    ['proposal', 'ws:agents/builder/AGENT.md', '', 1], ['rule', 'm-1/lp_7', '2d', 1], ['notes', 'learn', '', 4], ['rule', 'm-1/x', '', 1],
  ]);
  // Spec 138b §19.5 (V2) keeps the daemon's code-written effect lines and the notice's kind and role; nothing else.
  assert.ok(rows.every((r) => Object.keys(r).join() === `kind,id,label,age,count,ifAccept,ifDecline,notify${r.kind === 'decision' ? ',mission' : ''}`), 'no other field of a row is kept');
  const html = renderToStaticMarkup(createElement(OwedList, { rows }));
  assert.ok(!html.includes('a body that must not be drawn') && !html.includes('nor this'));
  for (const w of ['decision: release', 'digest: claim review', 'digest: vetted claims to accept', 'proposed rule (workspace)', 'staged learn notes']) assert.ok(html.includes(w), w);
  assert.ok(html.includes("delphi retro show &#x27;m-1/lp_7&#x27;") && html.includes("delphi decisions show &#x27;dec_a&#x27;") && html.includes('delphi learn list'), html);
  assert.equal(owedWhere(rows[0]!).command, null, 'a raised decision is answered in the app (P2), not by a command');
  // The badge and the title count the cards only, whatever is owed.
  assert.equal(badgeFor({ cards: 0, not_checked: 0 }), null);
  assert.equal(titleFor({ cards: 2, not_checked: 0 }), 'Delphi (2)');
  // In the Work view, beside the tasks; with nothing owed, nothing is drawn.
  assert.equal(renderToStaticMarkup(createElement(OwedList, { rows: [] })), '');
  assert.ok(renderToStaticMarkup(createElement(OwedList, { rows: [], note: 'This daemon must be updated' })).includes('This daemon must be updated'));
});

test('spec 138b AC-5 a hostile id never reaches a copyable command', () => {
  const hostile = ['$(rm -rf ~)', 'm-1/lp_1;rm -rf ~', "m-1/lp_1'x", 'm-1/lp_1\nrm -rf ~', 'm-1/`id`', 'm-1/lp 1', '../m-1/lp_1', 'M-1/lp_1', 'm-1/lp_1/x', 'm-1/', '/lp_1', `m-1/${'a'.repeat(65)}`];
  for (const id of hostile) {
    for (const kind of ['rule', 'provisional'] as const) {
      const row: OwedRow = { kind, id: kind === 'provisional' ? `provisional:${id}` : id, label: 'x', age: '', count: 1 };
      const w = owedWhere(row);
      assert.equal(w.command, null, `${kind} ${JSON.stringify(id)}`);
      assert.equal(w.words, UNUSUAL_ID);
    }
  }
  // A proposal's id is never put in a command at all; a decision's or a digest item's neither.
  for (const kind of ['proposal', 'decision', 'digest', 'notes'] as const) {
    const w = owedWhere({ kind, id: '$(rm -rf ~)', label: 'x', age: '', count: 1 });
    assert.ok(!w.command?.includes('rm -rf') && !w.words.includes('rm -rf'), kind);
  }
  // An id that passes is single-quoted, and a quote is closed and escaped (never reached by a checked id).
  assert.equal(owedWhere({ kind: 'rule', id: 'm-1/lp_1.a-b', label: 'x', age: '', count: 1 }).command, "delphi retro show 'm-1/lp_1.a-b'");
  assert.equal(shellQuote("a'b"), "'a'\\''b'");
  const html = renderToStaticMarkup(createElement(OwedList, { rows: owedRows({ items: hostile.map((id) => ({ kind: 'rule', id, label: 'proposed rule', count: 1 })) }) }));
  assert.ok(!html.includes('delphi retro show') && html.includes('(unusual id: copy from `delphi chat`)'), html);
});

// ---- Spec 138b P7 (row 3, AC-4): a reply as it is written ----

const frameOf = (spans: Record<string, string>) => ({ frame_from: 1, frame_to: 1, spans: Object.fromEntries(Object.entries(spans).map(([k, text]) => [k, { text, thinking: '' }])) });
const added = (node: string, taskId: string): Envelope => ({ type: 'dag.node.added', timestamp: '2026-12-08T10:00:00Z', task_id: taskId, payload: { node_id: node, role: 'builder', depth: 0 } });
const drawLive = (s: OState, live: ReadonlyMap<string, LiveEntry>) => renderToStaticMarkup(createElement(Work, { bridge: appBridge(), state: s, cards: [], conn: controlled, now: NOW, send, live }));

test('spec 138b AC-4 delta frames are appended only, under their task, and bounded to the last 20,000 characters with a count', () => {
  const l = new LiveText();
  assert.equal(l.frame(frameOf({ n_1: 'held ' })), false, 'a span not yet known is held, not drawn');
  assert.equal(l.event(added('n_1', 't_1')), true, 'its text moves to its task once the span is known');
  l.frame(frameOf({ n_1: 'one ', n_2: 'other' }));
  l.frame({ spans: { n_1: { text: 'two', thinking: 'never kept' } } });
  l.frame({ spans: { n_1: { thinking: 'only reasoning' } } });
  l.frame({ spans: 'not an object' });
  assert.deepEqual(l.shown().get('t_1'), { text: 'held one two', dropped: 0, ended: false }, 'appended in order; reasoning dropped');
  l.sync(state([task('t_2', 'scout', 'running', NOW)], { nodes: { n_2: { id: 'n_2', role: 'scout', parent: null, depth: 0, task_id: 't_2', state: 'running', started_ms: 1, ended_ms: null, after: [] } } }));
  assert.deepEqual(l.shown().get('t_2'), { text: 'other', dropped: 0, ended: false }, "the state's nodes name a span's task too");
  // Bounded: what is kept is always the newest text, and the count of what came before grows; nothing kept is rewritten.
  let before = l.shown().get('t_1')!.text;
  for (let i = 0; i < 30; i += 1) {
    const add = `${String(i).padStart(2, '0')}:${'x'.repeat(996)}|`;
    l.frame(frameOf({ n_1: add }));
    const now = l.shown().get('t_1')!;
    assert.ok(now.text.length <= LIVE_MAX, 'never more than the bound');
    assert.equal((before + add).slice(-now.text.length), now.text, 'append only: the shown text is the end of everything received');
    before = now.text;
  }
  const t1 = l.shown().get('t_1')!;
  assert.equal(t1.text.length, LIVE_MAX);
  assert.equal(t1.dropped + t1.text.length, 'held one two'.length + 30 * 1000, 'the count says how many characters are not shown');
  assert.ok(t1.text.endsWith(`29:${'x'.repeat(996)}|`));
  // A pair is never split at the cut.
  const pairs = appended(undefined, `${'😀'.repeat(LIVE_MAX / 2)}a`);
  assert.ok(!/^[\uDC00-\uDFFF]/.test(pairs.text) && pairs.text.length <= LIVE_MAX && pairs.dropped === 2, JSON.stringify(pairs.dropped));
  // The marker is drawn over a cut reply.
  const html = drawLive(state([task('t_1', 'builder', 'running', NOW - 1000)]), l.shown());
  assert.ok(html.includes(droppedWords(t1.dropped)) && html.includes('Being written'), html.slice(0, 400));
  assert.equal(droppedWords(1), '1 earlier character not shown');
  assert.equal(droppedWords(12345), '12,345 earlier characters not shown');
});

test('spec 138b AC-4 hostile live text is drawn inert: no markup, no link, hidden characters escaped, nothing to press', () => {
  const l = new LiveText();
  l.event(added('n_1', 't_1'));
  // The hostile fixture arrives split over frames; a mark arrives in a frame of its own, apart from its letter.
  const text = `${HOSTILE}\nz`;
  for (let i = 0; i < text.length; i += 7) l.frame(frameOf({ n_1: text.slice(i, i + 7) }));
  l.frame(frameOf({ n_1: '̶̷̸ end' }));
  const s = state([task('t_1', 'builder', 'running', NOW - 1000)]);
  const html = drawLive(s, l.shown());
  assertInert(html, 'live text');
  assert.ok(!html.includes('̶') && html.includes('\\u{336}'), 'a mark split from its letter over two frames is escaped where it is drawn');
  const live = html.slice(html.indexOf('class="live-reply"'));
  assert.ok(!/<button[\s>]|<a[\s>]/i.test(live.slice(0, live.indexOf('</article>'))), 'the live text holds no button and no link');
  // Its component alone, with every fixture string.
  assertInert(renderToStaticMarkup(createElement(LiveReply, { live: { text: HOSTILE, dropped: 3 } })), 'LiveReply');
  assertInert(renderToStaticMarkup(createElement(LiveReply, { live: { text: HOSTILE, dropped: 0 }, finished: true })), 'LiveReply, finished');
  // The view's source draws it as one text node and calls nothing from it.
  const src = readFileSync(new URL('../src/screens/Work.tsx', import.meta.url), 'utf8');
  const fn = src.slice(src.indexOf('export function LiveReply'), src.indexOf('export function liveOf'));
  assert.ok(fn.includes('{escapeHidden(live.text)}') && !/onClick|bridge|send\(|request\(|Rich|md\(/.test(fn), fn);
});

test('spec 138b AC-4 the frames are replaced by the finished reply, late frames are dropped, and a switch or another mission clears them', () => {
  const l = new LiveText();
  l.event(added('n_1', 't_1'));
  l.frame(frameOf({ n_1: 'draft that will be replaced' }));
  const running = state([task('t_1', 'builder', 'running', NOW - 1000)]);
  l.sync(running);
  assert.match(drawLive(running, l.shown()), /Being written[\s\S]*draft that will be replaced/);
  const done = state([Object.assign(task('t_1', 'builder', 'done', NOW - 1000, NOW), { output: 'The finished reply, whole.' })]);
  assert.equal(l.sync(done), true);
  l.frame(frameOf({ n_1: ' late' }));
  assert.deepEqual(l.shown().get('t_1'), { text: 'draft that will be replaced', dropped: 0, ended: true }, 'a late frame adds nothing');
  const html = drawLive(done, l.shown());
  assert.ok(html.includes('The finished reply, whole.') && html.includes('The finished reply') && !html.includes('draft that will be replaced') && !html.includes('Being written'), html);
  // The finished reply is bounded the same way.
  const long = state([Object.assign(task('t_1', 'builder', 'done', NOW - 1000, NOW), { output: `${'y'.repeat(LIVE_MAX)}tail` })]);
  assert.ok(drawLive(long, l.shown()).includes(droppedWords(4)));
  // A task that ended with no reply shows no stale draft; a task with no live text here shows nothing new.
  const failed = state([task('t_1', 'builder', 'failed', NOW - 1000, NOW)]);
  assert.ok(!drawLive(failed, l.shown()).includes('live-reply'));
  assert.ok(!drawLive(done, new Map()).includes('live-reply'));
  // A Council's task keeps its first round blind, as the console does.
  const council = state([task('t_1', 'council', 'running', NOW - 1000)], { councils: [{ task_id: 't_1' } as unknown as OState['councils'][number]] });
  assert.ok(!drawLive(council, new Map([['t_1', { text: 'seat text', dropped: 0, ended: false }]])).includes('seat text'));
  assert.deepEqual(liveOf({ text: 'x', dropped: 0, ended: false }, true, undefined, false), { live: { text: 'x', dropped: 0, ended: false }, finished: false });
  // Another mission in the state clears everything; so does `clear`, which the frame calls on a workspace switch.
  const m = new LiveText();
  m.sync(state([], { mission_id: 'm-1' }));
  m.event(added('n_1', 't_1'));
  m.frame(frameOf({ n_1: 'of mission one' }));
  assert.equal(m.shown().size, 1);
  assert.equal(m.sync(state([], { mission_id: 'm-2' })), true);
  assert.equal(m.shown().size, 0);
  m.frame(frameOf({ n_1: 'span of the old mission' }));
  assert.equal(m.shown().size, 0, 'a span of the old mission is not known any more');
  m.event(added('n_9', 't_9'));
  m.frame(frameOf({ n_9: 'x' }));
  m.clear();
  assert.equal(m.shown().size, 0);
  // The window drops a frame of another workspace than the one chosen, as it drops its events (App.tsx, `accepts`), clears on a switch,
  // and the frame reaches it through the inert gate unchanged (it is escaped where it is drawn, over everything shown).
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /frame: \(f, from\) => \{ if \(openNow\.current && !openNow\.current\.cardsOnly && accepts\(chosen\.current, from\) && liveText\.current\.frame\(f\)\) gate\.current\.request\(\); \}/);
  assert.match(app, /liveText\.current\.clear\(\); gate\.current\.stop\(\); setLiveShown\(new Map\(\)\);/);
  let got: unknown = null;
  const raw = { subscribe: (lis: Listener) => { lis.frame?.({ spans: { n_1: { text: 'x' } } }, 'abc'); return () => {}; } } as unknown as Bridge;
  inertBridge(raw).subscribe({ event: () => {}, conn: () => {}, resync: () => {}, frame: (f, from) => { got = [f, from]; } });
  assert.deepEqual(got, [{ spans: { n_1: { text: 'x' } } }, 'abc']);
});

test('spec 151 §13 (151-A5) Enter sends, Shift+Enter or Option+Enter adds a line, the @ list and an input method keep their Enter', async () => {
  const { enterAction, ENTER_HINT } = await import('../src/work.ts');
  assert.equal(enterAction({ key: 'Enter' }, true), 'send', 'rule 1: Enter sends when Send is enabled');
  assert.equal(enterAction({ key: 'Enter' }, false), 'none', 'rule 1: Enter with Send disabled neither sends nor adds a line');
  assert.equal(enterAction({ key: 'Enter', shiftKey: true }, true), 'newline', 'rule 2: Shift+Enter adds a line');
  assert.equal(enterAction({ key: 'Enter', altKey: true }, true), 'newline', 'rule 2: Option+Enter adds a line');
  assert.equal(enterAction({ key: 'Enter', defaultPrevented: true }, true), 'pass', 'rule 3: the @ list picked on Enter');
  assert.equal(enterAction({ key: 'Enter', isComposing: true }, true), 'pass', 'rule 4: composition confirms, never sends');
  assert.equal(enterAction({ key: 'Enter', keyCode: 229 }, true), 'pass', 'rule 4: composition (keyCode 229)');
  assert.equal(enterAction({ key: 'a' }, true), 'pass');
  assert.ok(draw(state([])).includes(ENTER_HINT), 'rule 5: the hint shows under the box');
});
