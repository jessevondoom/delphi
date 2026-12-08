import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { Mascot, Plate } from '../src/Badge.tsx';
import { LiveReply, Work } from '../src/screens/Work.tsx';
import { drawGate, STILL_MS, type DrawClock } from '../src/live.ts';
import { BLINK_MAX_MS, BLINK_MIN_MS, BUILT_IN, blinkFrames, blinks, crownOf, mascotRow, nextBlinkDelay } from '../src/avatar.ts';
import { fixtureInfo } from '../src/bridge.ts';

const info = fixtureInfo();

test('a face starts its next blink 9 to 33 seconds on, at a time of its own', () => {
  assert.deepEqual([BLINK_MIN_MS, BLINK_MAX_MS], [9000, 33000]);
  assert.equal(nextBlinkDelay(0), 9000);
  assert.equal(nextBlinkDelay(0.5), 21000);
  assert.equal(nextBlinkDelay(0.999999), 33000);
  // Out of range or not a number never leaves the window.
  for (const r of [-1, 2, Number.NaN, Number.POSITIVE_INFINITY]) assert.ok(nextBlinkDelay(r) >= 9000 && nextBlinkDelay(r) <= 33000, String(r));
  const drawn = new Set(Array.from({ length: 200 }, () => nextBlinkDelay()));
  assert.ok(drawn.size > 150, 'two faces almost never draw the same time');
  assert.ok([...drawn].every((d) => d >= 9000 && d <= 33000));
});

test("a blink is the table's own frames, a one-off face blinks mechanically, and only idle and working faces blink", () => {
  assert.deepEqual(blinkFrames(info, 'scout'), ['-••', '•-•', '••-'], 'the scout closes one eye at a time');
  assert.deepEqual(blinkFrames(info, 'orchestrator'), ['-─-']);
  assert.deepEqual(blinkFrames(info, 'builder', '^‿^'), ['-‿-']);
  for (const role of Object.keys(BUILT_IN.roles)) {
    const frames = blinkFrames(info, role);
    assert.ok(frames.length >= 1 && frames.every((f) => Array.from(f).length === 3), role);
    assert.notEqual(frames[0], BUILT_IN.roles[role]!.badge.idle!.cells, `${role} blink is not its idle face`);
    // Every expression the table defines has a three-cell chip and a seven-cell mascot row.
    for (const activity of Object.keys(BUILT_IN.roles[role]!.badge)) assert.equal(Array.from(mascotRow(info, role, activity)).length, 7, `${role} ${activity}`);
    assert.equal(crownOf(info, role).cells.length, 7, role);
  }
  assert.deepEqual([blinks('idle'), blinks('working'), blinks('waiting_approval'), blinks('thinking_left'), blinks('success')], [true, true, false, false, false]);
  assert.equal(mascotRow(info, 'someone-new', 'idle'), '  •_•  ');
  assert.deepEqual(crownOf(info, 'orchestrator'), { cells: [false, false, true, true, true, false, false], color: '#facc15' });
});

test('a chip shows the expression for what the agent is doing, and the mascot its crown, face and chin', () => {
  const cells = (html: string) => [...html.matchAll(/<i[^>]*>([^<]*)<\/i>/g)].map((m) => m[1]).join('');
  const chip = (activity: string) => cells(renderToStaticMarkup(<Plate info={info} role="architect" light={false} activity={activity} />));
  assert.deepEqual(['idle', 'working', 'waiting_approval', 'success', 'surprise', 'alarm', 'escalated', 'thinking_left'].map(chip), ['•o•', '•─•', 'x?x', '^─^', '●_●', '●_!', 'x_x', '•• ']);
  const m = renderToStaticMarkup(<Mascot info={info} role="builder" light={false} />);
  assert.ok(m.includes('class="mascot-crown"') && m.includes('class="mascot-chin"') && m.includes('--c:#f59e0b'), m);
  assert.equal((m.match(/class="on"/g) ?? []).length, 7, 'the builder wears a full crown');
  assert.equal(cells(m.slice(m.indexOf('mascot-face'))), ' •===• ');
  assert.match(m, /aria-label="builder, idle"/);
});

// Spec 138a AC-9 (L1's part; the card's deadline is A2's): under reduce motion the Work view and the title row show no spinner or
// animation. They have none to begin with: no clock of their own, no animated class, and a reduce-motion rule that stills them.
test('spec 138a AC-9 the Work view and the title row do not move', () => {
  const tasks = { t_1: { id: 't_1', flow: 'builder', prompt: 'x', status: 'running', started_ms: 1, ended_ms: null }, t_2: { id: 't_2', flow: 'scout', prompt: 'y', status: 'running', started_ms: 2, ended_ms: null } };
  const state = { agents: {}, nodes: {}, councils: [], tasks, approvals: { ap_1: { role: 'builder', summary: 's', since_ms: 1, task_id: 't_1' } } };
  const html = renderToStaticMarkup(<Work bridge={null} state={state} cards={[]} conn={{ connected: true, detail: '' }} now={60_000} />);
  assert.ok(!/spin|pulse|blink|bdg|class="[^"]*\bwait\b/.test(html), html);
  assert.ok(!/[⠋⠙⠹⠸⠼⠴⠦⠧⠇⠏◐◓◑◒]/.test(html), 'no spinner glyph');
  for (const file of ['../src/screens/Work.tsx', '../src/work.ts']) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8');
    assert.ok(!/setInterval|setTimeout|requestAnimationFrame|animation|transition/.test(src), `${file} keeps no clock and animates nothing`);
  }
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  assert.match(css, /@media \(prefers-reduced-motion: reduce\) \{ \.work-row, \.work-row \*, \.needs \{ animation: none !important; transition: none !important; \} \}/);
  assert.ok(!/\.needs[^{]*\{[^}]*animation/.test(css.replace(/@media \(prefers-reduced-motion[^\n]*/g, '')), 'the title row count is never animated');
});

// Spec 138b AC-4: the reply as it is written is drawn at most once per animation frame, and under reduce motion at most once every
// 100 ms, through the timer, never the animation frame; requests in between fold into the waiting draw. It has no caret and nothing
// in it moves.
test('spec 138b AC-4 live text is drawn at most once per frame, and once per 100 ms under reduce motion, with no caret', () => {
  let t = 0;
  const frames: (() => void)[] = [];
  const timers: { at: number; cb: () => void }[] = [];
  const clock: DrawClock = { frame: (cb) => { frames.push(cb); }, later: (cb, ms) => { timers.push({ at: t + ms, cb }); }, now: () => t };
  const run = (until: number) => { t = until; for (const x of timers.splice(0).sort((a, b) => a.at - b.at)) { if (x.at <= until) x.cb(); else timers.push(x); } };
  let draws = 0;
  let still = false;
  const gate = drawGate(() => { draws += 1; }, () => still, clock);
  // Moving: a burst of frames between two animation frames is one draw.
  for (let i = 0; i < 50; i += 1) gate.request();
  assert.equal(frames.length, 1, 'one animation frame asked for the burst');
  assert.equal(timers.length, 0);
  frames.shift()!();
  assert.equal(draws, 1);
  gate.request();
  frames.shift()!();
  assert.equal(draws, 2, 'the next frame draws again');
  // Still: never an animation frame; a draw at most every 100 ms, however many frames arrive.
  still = true;
  const at: number[] = [];
  const stillGate = drawGate(() => { at.push(t); }, () => still, clock);
  for (let ms = 0; ms <= 1000; ms += 5) { run(ms); stillGate.request(); }
  run(1200);
  assert.equal(frames.length, 0, 'no animation frame under reduce motion');
  assert.ok(at.length >= 9 && at.length <= 11, `${at.length} draws in a second`);
  for (let i = 1; i < at.length; i += 1) assert.ok(at[i]! - at[i - 1]! >= STILL_MS, `draws ${at[i - 1]} and ${at[i]} are under 100 ms apart`);
  // A stopped gate draws nothing it was asked for before (a workspace switch).
  stillGate.request();
  stillGate.stop();
  const n = at.length;
  run(2000);
  assert.equal(at.length, n);
  // Nothing in the live text moves: no caret, no animated class, no clock in the view or in `work.ts`; the gate's clock is the frame's.
  const html = renderToStaticMarkup(<LiveReply live={{ text: 'partial reply', dropped: 0 }} />);
  assert.ok(!/caret|cursor|blink|spin|pulse|▍|▌|█|▋/.test(html), html);
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const rules = css.split('}').filter((r) => /live-(reply|text)/.test(r.split('{')[0] ?? ''));
  assert.ok(rules.length >= 2 && rules.every((r) => !/animation|transition|caret/.test(r)), rules.join('}'));
  const live = readFileSync(new URL('../src/live.ts', import.meta.url), 'utf8');
  assert.ok(!/setInterval|setTimeout|requestAnimationFrame|Date\.now/.test(live), 'live.ts keeps no clock of its own: the frame gives it one');
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /drawGate\(\(\) => setLiveShown\(liveText\.current\.shown\(\)\), \(\) => still\.current,/);
  assert.match(app, /still\.current = stillMotion\(info\?\.reduce_motion \|\| workspaceStill,/);
});
