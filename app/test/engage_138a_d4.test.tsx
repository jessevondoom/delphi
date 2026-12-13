// Spec 138a §13.4 (slice D4; AC-20 the app's half, AC-9): "Delivered" on `turn.accepted`; on `turn.routed` a random 300-1,800 ms wait,
// then a working bubble under the target's badge ("<name> is working"); at 30 s the bubble is completed with one line built only from
// the task's step events (inert text), a new working bubble opens, the line is rebuilt every 30 s and adds "see Work view" after five
// minutes; the answer replaces the dots; an approval card shows at once whatever delay is pending; under reduce motion there is no delay
// and the dots are a static "•••".
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { answeredAt, deliveredTasks, engagement, progressLine, routedTurns } from '../src/engage.ts';
import { DOTS, ENGAGE_MAX_MS, ENGAGE_MIN_MS, engageDelay, nextRedraw, PROGRESS_EVERY_MS, SEE_WORK_AFTER_MS, workingLabel } from '../src/motion.ts';
import { Activity, EngageBubble } from '../src/screens/Activity.tsx';
import type { Envelope, OState } from '../src/types.ts';
import { nameOf } from '../src/avatar.ts';
import { assertInert, HOSTILE } from './hostile.ts';

const T0 = Date.parse('2026-12-13T10:00:00Z');
const at = (ms: number) => new Date(T0 + ms).toISOString();
const ev = (type: string, ms: number, payload: Record<string, unknown>, task = 't_1'): Envelope => ({ type, timestamp: at(ms), task_id: task, mission_id: 'm-1', payload });
const created = ev('task.created', 0, { prompt: 'look at the tides', target: 'scout' });
const accepted = ev('turn.accepted', 5, { mission: 'm-1', task_id: 't_1', turn_id: 'a'.repeat(32), seq: 1, by: 'app:app-0a1b2c' });
const routed = ev('turn.routed', 10, { mission: 'm-1', task_id: 't_1', role: 'scout', how: 'mention' });
const tool = (ms: number, args: unknown) => ev('agent.block.complete', ms, { block: { type: 'tool_call', name: 'read_file', arguments: args } });
const state = (status = 'running'): OState => ({ mission_id: 'm-1', agents: {}, nodes: {}, councils: [], tasks: { t_1: { id: 't_1', flow: 'scout', prompt: 'look at the tides', status, started_ms: T0 } } });
const DELAY = 900;
const delay = () => DELAY;

test('spec 138a AC-20 Delivered on turn.accepted; after a 300-1,800 ms delay a working bubble under the target, "<name> is working"', () => {
  assert.deepEqual([...deliveredTasks([created])], [], 'not before turn.accepted');
  assert.deepEqual([...deliveredTasks([created, accepted])], ['t_1']);
  assert.deepEqual(routedTurns([routed, ev('turn.routed', 11, { task_id: 't_2', role: '<b>x</b>' }, 't_2')]), [{ task: 't_1', role: 'scout', routedAt: T0 + 10 }], 'a role of another shape is left out');
  // The delay is random within 300-1,800 ms, the same bounds whatever the generator says.
  for (const r of [0, 0.5, 0.999999, -3, 7, NaN]) { const d = engageDelay(false, () => r); assert.ok(d >= ENGAGE_MIN_MS && d <= ENGAGE_MAX_MS, `${r}: ${d}`); }
  assert.equal(engageDelay(false, () => 0), 300);
  assert.equal(engageDelay(false, () => 0.999999), 1800);
  // Before the delay ends nothing is drawn; then the dots, under the target's role.
  const events = [created, accepted, routed];
  assert.deepEqual(engagement(events, state(), T0 + 10 + DELAY - 1, delay), []);
  const open = engagement(events, state(), T0 + 10 + DELAY, delay);
  assert.deepEqual(open.map((i) => [i.kind, i.role]), [['dots', 'scout']]);
  // Drawn: the operator's bubble says Delivered, and the working bubble carries the label and the dots.
  const info = fixtureInfo();
  const html = renderToStaticMarkup(createElement(EngageBubble, { item: open[0]!, info, light: false, still: false }));
  assert.ok(html.includes(`aria-label="${workingLabel(nameOf(info, 'scout'))}"`) && workingLabel('Hermes') === 'Hermes is working', html);
  assert.ok(html.includes('class="wdots moving"') && (html.match(/<span>•<\/span>/g) ?? []).length === 3, html);
  assert.ok(!/typing/i.test(html));
});

test('spec 138a AC-20 at 30 s a line from step events only, then new dots; rebuilt every 30 s; "see Work view" after 5 min; the answer replaces the dots', () => {
  const steps = [created, accepted, routed, tool(2_000, { path: 'specs/138a-the-app.md' }), tool(4_000, JSON.stringify({ file_path: '/x/app/src/screens/Work.tsx' })), tool(40_000, { path: 'app/src/motion.ts' }), ev('change.recorded', 41_000, { summary: 'agent prose that must never show', files: ['a.ts'] }), ev('task.output.delta', 5_000, { text: 'agent prose that must never show' })];
  const at30 = engagement(steps, state(), T0 + 10 + PROGRESS_EVERY_MS, delay);
  assert.deepEqual(at30.map((i) => i.kind), ['progress', 'dots'], 'the bubble is completed and a second one opens at once');
  assert.equal(at30[0]!.text, 'Working on 138a-the-app.md and Work.tsx; 2 tool calls so far');
  // Between marks the line stays as it was; at the next mark it is rebuilt in place (same key).
  const at59 = engagement(steps, state(), T0 + 10 + 59_000, delay);
  assert.equal(at59[0]!.text, at30[0]!.text);
  const at60 = engagement(steps, state(), T0 + 10 + 60_000, delay);
  assert.equal(at60[0]!.key, at30[0]!.key);
  assert.equal(at60[0]!.text, 'Working on Work.tsx and motion.ts; 3 tool calls so far; 1 change recorded');
  assert.ok(!at60[0]!.text.includes('prose'), 'never agent-written text');
  // Past five minutes it adds "see Work view".
  const late = engagement(steps, state(), T0 + 10 + SEE_WORK_AFTER_MS, delay);
  assert.ok(late[0]!.text.endsWith('; see Work view'), late[0]!.text);
  // The answer takes the dots away; the line already shown stays as of its last mark before the answer.
  const answered = [...steps, ev('task.output', 75_000, { text: 'The tide tables are in.' })];
  assert.equal(answeredAt(answered, state(), 't_1'), T0 + 75_000);
  const after = engagement(answered, state('done'), T0 + 10 + 400_000, delay);
  assert.deepEqual(after.map((i) => [i.kind, i.text]), [['progress', at60[0]!.text]]);
  // An answer within 30 s: no line at all; a task the state says ended has no dots either.
  assert.deepEqual(engagement([created, routed, ev('task.output', 3_000, { text: 'done' })], state(), T0 + 10 + 60_000, delay), []);
  assert.deepEqual(engagement([created, routed], state('failed'), T0 + 10 + 60_000, delay).filter((i) => i.kind === 'dots'), []);
  // The clock is moved by one timer for the next change: the delay's end, then each 30-second mark.
  assert.equal(nextRedraw(T0 + 10, [{ routedAt: T0 + 10, delay: DELAY }]), T0 + 10 + DELAY);
  assert.equal(nextRedraw(T0 + 10 + DELAY, [{ routedAt: T0 + 10, delay: DELAY }]), T0 + 10 + PROGRESS_EVERY_MS);
  assert.equal(nextRedraw(T0 + 10 + 45_000, [{ routedAt: T0 + 10, delay: DELAY }]), T0 + 10 + 60_000);
  assert.equal(nextRedraw(T0, []), null);
});

test('spec 138a AC-20 the 30-second line passes the AC-5 inert-text fixtures: hostile step events never reach it', () => {
  const hostile = [created, routed,
    tool(1_000, { path: HOSTILE, file_path: `x/${HOSTILE}` }), tool(2_000, `{"path": ${JSON.stringify(`a/${HOSTILE}.ts`)}}`), tool(3_000, '{not json'),
    ev('agent.block.complete', 4_000, { block: { type: 'tool_call', name: HOSTILE, arguments: { path: 'ok.rs' } } }),
    ev('change.recorded', 5_000, { summary: HOSTILE, files: [HOSTILE] })];
  const line = progressLine(hostile, 't_1', T0 + 40_000, 40_000);
  assert.equal(line, 'Working on ok.rs; 4 tool calls so far; 1 change recorded', 'counts and plain file names only');
  const item = engagement(hostile, state(), T0 + 10 + PROGRESS_EVERY_MS, delay)[0]!;
  const html = renderToStaticMarkup(createElement(EngageBubble, { item: { ...item, text: `${item.text}\n${HOSTILE}` }, info: fixtureInfo(), light: false, still: false }));
  assertInert(html, 'the progress line, even were it handed the fixture');
  // Drawn as one text node, never through the Markdown renderer.
  const src = readFileSync(new URL('../src/screens/Activity.tsx', import.meta.url), 'utf8');
  const fn = src.slice(src.indexOf('export function EngageBubble'), src.indexOf('function useEngagement'));
  assert.ok(fn.includes('{escapeHidden(item.text)}') && !/Rich|Said|onClick|send\(|bridge/.test(fn), fn);
});

test('spec 138a AC-20 an approval card shows at once while the working bubble delay is pending', (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: T0 + 10 + 100 });
  const card = ev('approval.requested', 50, { approval_id: 'ap_1', summary: 'Run cargo test', role: 'scout' });
  const s: OState = { ...state(), approvals: { ap_1: { role: 'scout', summary: 'Run cargo test', since_ms: T0 + 50, task_id: 't_1' } } };
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info: fixtureInfo(), state: s, events: [created, accepted, routed, card], light: false, openCard: () => {} }));
  assert.ok(html.includes('Run cargo test') && html.includes('Open the card'), 'the card is drawn');
  assert.ok(!html.includes('is working'), 'while the working bubble still waits on its delay');
  assert.ok(html.includes('class="delivered time">Delivered<'), 'and the operator bubble says Delivered');
  t.mock.timers.reset();
});

test('spec 138a AC-9 under reduce motion there is no delay and no animation: a static "•••"', (t) => {
  assert.equal(engageDelay(true, () => 0.5), 0);
  t.mock.timers.enable({ apis: ['Date'], now: T0 + 10 });
  const html = renderToStaticMarkup(createElement(Activity, { bridge: null, info: fixtureInfo(), state: state(), events: [created, accepted, routed], light: false, still: true }));
  t.mock.timers.reset();
  assert.ok(html.includes(`class="wdots" role="status" aria-label="${workingLabel(nameOf(fixtureInfo(), 'scout'))}">${DOTS}</span>`), 'at once, still');
  assert.ok(!html.includes('wdots moving'));
  // The pulse is CSS alone, and every reduce-motion source stills it: the root's `still` class and the system's media query.
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  assert.match(css, /\.app\.still, \.app\.still \*[^{]*\{ animation: none !important; transition: none !important; \}/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\) \{ \.wdots, \.wdots \* \{ animation: none !important;/);
  // Every timer of the engagement comes from the motion module: the Activity view sets no interval and keeps no clock of its own.
  const src = readFileSync(new URL('../src/screens/Activity.tsx', import.meta.url), 'utf8');
  assert.ok(!/setInterval|requestAnimationFrame/.test(src) && (src.match(/setTimeout\(/g) ?? []).length === 1 && src.includes('nextRedraw(now, pending)'), 'one timer, set for the next change');
});
