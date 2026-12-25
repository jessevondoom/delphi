// Spec 151 §14.6 and §17.1 (slice S13): the list of projects, picking one, and what a pick must never do: draw or send for the project left
// behind. The whole window is mounted over a bridge whose answers come when the test lets them (AC-A6-4 to AC-A6-7, AC-A6-14, AC-A6-16).
// The menu's measured sizes, and what covers what, are `dev/visual-check.mjs`'s.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import React, { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureBridge, fixtureInfo, fixtureProjects, type Bridge } from '../src/bridge.ts';
import { ranOf } from '../src/connect.ts';
import { watchedRuns, type Ended } from '../src/ended.ts';
import { guarded, heldTo } from '../src/guard.ts';
import { accepts, dotClass, landing, lastLine, lineDot, lineName, namedCards, refusedWords, shortcutNumber, shortcuts, shortcutTarget, type Line, type ProjectList } from '../src/projects.ts';
import { ProjectLines } from '../src/screens/Projects.tsx';
import { all, byText, click, dispatch, find, html, installDom, pointerInto } from './mount-dom.ts';

const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
const line = (key: string, name: string, extra: Partial<Line> = {}): Line => ({ key, hash: key.split('/')[0]!, project: key.split('/')[1] || null, kind: 'project', name, under: null, waiting: 0, status: null, reason: null, running: true, ...extra });
const listOf = (lines: Line[], extra: Partial<ProjectList> = {}): ProjectList => ({ lines, more: 0, last: null, held: true, current: null, ...extra });
const draw = (l: ProjectList | null, open: string | null = null) => renderToStaticMarkup(<ProjectLines list={l} open={open} connected mac onPick={() => {}} />);

test('spec 151 AC-A6-4 one line for each project: its dot, name, what tells it apart, what waits, its status and its shortcut, and nothing else', () => {
  const lines = fixtureProjects('odd');
  const drawn = draw(listOf(lines), lines[0]!.key);
  assert.equal((drawn.match(/<button/g) ?? []).length, lines.length, 'a line is one button');
  assert.equal((drawn.match(/aria-current="true"/g) ?? []).length, 1);
  assert.match(drawn, /<span class="ws-name">site<\/span><span class="ws-under">\(clients\)<\/span>/);
  assert.match(drawn, /title="site \(clients\)"/, 'the whole text is in the hint, whatever is shortened (151 §18.3 item 1)');
  assert.match(drawn, /aria-label="128 waiting on you">128</);
  for (const s of ['stopped unexpectedly', 'on hold', 'folder not found', 'not paired', 'can&#x27;t be read']) assert.ok(drawn.includes(`<span class="ws-status">${s}</span>`), s);
  assert.ok(!/workspace|daemon|started by|\bStop\b|\bStart\b|Copy|Close|\.delphi/i.test(drawn), drawn);
  assert.deepEqual([lineDot(lines[0]!, true, true), lineDot(lines[0]!, true, false), lineDot(lines[1]!, false, true), lineDot(lines[4]!, false, true), lineDot({ ...lines[0]!, waiting: 1 }, true, true)], ['on', 'off', 'amber', 'off', 'amber']);
  // The first nine have a shortcut, in the list's order; an approval's own line has none and moves none.
  const keys = shortcuts(lines);
  assert.deepEqual([keys.size, keys.get(lines[0]!.key), keys.get(lines[8]!.key), keys.get(lines[9]!.key)], [9, 1, 9, undefined]);
  const withCards = [line('h9/', 'a-first', { kind: 'cards', waiting: 1 }), ...lines];
  assert.equal(shortcuts(withCards).get(lines[0]!.key), 1);
  assert.equal(shortcutTarget(withCards, 1)?.key, lines[0]!.key);
  assert.equal(shortcutTarget(lines.slice(0, 2), 3), null);
  assert.equal(shortcutNumber({ key: '3', metaKey: true }, true), 3);
  assert.equal(shortcutNumber({ key: '3', ctrlKey: true }, false), 3);
  for (const e of [{ key: '3' }, { key: '3', ctrlKey: true }, { key: '0', metaKey: true }, { key: '3', metaKey: true, shiftKey: true }, { key: '3', metaKey: true, repeat: true }, { key: 'a', metaKey: true }]) assert.equal(shortcutNumber(e, true), null, JSON.stringify(e));
  // §17.1 item 6: the one dim line.
  assert.deepEqual([lastLine(null), lastLine(listOf([])), lastLine(listOf(lines)), lastLine(listOf(lines, { more: 12 }))], ['Reading the projects…', 'No project yet', '', '12 more not shown']);
  assert.match(draw(listOf(lines, { more: 12 })), /<div class="ws-last" role="status">12 more not shown<\/div>/);
});

test('spec 151 §14.6 item 1: a card, a source and an owed row name a project as the list does', () => {
  const lines = [line('h1/p1', 'site', { under: 'clients' }), line('h2/p1', 'other')];
  const card = { id: 'ap_1', project: { id: 'p1', name: 'site', under: null } };
  assert.deepEqual(namedCards([card, { id: 'x' }], lines, 'h1'), [{ id: 'ap_1', project: { id: 'p1', name: 'site', under: 'clients' } }, { id: 'x' }]);
  assert.deepEqual(namedCards({ cards: [card], n: 1 }, lines, 'h1'), { cards: [{ id: 'ap_1', project: { id: 'p1', name: 'site', under: 'clients' } }], n: 1 });
  assert.deepEqual(namedCards([{ project: { id: 'gone', name: 'g', under: null } }], lines, 'h1'), [{ project: { id: 'gone', name: 'g', under: null } }], 'one the list has not keeps its own name');
  assert.equal(lineName(lines[0]!), 'site (clients)');
});

test('spec 151 §14.6 item 7: where the window begins', () => {
  const [a, b] = [line('h1/p1', 'atlas'), line('h2/p2', 'beta', { running: false })];
  const at = (key: string, lines = [a, b]) => landing(listOf(lines, { last: { key, name: 'last one' } }));
  assert.equal(at('h1/p1').open?.key, 'h1/p1', 'its Delphi runs');
  assert.deepEqual(at('h2/p2'), { focus: 'h2/p2' }, 'it does not: nothing starts, the focus is on it');
  assert.deepEqual(landing(listOf([a])), {}, 'no last pick opens nothing');
  assert.match(at('h3/p9').say!, /^last one: It is not in the list any more\.$/);
  const held = at('h1/p1', [{ ...a, status: 'on hold', reason: 'on_hold' }, b]);
  assert.ok(!held.open && held.focus === 'h1/p1' && /on hold/.test(held.say!));
  assert.deepEqual(at('h2/'), { focus: 'h2/p2' }, 'a workspace that had no project and has one now');
  assert.equal(at('h5/', [line('h5/', 'notes', { kind: 'plain', project: null })]).open?.key, 'h5/');
});

test('spec 151 AC-A6-6 the words of the title bar, the menu, the popover, the start screen, a failure and the restart banner', async () => {
  for (const r of ['unregistered', 'on_hold', 'folder_missing', 'not_usable', 'list_unreadable', 'not_running', 'not_paired', 'start_failed', 'unreachable', 'key_refused', 'older', 'other_project', 'no_control', 'refused']) {
    const said = refusedWords({ refused: r, detail: 'the daemon said', key: 'app-0a1b2c' });
    assert.ok(said.length > 10 && !/daemon|launchd|socket|workspace|the daemon said/i.test(said), `${r}: ${said}`);
    // The key's name only in the one command that needs it (§14.7 item 3).
    assert.equal(/app-0a1b2c/.test(said), r === 'no_control', said);
  }
  const { connFacts, connLabel } = await import('../src/components/Conn.tsx');
  const { NOTHING } = { NOTHING: { connected: false, detail: 'Reconnecting to Delphi…' } };
  for (const c of [{ connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'] }, { connected: true, detail: '' }, NOTHING]) {
    const all = `${connLabel(c, false, false)} ${JSON.stringify(connFacts(c, fixtureInfo(), 'atlas', false, false))}`;
    assert.ok(!/daemon|workspace|app-0a1b2c|Grants|control/i.test(all), all);
  }
  assert.equal(connLabel({ connected: true, detail: '' }, false, false), 'Connected · read-only');
  const code = (f: string) => src(f).replace(/\/\*[\s\S]*?\*\//g, '').replace(/^\s*\/\/.*$/gm, '').replace(/\{\/\*[\s\S]*?\*\/\}/g, '');
  for (const f of ['screens/Projects.tsx', 'screens/Start.tsx', 'components/OpenStrip.tsx']) assert.ok(!/['"`>][^'"`<]*\b(daemon|workspace|launchd|socket)\b/i.test(code(f).replace(/^import .*$/gm, '')), f);
  assert.ok(!/['"`>][^'"`<{]*\bThe daemon\b|this daemon|no daemon/i.test(code('screens/Restart.tsx')), 'the restart banner');
  assert.match(code('screens/Restart.tsx'), /Delphi restarted/);
});

test('specs 136 AC-17 (b): a batch from another daemon than the one shown is dropped; the dot says paired or read-only', () => {
  assert.deepEqual([accepts(null, 'a'), accepts('b', 'a'), accepts('b', 'b'), accepts('b', undefined)], [true, false, true, true]);
  assert.deepEqual([dotClass({ connected: true, detail: '', paired: 'k' }), dotClass({ connected: true, detail: '' }), dotClass({ connected: false, detail: '' })], ['dot on', 'dot hollow', 'dot wait']);
});

test('the sample bridge opens its first project and refuses one that cannot be used', async () => {
  const b = await fixtureBridge();
  const l = await b.projects(true);
  assert.deepEqual([l.lines.length, l.last?.key === l.lines[0]!.key], [1, true]);
  const o = await b.openProject(l.lines[0]!.key, false);
  assert.ok('hash' in o && o.mission);
  assert.deepEqual(await b.openProject('nowhere/x', true), { refused: 'unregistered', detail: '' });
  assert.equal(await b.showProject(l.lines[0]!.key, 'x', 5), true);
  assert.equal(await b.showProject(l.lines[0]!.key, 'x', 4), false, 'a later pick was shown already');
});

// ---- The whole window ----

type Call = { cmd: string; args: Record<string, unknown> };
/** A gate a test opens: the answers of `cmd` for `key` wait for it. */
class Gate { fails = ''; go: () => void = () => {}; readonly wait = new Promise<void>((r) => { this.go = r; }); }

const PROJECTS = [line('h1/p1', 'atlas'), line('h1/p2', 'beacon'), line('h2/p3', 'cinder', { running: false }), line('h3/p4', 'dune', { status: 'on hold', reason: 'on_hold' })];
const MISSION: Record<string, string> = { 'h1/p1': 'm-atlas', 'h1/p2': 'm-beacon', 'h2/p3': 'm-cinder' };

/**
 * The window over projects of two workspaces. `world.shown` is what the bridge is attached to, as the real one: a read is answered by it.
 * `gates`: `open:<key>`, `state:<mission>`, `approvals:<hash>`, `show:<key>`, `act` wait until the test opens them.
 */
async function mounted(opts: { lines?: Line[]; last?: string | null; open?: (key: string, start: boolean) => unknown; summary?: () => unknown; /** The answers of the list a press or the start asks for, one gate each, in the order they are asked. */ lists?: Gate[]; cached?: (mission: string) => unknown; /** Other commands. */ serve?: Record<string, (args: Record<string, unknown>) => unknown> } = {}) {
  const doc = installDom();
  const g = globalThis as unknown as { window: Record<string, unknown> };
  const calls: Call[] = [];
  const handlers = new Map<string, (e: { payload: unknown }) => void>();
  const callbacks = new Map<number, (e: { payload: unknown }) => void>();
  const gates = new Map<string, Gate>();
  const hold = (k: string) => { const x = new Gate(); gates.set(k, x); return x; };
  const world = { shown: '', lines: opts.lines ?? PROJECTS, refuse: {} as Record<string, unknown>, pick: 0, conn: { connected: false, detail: 'No project is open' } as Record<string, unknown>, actFails: '', lists: [...(opts.lists ?? [])] };
  const emit = (name: string, payload: unknown) => act(async () => { handlers.get(name)?.({ payload }); });
  const attached = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'control', 'answer'], methods: ['task.submit', 'owed.list', 'missions.list', 'session.new'] };
  const of = (mission: string) => Object.keys(MISSION).find((k) => MISSION[k] === mission) ?? '';
  const answer = async (cmd: string, args: Record<string, unknown>): Promise<unknown> => {
    // What it is attached to when it is asked: a slow answer is of the project left behind.
    const from = world.shown;
    if (cmd === 'plugin:event|listen') { handlers.set(args.event as string, callbacks.get(args.handler as number)!); return 1; }
    if (cmd === 'plugin:event|unlisten') return null;
    if (cmd === 'info') return { ...fixtureInfo(), version: '0.7.7' };
    if (cmd === 'conn') return world.conn;
    if (cmd === 'cached' && opts.cached) return opts.cached(args.mission as string);
    if (cmd === 'projects' && args.summaries) await gates.get('summaries')?.wait;
    if (cmd === 'projects' && !args.summaries) { const g = world.lists.shift(); await g?.wait; if (g?.fails) throw new Error(g.fails); }
    if (opts.serve && cmd in opts.serve) return opts.serve[cmd]!(args);
    if (cmd === 'projects') return { lines: world.lines, more: 0, last: opts.last === undefined ? { key: 'h1/p1', name: 'atlas' } : opts.last && { key: opts.last, name: 'atlas' }, held: !world.shown, current: from.split('/')[0] || null, program: { installed: true, bundled: null } };
    if (cmd === 'open_project') {
      const key = args.key as string;
      await gates.get(`open:${key}`)?.wait;
      return world.refuse[key] ?? opts.open?.(key, args.start as boolean) ?? { hash: key.split('/')[0], project: key.split('/')[1] || null, mission: MISSION[key] ?? null, cards_only: false, unpaired: false };
    }
    if (cmd === 'show_project') {
      await gates.get(`show:${args.key as string}`)?.wait;
      if ((args.pick as number) <= world.pick) return false;
      world.pick = args.pick as number;
      world.shown = args.key as string;
      world.conn = attached;
      setTimeout(() => handlers.get('delphi://conn')?.({ payload: attached }), 0);
      return true;
    }
    if (cmd === 'state') {
      const mission = (args.mission as string | undefined) ?? MISSION[from] ?? 'm-none';
      await gates.get(`state:${mission}`)?.wait;
      const p = of(mission).split('/')[1] ?? null;
      return { mission_id: mission, tasks: { t_0001: { id: 't_0001', flow: 'scout', prompt: `prompt of ${mission}`, status: 'running', started_ms: 1, ended_ms: null } }, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [], stop_all: { project_id: p, name: p, under: null, tasks: ['t_0001'], councils: [] } };
    }
    if (cmd === 'snapshot') return { events: [{ type: 'task.created', mission_id: args.mission, task_id: 't_0001', timestamp: '2026-12-23T10:00:00Z', payload: { prompt: `prompt of ${args.mission as string}` } }] };
    if (cmd === 'approvals') { await gates.get(`approvals:${from.split('/')[0]}`)?.wait; return []; }
    if (cmd === 'request') { await gates.get('act')?.wait; if (world.actFails) throw new Error(world.actFails); return { request: 'rq_1', state: 'done' }; }
    if (cmd === 'daemons') return { held: false, current: null, app_version: '0.7.7', daemons: [] };
    if (cmd === 'needs') return { cards: 3, not_checked: 1 };
    if (cmd === 'stop_everything') return {};
    if (cmd === 'nonce' || cmd === 'guard_rearm') return 'n1';
    throw new Error('not served here');
  };
  g.window.__TAURI_INTERNALS__ = {
    transformCallback: (cb: (e: { payload: unknown }) => void) => { const id = callbacks.size + 1; callbacks.set(id, cb); return id; },
    invoke: (cmd: string, args: Record<string, unknown> = {}) => { calls.push({ cmd, args }); return answer(cmd, args); },
  };
  g.window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
  const { createRoot } = await import('react-dom/client');
  const { App } = await import('../src/App.tsx');
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as unknown as HTMLElement);
  const settle = (ms = 40) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });
  await act(async () => { root.render(<App />); });
  await settle(80);
  const where = () => find(host, (e) => e.className === 'where-btn')!;
  const menu = () => find(host, (e) => e.className === 'switcher');
  const strip = () => find(host, (e) => e.className === 'open-strip');
  const row = (name: string) => find(host, (e) => e.className === 'ws-opt' && !!find(e, (x) => x.className === 'ws-name' && x.textContent === name))!;
  const openMenu = async () => { Object.assign(where(), { getBoundingClientRect: () => ({ bottom: 41, right: 1000 }) }); await act(async () => { click(where()); }); await settle(10); };
  const pick = async (name: string) => { if (!row(name)) await openMenu(); await act(async () => { click(row(name)); }); };
  const box = () => find(host, (e) => e.tagName === 'textarea') as unknown as { value: string } | null;
  const press = (n: number) => act(async () => { for (const metaKey of [true, false]) dispatch(g.window as never, 'keydown', { key: String(n), metaKey, ctrlKey: !metaKey, preventDefault() {} } as never); });
  const names = () => all(host, (e) => e.className === 'ws-name').map((e) => e.textContent);
  const type = async (text: string, enter = true) => {
    const box = find(host, (e) => e.tagName === 'textarea')!;
    assert.ok(box, html(host).slice(0, 1500));
    const props = () => Object.entries(box).find(([k]) => k.startsWith('__reactProps'))![1] as { onChange: (e: unknown) => void; onKeyDown: (e: unknown) => void };
    await act(async () => { props().onChange({ target: { value: text }, currentTarget: { value: text } }); });
    if (enter) await act(async () => { props().onKeyDown({ key: 'Enter', metaKey: false, ctrlKey: false, shiftKey: false, altKey: false, nativeEvent: { isComposing: false }, preventDefault() {}, stopPropagation() {} }); });
  };
  const sent = (cmd: string) => calls.filter((c) => c.cmd === cmd);
  const stop = async () => { for (const x of gates.values()) x.go(); await settle(10); await act(async () => { root.unmount(); }); await settle(10); host.parentNode?.removeChild(host); delete g.window.__TAURI_INTERNALS__; };
  return { doc, host, calls, sent, world, emit, hold, settle, where, menu, strip, row, openMenu, pick, type, box, press, names, stop, attached };
}

test('spec 151 AC-A6-5 the last project opens by itself when its Delphi runs, and a pick reads and sends in its own mission and project', async () => {
  const w = await mounted();
  assert.deepEqual(w.sent('open_project').map((c) => c.args), [{ key: 'h1/p1', start: false }], 'at the start nothing is started');
  await w.settle(60);
  assert.match(html(w.host), /prompt of m-atlas/);
  assert.match(w.where().textContent, /^atlas/);
  assert.match(w.where().getAttribute('aria-label')!, /^atlas, 3 .*: show the projects$/, 'the total is part of its name');
  w.calls.length = 0;
  await w.pick('beacon');
  assert.equal(w.menu(), null, 'a pick closes the menu at once');
  await w.settle(80);
  assert.deepEqual(w.sent('open_project').map((c) => c.args), [{ key: 'h1/p2', start: true }]);
  assert.ok(w.calls.findIndex((c) => c.cmd === 'open_project') < w.calls.findIndex((c) => c.cmd === 'state'), 'it is opened before anything of it is read');
  assert.match(html(w.host), /prompt of m-beacon/);
  assert.doesNotMatch(html(w.host), /prompt of m-atlas/);
  await w.type('carry on');
  await w.settle();
  assert.deepEqual(w.sent('request').map((c) => [c.args.what, (c.args.arg as Record<string, unknown>).mission, (c.args.arg as Record<string, unknown>).project_id]), [['task.submit', 'm-beacon', 'p2']]);
  await w.stop();
});

test('spec 151 AC-A6-5 picks one after the other: the first, answering last, changes neither the window nor the focus', async () => {
  const w = await mounted();
  await w.settle(60);
  const cinder = w.hold('open:h2/p3');
  await w.pick('cinder');
  assert.equal(w.strip()?.textContent, 'Opening cinder…');
  assert.equal(w.strip()?.getAttribute('role'), 'status');
  assert.match(w.where().textContent, /^cinder/);
  const body = find(w.host, (e) => e.className === 'body opening')!;
  assert.ok(body?.hasAttribute('inert'), 'the project left is hidden and takes no key while the other opens');
  await w.pick('beacon');
  await w.settle(80);
  assert.match(html(w.host), /prompt of m-beacon/);
  const focus = w.doc.activeElement;
  w.calls.length = 0;
  cinder.go();
  await w.settle(80);
  assert.match(html(w.host), /prompt of m-beacon/);
  assert.doesNotMatch(html(w.host), /cinder/);
  assert.equal(w.doc.activeElement, focus);
  assert.equal(w.sent('show_project').length, 0, 'the first is never shown, nor remembered');
  // The same with a first pick that fails.
  const again = w.hold('open:h2/p3');
  w.world.refuse['h2/p3'] = { refused: 'start_failed', detail: 'no such file' };
  await w.pick('cinder');
  await w.pick('atlas');
  await w.settle(80);
  again.go();
  await w.settle(60);
  assert.equal(w.strip(), null, 'nor is its failure said');
  assert.match(html(w.host), /prompt of m-atlas/);
  await w.stop();
});

test('spec 151 AC-A6-5 a late answer for the project left is not drawn, and a turn typed after the pick goes to the new one', async () => {
  const w = await mounted();
  await w.settle(60);
  // Atlas is asked again, slowly; the operator picks another project of the same workspace, and one of another.
  for (const [name, mission, project] of [['beacon', 'm-beacon', 'p2'], ['cinder', 'm-cinder', 'p3']] as const) {
    const slow = w.hold(`state:${name === 'beacon' ? 'm-atlas' : 'm-beacon'}`);
    const cards = w.hold('approvals:h1');
    await w.emit('delphi://resync', null);
    await w.pick(name);
    await w.settle(80);
    slow.go(); cards.go();
    await w.settle(80);
    assert.match(html(w.host), new RegExp(`prompt of ${mission}`));
    assert.doesNotMatch(html(w.host), new RegExp(`prompt of ${name === 'beacon' ? 'm-atlas' : 'm-beacon'}`));
    // Events of the project left, still on their way, are not drawn either.
    await w.emit('delphi://events', { daemon: 'h1', events: [{ type: 'task.created', mission_id: 'm-atlas', task_id: 't_0099', timestamp: '2026-12-23T10:00:00Z', payload: { prompt: 'LATE' } }] });
    await w.settle(350);
    assert.doesNotMatch(html(w.host), /LATE/);
    w.calls.length = 0;
    await w.type('go on');
    await w.settle();
    assert.deepEqual(w.sent('request').map((c) => [(c.args.arg as Record<string, unknown>).mission, (c.args.arg as Record<string, unknown>).project_id]), [[mission, project]]);
  }
  await w.stop();
});

test('spec 151 AC-A6-5 a turn sent just before a pick reaches the project it was typed in before the window leaves its Delphi', async () => {
  const w = await mounted();
  await w.settle(60);
  const act1 = w.hold('act');
  await w.type('for atlas');
  await w.pick('cinder');
  await w.settle(60);
  assert.equal(w.sent('show_project').filter((c) => c.args.key === 'h2/p3').length, 0, 'the window waits for it');
  assert.equal(w.strip()?.textContent, 'Opening cinder…');
  act1.go();
  await w.settle(80);
  assert.deepEqual(w.sent('request').map((c) => (c.args.arg as Record<string, unknown>).mission), ['m-atlas']);
  assert.match(html(w.host), /prompt of m-cinder/);
  await w.stop();
});

test('spec 151 AC-A6-5 one that cannot be opened: the reason, Try again with the focus, Details, and the window back at its project', async () => {
  const w = await mounted();
  await w.settle(60);
  w.world.refuse['h2/p3'] = { refused: 'start_failed', detail: 'the daemon exited: status 3' };
  await w.pick('cinder');
  await w.settle(60);
  const strip = w.strip()!;
  assert.equal(strip.getAttribute('role'), 'alert');
  assert.match(strip.textContent, /^cinder couldn't be opened\. Delphi did not start\.Try again/);
  assert.equal(w.doc.activeElement.textContent, 'Try again');
  assert.ok(find(strip, (e) => e.tagName === 'details' && /status 3/.test(e.textContent)), 'the message is behind Details');
  assert.match(w.where().textContent, /^atlas/, 'the window is back at its project');
  assert.match(html(w.host), /prompt of m-atlas/);
  assert.equal(find(w.host, (e) => e.className === 'body opening'), null);
  // Try again starts it again, and this time it opens.
  delete w.world.refuse['h2/p3'];
  w.calls.length = 0;
  await act(async () => { click(byText(w.host, 'button', 'Try again')!); });
  await w.settle(80);
  assert.deepEqual(w.sent('open_project').map((c) => c.args), [{ key: 'h2/p3', start: true }]);
  assert.match(html(w.host), /prompt of m-cinder/);
  assert.equal(w.strip(), null);
  // One on hold says so, and offers the list.
  w.world.refuse['h3/p4'] = { refused: 'on_hold', detail: '' };
  await w.pick('dune');
  await w.settle(40);
  assert.match(w.strip()!.textContent, /dune couldn't be opened\. It is on hold/);
  await act(async () => { click(byText(w.host, 'button', 'Show the projects')!); });
  assert.ok(w.menu());
  await w.stop();
});

test('spec 151 AC-A6-5 an older Delphi opens no project; Stop all there says first that it stops everything', async () => {
  const w = await mounted({ last: null, open: (key) => (key === 'h2/p3' ? { refused: 'older', detail: '' } : null) });
  await w.pick('cinder');
  await w.settle(40);
  assert.match(w.strip()!.textContent, /older than the app and cannot open a project/);
  assert.equal(w.sent('state').length + w.sent('request').length, 0, 'nothing is read or sent');
  await act(async () => { click(byText(w.host, 'button', 'Stop all')!); });
  assert.equal(w.sent('stop_everything').length, 0, 'it asks first');
  await act(async () => { click(byText(w.host, 'button', 'Stop everything Delphi is running there, in every project')!); });
  assert.deepEqual(w.sent('stop_everything').map((c) => c.args), [{ key: 'h2/p3' }]);
  await w.stop();
});

test('spec 151 AC-A6-5 after a lost connection the project is opened again, starting nothing, before anything of it is read or sent', async () => {
  const w = await mounted();
  await w.settle(60);
  await w.emit('delphi://conn', { connected: false, detail: 'Reconnecting to Delphi…' });
  w.calls.length = 0;
  // The box to write in is not there, and what is left on the screen sends nothing.
  if (find(w.host, (e) => e.tagName === 'textarea')) await w.type('while away');
  await w.settle();
  assert.equal(w.sent('request').length, 0, 'nothing is sent while it is away');
  const slow = w.hold('open:h1/p1');
  await w.emit('delphi://conn', { ...w.attached, epoch: 2 });
  await w.settle(40);
  assert.deepEqual(w.sent('open_project').map((c) => c.args), [{ key: 'h1/p1', start: false }]);
  assert.equal(w.sent('state').length, 0, 'not read before its Delphi says it is open');
  slow.go();
  await w.settle(60);
  assert.deepEqual([...new Set(w.sent('state').map((c) => c.args.mission))], ['m-atlas'], 'then the mission it was showing');
  // It was put on hold meanwhile: the start screen, with the same words, and nothing else opens.
  w.world.refuse['h1/p1'] = { refused: 'on_hold', detail: '' };
  await w.emit('delphi://conn', { connected: false, detail: 'Reconnecting to Delphi…' });
  await w.emit('delphi://conn', { ...w.attached, epoch: 3 });
  await w.settle(60);
  assert.match(w.strip()!.textContent, /atlas couldn't be opened\. It is on hold/);
  assert.ok(byText(w.host, 'h1', 'Projects'));
  assert.doesNotMatch(html(w.host), /prompt of/);
  await w.stop();
});

test('spec 151 AC-A6-5 a Delphi that stopped or crashed is said with Open, and only Open starts it', async () => {
  const w = await mounted();
  await w.settle(60);
  for (const [gone, said] of [['stopped', 'atlas was stopped'], ['crashed', 'atlas stopped unexpectedly']] as const) {
    w.calls.length = 0;
    await w.emit('delphi://conn', { connected: false, detail: 'Not connected', gone });
    await w.settle(40);
    assert.equal(find(w.strip()!, (e) => e.tagName === 'b')!.textContent, said);
    assert.equal(w.sent('open_project').length, 0);
    await act(async () => { click(byText(w.strip()!, 'button', 'Open')!); });
    await w.settle(80);
    assert.deepEqual(w.sent('open_project')[0]?.args, { key: 'h1/p1', start: true });
    assert.equal(w.strip(), null);
    assert.match(html(w.host), /prompt of m-atlas/);
  }
  await w.stop();
});

test('spec 151 §14.6 item 7: work refused because the project went away says so and offers the list', async () => {
  const w = await mounted();
  await w.settle(60);
  w.world.actFails = 'the daemon refused (-32602): folder_missing';
  w.world.refuse['h1/p1'] = { refused: 'folder_missing', detail: '' };
  await w.type('go');
  await w.settle(60);
  assert.match(w.strip()!.textContent, /atlas couldn't be opened\. Its folder was not found/);
  assert.ok(byText(w.strip()!, 'button', 'Show the projects'));
  await w.stop();
});

test('spec 151 §14.6 item 1: where only an approval of no project waits, Decisions opens and new work is refused', async () => {
  const cards = line('h1/', 'home', { kind: 'cards', project: null, waiting: 1 });
  const w = await mounted({ lines: [...PROJECTS, cards], open: (key) => (key === 'h1/' ? { hash: 'h1', project: null, mission: null, cards_only: true, unpaired: false } : null) });
  await w.settle(60);
  w.calls.length = 0;
  await w.pick('home');
  await w.settle(80);
  assert.equal(w.sent('state').length + w.sent('snapshot').length, 0, 'no conversation is read: the one the daemon has open is a project\'s');
  assert.ok(w.sent('approvals').length > 0);
  assert.doesNotMatch(html(w.host), /prompt of/);
  await act(async () => { click(find(w.host, (e) => e.tagName === 'button' && e.textContent === 'Chat')!); });
  assert.match(html(w.host), /belongs to no project, so it is read only\. Pick a project to go on\./);
  assert.equal(find(w.host, (e) => e.tagName === 'textarea'), null);
  await w.stop();
});

test('spec 151 AC-A6-7 and AC-A6-16 item 4: the menu\'s keys, and each way of closing it', async () => {
  const w = await mounted();
  await w.settle(60);
  const key = (el: unknown, k: string, extra: Record<string, unknown> = {}) => act(async () => { dispatch(el as never, 'keydown', { key: k, ...extra }); });
  const win = (globalThis as unknown as { window: unknown }).window;
  await w.openMenu();
  assert.equal(w.where().getAttribute('aria-expanded'), 'true');
  assert.equal(w.doc.activeElement, w.row('atlas'), 'it opens with the open project in focus');
  await key(w.doc.activeElement, 'ArrowDown');
  assert.equal(w.doc.activeElement, w.row('beacon'));
  await key(w.doc.activeElement, 'ArrowUp'); await key(w.doc.activeElement, 'ArrowUp');
  assert.equal(w.doc.activeElement, w.row('dune'), 'round the end');
  // Escape gives the focus back to the button.
  await key(win, 'Escape');
  assert.equal(w.menu(), null);
  assert.equal(w.doc.activeElement, w.where());
  // A press outside, and the button.
  await w.openMenu();
  await act(async () => { dispatch(w.menu()!, 'mousedown', { button: 0 }); });
  assert.ok(w.menu(), 'a press on the menu itself does not close it');
  await act(async () => { dispatch(w.doc.body, 'mousedown', { button: 0 }); });
  assert.equal(w.menu(), null);
  await w.openMenu();
  await act(async () => { click(w.where()); });
  assert.equal(w.menu(), null);
  // A pick closes it before the project has opened, and the strip names it.
  const slow = w.hold('open:h1/p2');
  await w.pick('beacon');
  assert.equal(w.menu(), null);
  assert.equal(w.strip()?.textContent, 'Opening beacon…');
  assert.equal(w.doc.activeElement, w.where());
  slow.go();
  await w.settle(60);
  // The shortcut picks without the menu.
  w.calls.length = 0;
  await key(win, '1', { ctrlKey: true, metaKey: false, preventDefault() {} });
  await key(win, '1', { metaKey: true, ctrlKey: false, preventDefault() {} });
  await w.settle(60);
  assert.deepEqual(w.sent('open_project').map((c) => c.args.key), ['h1/p1'], 'one of the two is this system\'s');
  await w.stop();
});

test('spec 151 §14.6 item 7: the start screen has the same lines and puts the focus on the last project', async () => {
  const w = await mounted({ last: 'h2/p3' });
  assert.equal(w.sent('open_project').length, 0, 'its Delphi does not run: nothing starts');
  assert.ok(byText(w.host, 'h1', 'Projects'));
  assert.equal(w.doc.activeElement, w.row('cinder'));
  const slow = w.hold('open:h2/p3');
  await w.pick('cinder');
  // The strip is in the page here (§17.1 item 5).
  const main = find(w.host, (e) => e.tagName === 'main')!;
  assert.ok(find(main, (e) => e.className === 'open-strip'));
  slow.go();
  await w.settle(80);
  assert.match(html(w.host), /prompt of m-cinder/);
  await w.stop();
});

test('spec 151 §14.6 item 2: with no key the window says how to pair, and reads nothing of the project', async () => {
  let paired = false;
  const w = await mounted({ open: (key) => ({ hash: 'h1', project: key.split('/')[1], mission: paired ? 'm-atlas' : null, cards_only: false, unpaired: !paired }) });
  await w.settle(60);
  assert.match(html(w.host), /This app is not paired with Delphi/);
  assert.ok(html(w.host).includes('delphi app'));
  assert.equal(w.sent('state').length + w.sent('approvals').length, 0);
  assert.equal(w.sent('open_project').length, 2, 'asked once more on the connection that has a key, and not for ever');
  paired = true;
  await w.emit('delphi://conn', { ...w.attached, epoch: 5 });
  await w.settle(80);
  assert.match(html(w.host), /prompt of m-atlas/);
  await w.stop();
});

// ---- The review of #1473 ----

test('spec 151 AC-A6-5 a shortcut whose list answers late never replaces a later pick, press or project', async () => {
  const w = await mounted();
  await w.settle(60);
  // Pressed, then another line is clicked and something typed there: the press is dropped.
  const slow = new Gate();
  w.world.lists.push(slow);
  await w.press(2);
  await w.pick('cinder');
  await w.settle(80);
  await w.type('half a thought', false);
  slow.go();
  await w.settle(80);
  assert.match(w.where().textContent, /^cinder/);
  assert.equal(w.box()?.value, 'half a thought');
  assert.equal(w.sent('open_project').filter((c) => c.args.key === 'h1/p2').length, 0);
  // Two presses, the first answering last: the second is the one that counts.
  const [one, two] = [new Gate(), new Gate()];
  w.world.lists.push(one, two);
  await w.press(1);
  await w.press(2);
  two.go();
  await w.settle(80);
  one.go();
  await w.settle(80);
  assert.match(w.where().textContent, /^beacon/);
  assert.equal(w.sent('open_project').filter((c) => c.args.key === 'h1/p1').length, 1, 'only when the app opened');
  await w.stop();
});

test('spec 151 AC-A6-5 the last project opening by itself neither cancels a waiting press nor takes its place', async () => {
  for (const pressFirst of [true, false]) {
    const [boot, press] = [new Gate(), new Gate()];
    const w = await mounted({ lists: [boot, press] });
    await w.press(2);
    (pressFirst ? press : boot).go();
    await w.settle(80);
    (pressFirst ? boot : press).go();
    await w.settle(100);
    assert.match(w.where().textContent, /^beacon/, pressFirst ? 'the press answered first' : 'the last project opened first');
    assert.match(html(w.host), /prompt of m-beacon/);
    await w.stop();
  }
});

test('spec 151 §14.6 item 2: the first draw leaves out what the cache holds of another conversation', async () => {
  const ev = (mission: string, words: string) => ({ type: 'task.created', mission_id: mission, task_id: 't_0001', timestamp: '2026-12-23T10:00:00Z', payload: { prompt: words } });
  const w = await mounted({ cached: (m) => ({ state: { mission_id: m, tasks: {}, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [] }, snapshot: { events: [ev('m-atlas', 'SAID IN ATLAS'), ev(m, `kept of ${m}`)] }, approvals: [], cached: true }) });
  await w.settle(60);
  w.hold('state:m-beacon');
  await w.pick('beacon');
  await w.settle(80);
  assert.match(html(w.host), /kept of m-beacon/);
  assert.doesNotMatch(html(w.host), /SAID IN ATLAS/);
  await w.stop();
});

test('spec 151 §14.6 item 1: the menu keeps its lines in place while it is open, and a number opens the line drawn with it', async () => {
  const w = await mounted();
  await w.settle(60);
  await w.openMenu();
  await w.settle(20);
  assert.deepEqual(w.names(), ['atlas', 'beacon', 'cinder', 'dune']);
  // One project comes, one goes, and one has a card: only the card is drawn while the menu is open.
  w.world.lines = [line('h1/p0', 'aardvark'), PROJECTS[0]!, { ...PROJECTS[1]!, waiting: 4 }, PROJECTS[3]!];
  const again = async () => { await w.emit('delphi://conn', { ...w.attached, connected: false }); await w.emit('delphi://conn', { ...w.attached, epoch: 9 }); await w.settle(60); };
  await again();
  assert.deepEqual(w.names(), ['atlas', 'beacon', 'cinder', 'dune']);
  assert.match(html(w.row('beacon')), /4 waiting on you/);
  await w.press(2);
  await w.settle(80);
  assert.equal(w.menu(), null);
  assert.match(w.where().textContent, /^beacon/);
  // At the next opening the list is as it is now, once the pointer is not on it.
  await w.openMenu();
  await w.settle(20);
  assert.deepEqual(w.names(), ['aardvark', 'atlas', 'beacon', 'dune']);
  await w.stop();
});

test('spec 151 §14.6 item 7: the start screen moves no line under the pointer or the keys', async () => {
  const w = await mounted({ last: null });
  await w.settle(20);
  const more = [line('h1/p0', 'aardvark'), ...PROJECTS];
  const again = async () => { await w.emit('delphi://conn', { ...w.attached, connected: false }); await w.settle(20); await w.emit('delphi://conn', { connected: false, detail: 'No project is open' }); await w.emit('delphi://conn', w.attached); await w.settle(40); };
  pointerInto(w.row('beacon'), w.doc.body);
  w.world.lines = more;
  await again();
  assert.deepEqual(w.names(), ['atlas', 'beacon', 'cinder', 'dune']);
  await act(async () => { dispatch(w.row('beacon'), 'pointerout', { relatedTarget: w.doc.body }); });
  await again();
  assert.deepEqual(w.names(), ['aardvark', 'atlas', 'beacon', 'cinder', 'dune']);
  // The keys: from the first arrow until the focus leaves the list.
  await act(async () => { (w.row('atlas') as unknown as { focus(): void }).focus(); });
  await act(async () => { dispatch(w.row('atlas'), 'keydown', { key: 'ArrowDown' }); });
  w.world.lines = PROJECTS;
  await again();
  assert.deepEqual(w.names(), ['aardvark', 'atlas', 'beacon', 'cinder', 'dune']);
  await w.stop();
});

test('spec 151 AC-A6-5 the cards read while the window was out of sight are drawn only for the Delphi they came from', async () => {
  const w = await mounted();
  await w.settle(60);
  await w.pick('cinder');
  await w.settle(80);
  const badge = () => find(w.host, (e) => e.className === 'menu-badge')?.textContent ?? '';
  const none = badge();
  const cards = [1, 2, 3, 4, 5, 6, 7].map((n) => ({ approval_id: `ap_${n}`, task_id: `t_${n}`, summary: `run it ${n}`, tier: 'yellow', role: 'builder' }));
  await w.emit('delphi://approvals', { daemon: 'h1', cards });
  assert.equal(badge(), none, 'a slow read of the one left behind');
  await w.emit('delphi://approvals', cards);
  assert.equal(badge(), none, 'one that does not say where it is from');
  await w.emit('delphi://approvals', { daemon: 'h2', cards });
  assert.notEqual(badge(), none);
  await w.stop();
});

test('what was typed and not sent waits in its own project, in this window only', async () => {
  const w = await mounted();
  await w.settle(60);
  await w.type('for atlas, later', false);
  await w.pick('beacon');
  await w.settle(80);
  assert.equal(w.box()?.value, '', 'it is not carried into another project');
  await w.type('for beacon', false);
  await w.pick('atlas');
  await w.settle(80);
  assert.equal(w.box()?.value, 'for atlas, later');
  assert.equal(w.sent('request').length, 0, 'nothing is sent by coming back');
  // Sent, then left before the answer: it is not there to be sent a second time.
  const act1 = w.hold('act');
  await w.type('for atlas, now');
  await w.pick('beacon');
  await w.settle(80);
  assert.equal(w.box()?.value, 'for beacon');
  await w.pick('atlas');
  await w.settle(80);
  assert.equal(w.box()?.value, '');
  act1.go();
  await w.settle(40);
  assert.deepEqual(w.sent('request').map((c) => (c.args.arg as Record<string, unknown>).prompt), ['for atlas, now']);
  // One that was refused is back, unless something else was typed meanwhile.
  w.world.actFails = 'no';
  const act2 = w.hold('act');
  await w.type('refused');
  await w.pick('beacon');
  await w.settle(80);
  act2.go();
  await w.settle(40);
  await w.pick('atlas');
  await w.settle(80);
  assert.equal(w.box()?.value, 'refused');
  // Kept in memory alone.
  assert.ok(!/draft/i.test(src('prefs.ts')) && !/localStorage/.test(src('App.tsx')));
  await w.stop();
});

test('connecting a tool is sent only while the open project is shown, and holds no pick up', async () => {
  const sent: string[] = [];
  const raw = { connectRun: () => { sent.push('connect'); return new Promise(() => {}); }, approvals: async () => [], owed: async () => ({}) } as unknown as Bridge;
  const g = { ready: () => true, inFlight: new Set<Promise<unknown>>(), why: async (e: unknown) => { throw e; }, named: <T,>(x: T) => x };
  void guarded(raw, g).connectRun!({} as never);
  assert.deepEqual([sent.length, g.inFlight.size], [1, 0]);
  await assert.rejects(guarded(raw, { ...g, ready: () => false }).connectRun!({} as never), /nothing was sent/);
  await assert.rejects(heldTo(raw, () => false).connectRun!({} as never), /nothing was sent/);
  assert.equal(sent.length, 1);
});

// ---- The second review of #1473 ----

test('spec 151 AC-A6-5 a shortcut that names no line cancels none pressed before it, and a list that cannot be read says so', async () => {
  const w = await mounted();
  await w.settle(60);
  for (const nineFirst of [true, false]) {
    const [two, nine] = [new Gate(), new Gate()];
    w.world.lists.push(two, nine);
    await w.press(2);
    await w.press(9);
    (nineFirst ? nine : two).go();
    await w.settle(20);
    (nineFirst ? two : nine).go();
    await w.settle(80);
    assert.match(w.where().textContent, /^beacon/, nineFirst ? 'the 9 answered first' : 'the 2 answered first');
    await w.pick('atlas');
    await w.settle(80);
  }
  // The older of two that both name a line opens nothing, also when it is answered first.
  w.calls.length = 0;
  const [three, two] = [new Gate(), new Gate()];
  w.world.lists.push(three, two);
  await w.press(3);
  await w.press(2);
  three.go();
  await w.settle(40);
  two.go();
  await w.settle(80);
  assert.deepEqual(w.sent('open_project').map((c) => c.args.key), ['h1/p2']);
  // One that could not be read says so, and gives way to the one before it.
  const bad = Object.assign(new Gate(), { fails: 'the Delphi home could not be read' });
  w.world.lists.push(bad);
  await w.press(1);
  bad.go();
  await w.settle(20);
  assert.match(w.strip()!.textContent, /^The list of projects could not be read, so nothing was opened\./);
  assert.match(w.strip()!.textContent, /Show the projects/);
  assert.doesNotMatch(w.strip()!.textContent, /Try again/);
  assert.match(w.where().textContent, /^beacon/);
  const [one, worse] = [new Gate(), Object.assign(new Gate(), { fails: 'x' })];
  w.world.lists.push(one, worse);
  await w.press(1);
  await w.press(2);
  worse.go();
  await w.settle(20);
  one.go();
  await w.settle(80);
  assert.match(w.where().textContent, /^atlas/);
  assert.equal(w.strip(), null);
  await w.stop();
});

test('spec 151 §14.6 item 2: paired while another project was opening, the window opens its own with the key when that one fails', async () => {
  let paired = false;
  const w = await mounted({ open: (key) => ({ hash: 'h1', project: key.split('/')[1], mission: paired ? 'm-atlas' : null, cards_only: false, unpaired: !paired }) });
  await w.settle(60);
  assert.match(html(w.host), /This app is not paired with Delphi/);
  const slow = w.hold('open:h2/p3');
  w.world.refuse['h2/p3'] = { refused: 'start_failed', detail: '' };
  await w.pick('cinder');
  paired = true;
  await w.emit('delphi://conn', { ...w.attached, epoch: 5 });
  slow.go();
  await w.settle(100);
  assert.match(html(w.host), /prompt of m-atlas/);
  assert.match(w.strip()!.textContent, /^cinder couldn't be opened\. Delphi did not start\.Try again/, 'and why the other one did not open stays');
  await w.stop();
});

test('spec 151 §14.6 item 7: the open project is refused after a lost connection while another opens, and that one fails too: both are said', async () => {
  for (const pickFirst of [false, true]) {
    const w = await mounted();
    await w.settle(60);
    const [cinder, atlas] = [w.hold('open:h2/p3'), w.hold('open:h1/p1')];
    w.world.refuse['h2/p3'] = { refused: 'start_failed', detail: 'status 3' };
    w.world.refuse['h1/p1'] = { refused: 'on_hold', detail: '' };
    await w.pick('cinder');
    await w.emit('delphi://conn', { connected: false, detail: 'Reconnecting to Delphi…' });
    await w.emit('delphi://conn', { ...w.attached, epoch: 2 });
    (pickFirst ? cinder : atlas).go();
    await w.settle(40);
    if (!pickFirst) assert.equal(w.strip()?.textContent, 'Opening cinder…', 'it waits for the pick');
    (pickFirst ? atlas : cinder).go();
    await w.settle(60);
    assert.match(w.strip()!.textContent, /^cinder couldn't be opened\. Delphi did not start\. atlas couldn't be opened again\. It is on hold: .*Try again/);
    assert.ok(byText(w.host, 'h1', 'Projects'), 'the start screen');
    await w.stop();
  }
});

test('spec 151 AC-A6-5 a turn answered late, once only approvals of no project are open, draws nothing there', async () => {
  const w = await mounted({ lines: [...PROJECTS, line('h1/', 'one', { kind: 'cards', waiting: 1 })], open: (key) => (key === 'h1/' ? { hash: 'h1', project: null, mission: null, cards_only: true, unpaired: false } : undefined) });
  await w.settle(60);
  const turn = w.hold('act');
  await w.type('for atlas');
  await w.pick('one');
  await w.settle(80);
  w.calls.length = 0;
  turn.go();
  await w.settle(80);
  assert.equal(w.sent('state').length, 0, 'the state of the project left is not even read');
  assert.match(w.where().textContent, /^one/);
  // The cites, the same way: only the project the turn was typed in takes its own away.
  const app = src('App.tsx');
  assert.match(app, /const here = \(\) => openNow\.current\?\.pick === open\?\.pick;\s*const uncite = \(p: string \| null\) => \{ if \(here\(\)\) cite\.uncite\(p\); \};/);
  assert.match(app, /<Composer [^\n]*uncite=\{uncite\}/);
  await w.stop();
});

test('a turn refused after the operator left and came back is in the box again, with why', async () => {
  const w = await mounted();
  await w.settle(60);
  const turn = w.hold('act');
  w.world.actFails = 'too many turns wait';
  await w.type('first thought');
  await w.pick('beacon');
  await w.settle(80);
  await w.pick('atlas');
  await w.settle(80);
  assert.equal(w.box()?.value, '');
  turn.go();
  await w.settle(40);
  assert.equal(w.box()?.value, 'first thought');
  assert.match(html(w.host), /too many turns wait/);
  // What was typed meanwhile is never replaced.
  const next = w.hold('act');
  await w.type('second thought');
  await w.pick('beacon');
  await w.settle(80);
  await w.pick('atlas');
  await w.settle(80);
  await w.type('third', false);
  next.go();
  await w.settle(40);
  assert.equal(w.box()?.value, 'third');
  await w.stop();
});

test('specs/151 §17.2 item 6: a connect run that ends after its project was left is said once, in the card\'s words', async () => {
  const h = 'c'.repeat(64);
  const plan = { host: 'codex', action: 'connect', command: 'delphi connect codex', plan: 'would connect codex', plan_blake3: h, phrase: 'connect codex' };
  const said: Ended[] = [];
  let left = false;
  let answer: () => Promise<unknown> = async () => ({});
  const b = watchedRuns({ connectPlan: async () => plan, connectRun: () => answer() } as unknown as Bridge, () => () => left, (e) => said.push(e));
  const run = async () => { await b.connectPlan!('codex', 'connect'); await b.connectRun!({ host: 'codex', action: 'connect', plan_blake3: h, phrase: 'connect codex', nonce: 'n' }).catch(() => {}); await new Promise((r) => setTimeout(r, 5)); };
  await run();
  assert.equal(said.length, 0, 'the card is there and says it');
  left = true;
  const part = { ok: true, output: 'would connect codex\nwrote /h/x\nNot run. To add the server yourself: codex mcp add delphi' };
  for (const [a, words] of [
    [async () => ({ ok: true, output: 'would connect codex\nwrote /h/x' }), 'Connected.'],
    [async () => ({ ok: false, output: '' }), 'It did not finish. Run it at a terminal to see each step:'],
    [async () => { throw new Error('the daemon closed the connection'); }, 'Delphi did not say that it ran: Delphi closed the connection. Check at a terminal:'],
    [async () => part, ranOf(part, plan as never).words],
  ] as const) {
    answer = a;
    await run();
    const e = said.pop()!;
    assert.deepEqual([e.host, e.ran.words, said.length], ['codex', words, 0]);
  }
  // In the window: the run is still on its way when another project of the same workspace is picked.
  const g = new Gate();
  const w = await mounted({ serve: { work_read: (a) => { if (a.what !== 'connect_plan') throw new Error('not served here'); return plan; }, work_act: async () => { await g.wait; return part; }, nonce: () => 'n'.repeat(32), guard_rearm: () => 'm'.repeat(32) } });
  await w.settle(60);
  await act(async () => { click(find(w.host, (e) => e.className === 'menu-item' && /Settings/.test(e.textContent))!); });
  await w.settle(40);
  await act(async () => { click(find(w.host, (e) => e.getAttribute('aria-label') === 'Connect codex…')!); });
  await w.settle(20);
  const phrase = find(find(w.host, (e) => e.className === 'settings-confirm')!, (e) => e.tagName === 'input')!;
  await act(async () => { (Object.entries(phrase).find(([k]) => k.startsWith('__reactProps'))![1] as { onChange: (e: unknown) => void }).onChange({ target: { value: 'connect codex' } }); });
  await w.settle(1200);
  await act(async () => { click(byText(w.host, 'button', 'Run')!); });
  await w.settle(20);
  assert.equal(w.sent('work_act').length, 1);
  await w.pick('beacon');
  await w.settle(80);
  assert.equal(w.strip(), null);
  g.go();
  await w.settle(40);
  assert.match(w.strip()!.textContent, /^Connect codex:Not finished\. Delphi's own files were written\. Still to do:.*codex mcp add delphi/);
  await act(async () => { click(byText(w.host, 'button', 'Dismiss')!); });
  assert.equal(w.strip(), null);
  await w.stop();
});

test('spec 151 §14.6 item 1: the menu\'s first read shows a new project also when the pointer is there before it', async () => {
  const w = await mounted();
  await w.settle(60);
  const slow = w.hold('summaries');
  w.world.lines = [line('h1/p0', 'aardvark'), ...PROJECTS];
  await w.openMenu();
  pointerInto(w.row('beacon'), w.doc.body);
  assert.deepEqual(w.names(), ['atlas', 'beacon', 'cinder', 'dune']);
  slow.go();
  await w.settle(40);
  assert.deepEqual(w.names(), ['aardvark', 'atlas', 'beacon', 'cinder', 'dune']);
  // From then on no line moves.
  w.world.lines = PROJECTS;
  await w.emit('delphi://conn', { ...w.attached, connected: false });
  await w.settle(40);
  assert.deepEqual(w.names(), ['aardvark', 'atlas', 'beacon', 'cinder', 'dune']);
  await w.stop();
});
