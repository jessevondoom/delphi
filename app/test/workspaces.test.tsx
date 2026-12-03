import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../src/App.tsx';
import { fixtureBridge } from '../src/bridge.ts';
import { Workspaces } from '../src/screens/Workspaces.tsx';
import type { Conn } from '../src/types.ts';
import { ANSWER_IN_CONSOLE, accepts, dotClass, footerWords, rows, startedFromShown, type WorkspaceEntry, type WorkspaceList } from '../src/workspaces.ts';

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
  // Nothing in the list's source, or the bridges', starts anything.
  for (const file of ['../src/screens/Workspaces.tsx', '../src/workspaces.ts', '../src/bridge-app.ts']) {
    const src = readFileSync(new URL(file, import.meta.url), 'utf8').replace(/\/\/.*$/gm, '').replace(/\/\*[\s\S]*?\*\//g, '');
    assert.ok(!/\b(start_daemon|spawn|startDaemon|exec|launch)\b/.test(src), file);
  }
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
