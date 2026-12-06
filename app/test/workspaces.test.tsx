import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../src/App.tsx';
import { fixtureBridge } from '../src/bridge.ts';
import { StopElsewhereView, Workspaces } from '../src/screens/Workspaces.tsx';
import type { Conn } from '../src/types.ts';
import { ANSWER_IN_CONSOLE, accepts, dotClass, footerWords, rows, startedFromShown, stopElsewhereConfirm, type WorkspaceEntry, type WorkspaceList } from '../src/workspaces.ts';

const H = '/Users/me/.delphi';
const ws = (name: string, state: string, extra: Partial<WorkspaceEntry> = {}): WorkspaceEntry => {
  const running = !['not running', 'stopped'].includes(state);
  return { hash: `h-${name}-${state}`, name, state, path: `${H}/workspaces/${name}`, version: running ? '0.6.8' : null, needs_you: running ? 0 : null, started_from: running ? 'launchd' : null, pid: running ? 41 : null, selector: `--workspace ${name}`, command: `delphi --workspace ${name}`, ...extra };
};
const of = (workspaces: WorkspaceEntry[], not_shown = 0): WorkspaceList => ({ home: H, workspaces, not_shown, overflow: not_shown ? `${not_shown} more not shown: the list stops at its limit. \`delphi workspaces\` reads up to 1,024.` : null });
const draw = (l: WorkspaceList, conn: Conn | null = null, current: string | null = null) => renderToStaticMarkup(<Workspaces list={l} current={current} conn={conn} onChoose={() => {}} />);
const buttons = (html: string) => [...html.matchAll(/<button[^>]*>([\s\S]*?)<\/button>/g)].map((m) => m[1]!.replace(/<[^>]*>/g, ' ').replace(/\s+/g, ' ').trim());

test('specs 136 AC-13: needs you sorts first and offers no answer; a running row is one button that attaches', () => {
  const l = of([ws('calm', 'idle'), ws('notes', 'not running'), ws('busy', 'working'), ws('research', 'needs you', { needs_you: 1 }), ws('far', 'not checked')]);
  assert.deepEqual(rows(l, null).map((r) => r.state), ['needs you', 'not checked', 'working', 'idle', 'not running']);
  const html = draw(l);
  assert.ok(html.indexOf('research') < html.indexOf('busy'));
  assert.ok(html.includes(ANSWER_IN_CONSOLE) && html.includes('1 waiting on you'));
  const b = buttons(html);
  assert.equal(b.filter((x) => x !== 'Copy command').length, 4, 'one button for each running workspace');
  assert.ok(!b.some((x) => /approve|deny|allow|reject|yes\b/i.test(x.replace(ANSWER_IN_CONSOLE, ''))), b.join('|'));
});

test('specs 136 AC-13: a not running row offers its command with a copy button and nothing that starts a process', () => {
  const html = draw(of([ws('notes', 'not running'), ws("it's $x", 'not running', { selector: null, command: null, path: '/elsewhere/x' })]));
  assert.deepEqual(buttons(html), ['Copy command'], 'the only button copies');
  assert.ok(html.includes('delphi --workspace notes') && html.includes('To start it, run this in a terminal:'));
  // a workspace outside the home gets no command, only its path
  assert.ok(html.includes('Start it in a terminal.') && html.includes('/elsewhere/x'));
  // a running row offers no start command
  assert.equal(rows(of([ws('calm', 'idle')]), null)[0]!.command, null);
  // Spec 138a §2.6 amends this: the window's one start is Start, through the bridge's `start_workspace` with a hash; nothing else in
  // the list's source, or the bridges', starts anything.
  for (const file of ['../src/screens/Workspaces.tsx', '../src/workspaces.ts', '../src/bridge-app.ts']) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\/.*$/gm, '').replace(/\/\*[\s\S]*?\*\//g, '');
    assert.ok(!/\b(start_daemon|spawn|startDaemon|exec|launch)\b/.test(src), file);
  }
  const app = readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8');
  assert.deepEqual([...app.matchAll(/invoke<[^>]*>\('(start_[a-z_]+)'/g)].map((m) => m[1]), ['start_workspace']);
  assert.match(app, /startWorkspace: \(hash\) => invoke<string>\('start_workspace', \{ hash \}\)/, 'Start sends the row\'s hash and nothing else');
});

/** A bridge with Start, for drawing; nothing is called while drawing. */
const appLike = async () => ({ ...(await fixtureBridge()), kind: 'app' as const, startWorkspace: async () => '' });
const drawWith = (l: WorkspaceList, bridge: Awaited<ReturnType<typeof appLike>>, conn: Conn | null = null, current: string | null = null) =>
  renderToStaticMarkup(<Workspaces list={l} current={current} conn={conn} onChoose={() => {}} bridge={bridge} />);

test('spec 138a AC-13: Start shows on every paired workspace with no running daemon, whatever the grants, and nowhere else', async () => {
  const b = await appLike();
  const l = { ...of([ws('notes', 'not running'), ws('old', 'stopped'), ws('calm', 'idle'), ws('busy', 'working'), ws('far', 'not running', { selector: null, command: null, path: '/elsewhere/far' }), ws('cut', 'not checked', { pid: null })]), paired_key: true };
  for (const conn of [null, { connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read'] }, { connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read', 'request', 'answer', 'control'] }, { connected: true, detail: '' }] as (Conn | null)[]) {
    const html = drawWith(l, b, conn);
    assert.equal(buttons(html).filter((x) => x === 'Start').length, 2, `one Start on each of notes and old (${JSON.stringify(conn)})`);
  }
  assert.deepEqual(rows(l, null).filter((r) => r.startable).map((r) => r.name), ['old', 'notes'], 'not a running one, not one outside the home, not one not checked');
  // A home this app holds no paired key for keeps the copy button only.
  const unpaired = drawWith({ ...l, paired_key: false }, b);
  assert.ok(!buttons(unpaired).includes('Start') && buttons(unpaired).includes('Copy command'));
  assert.ok(!buttons(drawWith(of([ws('notes', 'not running')]), b)).includes('Start'), 'an older bridge that says nothing of a key shows none');
  // A browser (the fixture) has no Start, whatever the list says.
  assert.ok(!buttons(draw(l)).includes('Start'));
  // The command to copy stays beside Start.
  assert.ok(drawWith(l, b).includes('delphi --workspace notes'));
});

test('spec 138a AC-7: Stop workspace is on the attached workspace only, for a key holding control, and never confirms', async () => {
  const b = await appLike();
  const l = of([ws('calm', 'idle'), ws('busy', 'working'), ws('notes', 'not running')]);
  const control: Conn = { connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read', 'control'] };
  const stops = (html: string) => buttons(html).filter((x) => x === 'Stop workspace').length;
  assert.equal(stops(drawWith(l, b, control, 'h-calm-idle')), 1);
  assert.equal(stops(drawWith(l, b, control, null)), 0, 'not on a workspace the window is not attached to');
  assert.equal(stops(drawWith(l, b, { ...control, grants: ['read', 'request'] }, 'h-calm-idle')), 0, 'not without control');
  assert.equal(stops(drawWith(l, b, { connected: true, detail: '' }, 'h-calm-idle')), 0, 'not read-only');
  // One click sends `daemon.stop` with nothing in it: no confirmation, no dialog (OD-7).
  const src = readFileSync(new URL('../src/screens/Start.tsx', import.meta.url), 'utf8');
  const stop = src.slice(src.indexOf('export function StopWorkspaceButton'), src.indexOf('/** What a card says about'));
  assert.match(stop, /bridge\.request\('daemon\.stop', \{\}\)/);
  assert.ok(!/confirm|dialog|prompt\(/i.test(stop.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '')), stop);
  // And Start names nothing but the row's hash; its failure is shown as text.
  const start = src.slice(src.indexOf('export function StartButton'), src.indexOf('export function StopWorkspaceButton'));
  assert.match(start, /start\(hash\)/);
  assert.ok(!/dangerouslySetInnerHTML/.test(src));
});

test('spec 138b AC-19: Stop shows on every running row the window is not attached to, for a key holding control, and confirms once with the count only when tasks run', async () => {
  const sent: string[] = [];
  const b = { ...(await appLike()), stopElsewhere: async (hash: string) => { sent.push(hash); return {}; } };
  const l = of([ws('calm', 'idle', { running: 0 }), ws('busy', 'working', { running: 3 }), ws('far', 'not checked', { needs_you: null }), ws('notes', 'not running'), ws('cut', 'not checked', { pid: null })]);
  const control: Conn = { connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read', 'control'] };
  const stops = (html: string) => buttons(html).filter((x) => x === 'Stop').length;
  // Attached to calm: Stop on busy and far (running, not attached); calm keeps its Stop workspace; none on a row with no daemon.
  const html = drawWith(l, b, control, 'h-calm-idle');
  assert.equal(stops(html), 2);
  assert.equal(buttons(html).filter((x) => x === 'Stop workspace').length, 1);
  assert.equal(stops(drawWith(l, b, control, null)), 3, 'attached to none of them: every running row');
  assert.equal(stops(drawWith(l, b, { ...control, grants: ['read', 'request', 'answer'] }, 'h-calm-idle')), 0, 'not without control');
  assert.equal(stops(drawWith(l, b, { connected: true, detail: '' }, 'h-calm-idle')), 0, 'not read-only');
  assert.equal(stops(drawWith(l, b, { ...control, connected: false }, null)), 0, 'not while detached');
  assert.equal(stops(drawWith(l, await appLike(), control, null)), 0, 'not from a bridge without it');
  assert.equal(stops(draw(l, control, null)), 0, 'not in a browser');

  // The count comes from the summary of a running row only, and only a whole, non-negative number.
  assert.deepEqual(rows(l, null).map((r) => [r.name, r.running]), [['cut', null], ['far', null], ['busy', 3], ['calm', 0], ['notes', null]]);
  assert.equal(rows(of([ws('x', 'working', { running: -1 })]), null)[0]!.running, null);
  assert.equal(rows(of([ws('x', 'working', { running: 1.5 })]), null)[0]!.running, null);
  // One confirmation naming the count when tasks run; none when none runs or the summary was not read (OD-5).
  assert.equal(stopElsewhereConfirm(1), 'Stop it and its 1 running task');
  assert.equal(stopElsewhereConfirm(3), 'Stop it and its 3 running tasks');
  for (const n of [0, null]) assert.equal(stopElsewhereConfirm(n), null);
  const view = (confirming: boolean) => renderToStaticMarkup(<StopElsewhereView ask={stopElsewhereConfirm(3)} s={{ confirming, busy: false, said: '' }} onStop={() => {}} onAsk={() => {}} onKeep={() => {}} />);
  assert.deepEqual(buttons(view(false)), ['Stop']);
  assert.deepEqual(buttons(view(true)), ['Stop it and its 3 running tasks', 'Keep it running']);

  // The view's source: the first click asks only when there is a count; the stop sends the row's hash to the bridge and nothing else,
  // and the list never names a daemon method.
  const src = readFileSync(new URL('../src/screens/Workspaces.tsx', import.meta.url), 'utf8');
  assert.match(src, /onClick=\{ask \? onAsk : onStop\}/);
  assert.match(src, /stopElsewhere\(hash\)\.then\(/);
  assert.ok(!/daemon\.stop|app\.daemon_stop|bridge\.request\(/.test(src.replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '')));
  assert.match(readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8'), /stopElsewhere: \(hash\) => invoke<unknown>\('stop_elsewhere', \{ hash \}\)/);
  assert.deepEqual(sent, [], 'drawing sends nothing');
});

test('specs 136 AC-13: a shared name shows the path, a unique one does not', () => {
  const r = rows(of([ws('delphi', 'idle'), ws('delphi', 'working', { hash: 'other', path: '/Users/me/work/delphi', selector: null }), ws('solo', 'idle')]), null);
  assert.deepEqual(r.map((x) => [x.name, x.path]), [['delphi', '~/work/delphi'], ['delphi', '~/.delphi/workspaces/delphi'], ['solo', null]]);
});

test('specs 136 AC-13: the name in the title row is a button with one workspace, and the dot says paired, read-only or waiting', () => {
  const html = renderToStaticMarkup(<App />);
  const where = html.slice(html.indexOf('class="where"'));
  assert.match(where, /^class="where"><button type="button" class="where-btn" aria-haspopup="dialog"/);
  assert.equal(dotClass({ connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read'] }), 'dot on');
  assert.equal(dotClass({ connected: true, detail: '' }), 'dot hollow');
  assert.equal(dotClass({ connected: false, detail: 'trying again' }), 'dot wait');
  // The key's name is in the list's footer.
  assert.equal(footerWords({ connected: true, detail: '', paired: 'app-7f3k2q', grants: ['read', 'request', 'Bad grant'] }), 'paired as app-7f3k2q · read, request');
  assert.ok(draw(of([ws('a', 'idle')]), { connected: true, detail: '', paired: 'app-7f3k2q', grants: [] }).includes('paired as app-7f3k2q · no grants'));
  assert.equal(footerWords({ connected: false, detail: '' }), null);
});

test('specs 136 AC-10 (c): a row shows started_from only from the closed list', () => {
  for (const [raw, shown] of [['launchd', 'launchd'], ['systemd', 'systemd'], ['setsid', 'setsid'], ['direct-authorized', 'direct-authorized'], ['cron', 'unknown'], ['launchd\u001b[2J', 'unknown'], ['x'.repeat(70), 'unknown'], ['unknown', 'unknown']] as const) {
    assert.equal(startedFromShown(raw), shown, raw);
    const html = draw(of([ws('a', 'idle', { started_from: raw })]));
    assert.ok(html.includes(`started by ${shown}`) && !html.includes('\u001b'), raw);
  }
  assert.ok(!draw(of([ws('a', 'not running')])).includes('started by'), 'a workspace with no daemon says nothing of how it started');
});

test('specs 136 AC-17: a daemon that was not checked says so, never idle, and the overflow line names delphi workspaces', () => {
  const html = draw(of([ws('a', 'not checked', { needs_you: null }), ws('b', 'not checked', { pid: null, version: null, needs_you: null, started_from: null })], 6));
  assert.ok(!html.includes('>idle<'));
  assert.equal((html.match(/not checked: it may have something waiting/g) ?? []).length, 2);
  assert.ok(html.includes('6 more not shown') && html.includes('`delphi workspaces` reads up to 1,024.'));
  // a folder past the run folder's limit has no pid: it is shown, and is not a button
  assert.deepEqual(rows(of([ws('b', 'not checked', { pid: null })]), null).map((r) => r.attachable), [false]);
});

test('specs 136 AC-17 (b): after a switch from A to B, a late batch from A is dropped', () => {
  assert.equal(accepts(null, 'aaaaaaaaaaaa'), true, 'before any choice, the bridge chose');
  assert.equal(accepts('bbbbbbbbbbbb', 'aaaaaaaaaaaa'), false, 'from A while B is chosen');
  assert.equal(accepts('bbbbbbbbbbbb', 'bbbbbbbbbbbb'), true);
  assert.equal(accepts('bbbbbbbbbbbb', undefined), true, 'an untagged batch (a fixture) is kept');
  const app = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(app, /event: \(e, from\) => \{ if \(!accepts\(chosen\.current, from\)\) return;/);
  assert.match(readFileSync(new URL('../src/bridge-app.ts', import.meta.url), 'utf8'), /l\.event\(e, m\.payload\.daemon\)/);
});

test('specs 136 AC-11: nothing in the title row or the list moves, and the reduce-motion rule covers them', () => {
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const from = css.indexOf("/* The title row's dot and the list of workspaces");
  const block = css.slice(from, css.indexOf('@media print', from));
  assert.ok(from > 0 && !/@keyframes|animation\s*:|transition\s*:/.test(block.replace(/@media \(prefers-reduced-motion: reduce\)[^\n]*/g, '')));
  assert.match(block, /@media \(prefers-reduced-motion: reduce\) \{[^}]*\.where-btn \*, \.ws-list \*[^}]*animation: none !important; transition: none !important/);
  for (const sel of ['.where-btn', '.dot', '.ws-', '.daemon']) {
    for (const rule of css.split('\n').filter((l) => l.startsWith(sel) || l.includes(` ${sel}`))) assert.ok(!/animation\s*:|transition\s*:/.test(rule.replace(/@media \(prefers-reduced-motion[^\n]*/, '')), rule);
  }
  const html = draw(of([ws('a', 'needs you', { needs_you: 2 }), ws('b', 'working'), ws('c', 'not running')]), { connected: true, detail: '' }) + renderToStaticMarkup(<App />);
  assert.ok(!/style="[^"]*(animation|transition)/.test(html) && !/class="[^"]*(spin|pulse|blink)/.test(html));
});

test('the sample bridge serves the workspace list for a browser', async () => {
  const l = await (await fixtureBridge()).workspaces(true);
  assert.equal(l.workspaces.length, 1);
  assert.equal(l.workspaces[0]!.state, 'needs you');
});

test('spec 138a AC-13: the inert bridge passes the list\'s paired_key and Start through', async () => {
  const { inertBridge } = await import('../src/bridge.ts');
  const base = await fixtureBridge();
  const list = { ...of([ws('notes', 'not running')]), paired_key: true };
  const b = inertBridge({ ...base, workspaces: async () => list, startWorkspace: async (h: string) => `started ${h}` });
  const got = await b.workspaces(true);
  assert.equal(got.paired_key, true);
  assert.equal(got.workspaces[0]!.hash, 'h-notes-not running');
  assert.equal(await b.startWorkspace!('h-notes-not running'), 'started h-notes-not running');
});
