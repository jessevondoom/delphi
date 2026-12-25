// Spec 138b §21.2 items 2, 4, 6 and 7, §23.1 item 3 and §23.2 (slice A10-S4): History, the missions and the handoffs of the open project, what
// stands where the composer would be in a conversation that is only read, a key that may only read, and the daemon's notices. The whole
// window is mounted over a bridge whose answers come when the test lets them.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fixtureInfo } from '../src/bridge.ts';
import { controlCommand, Notices, noticesOf } from '../src/components/ReadOnly.tsx';
import { NO_PROJECT_WORDS, OUTSIDE_WORDS, PASSED_OVER, readOnlyOf } from '../src/projects.ts';
import { missionsOf } from '../src/sessions.ts';
import { byProject, chaptersOf, pageOfProject, timelineOf } from '../src/timeline.ts';
import { stillRunning } from '../src/work.ts';
import { all, byText, click, find, html, installDom } from './mount-dom.ts';

const [A, B] = ['a'.repeat(32), 'b'.repeat(32)];
const H = 'c'.repeat(64);
const at = (h: number) => new Date(Date.now() - h * 3_600_000).toISOString();
const chapter = (id: string, project: string | null | undefined, extra = {}) => ({ id, kind: id.startsWith('host-') ? 'host_session' : 'mission', started: at(9), last: at(1), current: false, open: false, ...(project === undefined ? {} : { project_id: project }), ...extra });
const stone = (id: string, h: number, title: string) => ({ kind: 'merge', at: at(h), chapter: id, title, seq: h, task_id: null });
const page = (chapters: unknown[], milestones: unknown[]) => ({ zoom: 'day', more: false, next_before: null, chapters, milestones });

test('spec 138b A10-S4: whose a conversation is, and why it is only read, in the daemon\'s own words', () => {
  assert.deepEqual([readOnlyOf({ read_only: 'no_project', stop_all: null }, A), readOnlyOf({ read_only: 'outside_app', stop_all: {} }, A), readOnlyOf({ read_only: null, stop_all: null }, A)], ['no_project', 'outside_app', null]);
  assert.deepEqual([readOnlyOf({ stop_all: null }, A), readOnlyOf({ stop_all: null }, null), readOnlyOf({ read_only: 'else', stop_all: null }, A), readOnlyOf(null, A)], ['no_project', null, null, null], 'an older daemon says it only by its Stop all');
  assert.equal(controlCommand('app-0a1b2c'), "delphi app grant 'app-0a1b2c' control");
  assert.equal(controlCommand('x; rm -rf ~'), 'delphi app grant <name> control');
  assert.deepEqual([stillRunning({ still_running: 1 }), stillRunning({ still_running: 3 }), stillRunning({}), stillRunning(null)], [' 1 started meanwhile and still runs.', ' 3 started meanwhile and still run.', '', '']);
});

test('spec 138b AC-A10-7: the project\'s chapters, then those of no project; an answer for every project is not one project\'s', () => {
  const p = timelineOf(page([chapter('m-old', null), chapter('m-a', A)], [stone('m-old', 1, 'Old'), stone('m-a', 5, 'Own')]))!;
  const { own, none } = byProject(chaptersOf(p, [], 'day', Date.now()));
  assert.deepEqual([own.map((g) => g.chapter.id), none.map((g) => g.chapter.id)], [['m-a'], ['m-old']], 'the newest is not first when it is of no project');
  assert.ok(pageOfProject(p, A) && !pageOfProject(p, B));
  assert.ok(!pageOfProject(timelineOf(page([chapter('m-x', undefined)], []))!, A), 'a daemon that did not say whose it is');
  assert.ok(!pageOfProject(timelineOf(page([], [stone('m-x', 1, 'X')]))!, A));
  const row = (id: string, project?: string | null) => ({ mission_id: id, last_active: at(1), open: true, held: false, current: false, mission_blake3: H, ...(project === undefined ? {} : { project_id: project }) });
  const alone = missionsOf({ mission_id: null, session_id: null, session_blake3: null, missions: [row('m-a', A), row('m-old', null)] })!;
  assert.deepEqual([alone.mission, alone.session, alone.rows.map((r) => r.project)], ['', '', [A, null]]);
  assert.equal(missionsOf({ mission_id: null, session_blake3: H, missions: [] }), null);
});

test('spec 138b §23.1 item 3: the notices are the daemon\'s sentences, inert, two at once, each once', () => {
  assert.deepEqual(noticesOf({ notices: ['a', 'a', '', 7, 'b'] }), ['a', 'b']);
  assert.deepEqual([noticesOf(null), noticesOf({ notices: 'x' })], [[], []]);
  const drawn = renderToStaticMarkup(<Notices passedOver notices={['A timer of “<b>\u202e” waits: on hold.', 'two', 'three']} />);
  assert.ok(drawn.includes(PASSED_OVER) && !drawn.includes('<b>') && !drawn.includes('\u202e') && drawn.includes('2 more'), drawn);
  assert.equal(renderToStaticMarkup(<Notices passedOver={false} notices={[]} />), '');
});

// ---- The whole window ----

class Gate { go: () => void = () => {}; readonly wait = new Promise<void>((r) => { this.go = r; }); }
type Call = { cmd: string; args: Record<string, unknown> };
const line = (id: string, name: string) => ({ key: `h1/${id}`, hash: 'h1', project: id, kind: 'project', name, under: null, waiting: 0, status: null, reason: null, running: true });

/** `readOnly`: the daemon's word for `m-${name}`; `grants`: what the key holds. */
async function mounted(opts: { readOnly?: string | null; grants?: string[]; passed?: boolean; old?: boolean; screen?: string } = {}) {
  const doc = installDom();
  const store = new Map<string, string>();
  const g = globalThis as unknown as { window: Record<string, unknown>; localStorage?: unknown };
  void store;
  const calls: Call[] = [];
  const handlers = new Map<string, (e: { payload: unknown }) => void>();
  const callbacks = new Map<number, (e: { payload: unknown }) => void>();
  const gates = new Map<string, Gate>();
  const hold = (k: string) => { const x = new Gate(); gates.set(k, x); return x; };
  const world = { shown: '', pick: 0, grants: opts.grants ?? ['read', 'control', 'private'], readOnly: opts.readOnly ?? null as string | null, notices: [] as string[], drawn: '', gone: '' };
  const attached = () => ({ connected: true, detail: '', paired: 'app-0a1b2c', grants: world.grants, methods: ['task.submit', 'owed.list', 'missions.list', 'session.new', 'history.timeline', 'handoff.list', 'handoff.get', 'handoff.resume', 'session.context', 'notes.get', 'mission.open'] });
  const nameOf = (p: unknown) => (p === B ? 'beacon' : 'atlas');
  const read = async (what: string, arg: Record<string, unknown>): Promise<unknown> => {
    const name = nameOf(arg.project_id);
    await gates.get(`${what}:${name}`)?.wait;
    if (what === 'timeline') return page([chapter(`m-${name}`, opts.old ? undefined : arg.project_id as string), chapter('m-old', opts.old ? undefined : null)], [stone(`m-${name}`, 3, `Merge of ${name}`), stone('m-old', 1, 'Merge of nobody')]);
    if (what === 'handoffs') return { mission_id: arg.mission ?? null, held: false, handoffs: [{ handoff_id: `ho_host_${name.padEnd(8, '0')}`, host: 'codex', at: at(2), size_bytes: 900 }] };
    if (what === 'handoff') return { handoff: { handoff_id: arg.id, host: 'codex', taint: 'external_untrusted', target_agent: 'builder', runs_as: 'builder', falls_back: false, body: `carry on in ${name}`, payload_blake3: H } };
    if (what === 'missions') return { mission_id: arg.mission ?? null, session_id: arg.mission ? 's1' : null, session_blake3: arg.mission ? H : null, missions: [{ mission_id: `m-${name}`, last_active: at(1), open: true, held: false, current: !!arg.mission, mission_blake3: H, project_id: arg.project_id }, { mission_id: 'm-old', last_active: at(1), open: true, held: false, current: false, mission_blake3: H, project_id: null }] };
    throw new Error('not served here');
  };
  const answer = async (cmd: string, args: Record<string, unknown>): Promise<unknown> => {
    if (cmd === 'plugin:event|listen') { handlers.set(args.event as string, callbacks.get(args.handler as number)!); return 1; }
    if (cmd === 'plugin:event|unlisten') return null;
    if (cmd === 'info') return fixtureInfo();
    if (cmd === 'conn') return world.shown ? attached() : { connected: false, detail: 'No project is open' };
    if (cmd === 'projects') return { lines: [line(A, 'atlas'), line(B, 'beacon')], more: 0, last: { key: `h1/${A}`, name: 'atlas' }, held: !world.shown, current: null, program: { installed: true, bundled: null } };
    if (cmd === 'open_project') {
      const project = (args.key as string).split('/')[1]!;
      await gates.get(`open:${nameOf(project)}`)?.wait;
      if (world.gone === project) return { refused: 'folder_missing', detail: 'gone' };
      const may = world.grants.includes('control');
      return { hash: 'h1', project, mission: may ? `m-${nameOf(project)}` : null, cards_only: false, unpaired: false, no_control: may ? null : 'app-0a1b2c', passed_over: !!opts.passed };
    }
    if (cmd === 'show_project') { world.pick = args.pick as number; world.shown = args.key as string; setTimeout(() => handlers.get('delphi://conn')?.({ payload: attached() }), 0); return true; }
    if (cmd === 'state') {
      const mission = args.mission as string;
      return { mission_id: mission, tasks: { t_0001: { id: 't_0001', flow: 'scout', prompt: `prompt of ${mission}`, status: 'done', started_ms: 1, ended_ms: 2 } }, agents: {}, nodes: {}, approvals: {}, councils: [], lines: [], read_only: world.readOnly, stop_all: world.readOnly === 'no_project' ? null : { project_id: mission === 'm-beacon' ? B : A, tasks: 0 } };
    }
    if (cmd === 'snapshot') return { events: [] };
    if (cmd === 'session') { const said = [...world.notices]; await gates.get(`session:${args.mission as string}`)?.wait; return { mission_id: args.mission, interactive_agents: [], notices: said }; }
    if (cmd === 'work_read') return read(args.what as string, args.arg as Record<string, unknown>);
    if (cmd === 'work_act') { await gates.get('act')?.wait; return {}; }
    if (cmd === 'approvals') return [];
    if (cmd === 'daemons') return { held: false, current: null, app_version: '0.7.6', daemons: [] };
    if (cmd === 'needs') return { cards: 0, not_checked: 0 };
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
  const settle = (ms = 60) => act(async () => { await new Promise((r) => setTimeout(r, ms)); });
  await act(async () => { root.render(<App />); });
  await settle(100);
  const press = async (text: string) => { const b = find(host, (e) => e.tagName === 'button' && e.textContent.trim() === text); assert.ok(b, `${text}: ${html(host).slice(0, 3000)}`); await act(async () => { click(b!); }); await settle(); };
  const screen = async (name: string) => { const b = find(host, (e) => e.tagName === 'button' && e.className.includes('nav') && e.textContent.trim().startsWith(name)) ?? find(host, (e) => e.tagName === 'button' && e.textContent.trim().startsWith(name)); assert.ok(b, name); await act(async () => { click(b!); }); await settle(); };
  const pick = async (name: string) => {
    const where = find(host, (e) => e.className === 'where-btn')!;
    Object.assign(where, { getBoundingClientRect: () => ({ bottom: 41, right: 1000 }) });
    await act(async () => { click(where); });
    await settle(20);
    const row = find(host, (e) => e.className === 'ws-opt' && e.textContent.includes(name))!;
    await act(async () => { click(row); });
    await settle(100);
  };
  const emit = async (name: string, payload: unknown) => { await act(async () => { handlers.get(name)?.({ payload }); }); await settle(); };
  const reads = (what: string) => calls.filter((c) => c.cmd === 'work_read' && c.args.what === what).map((c) => c.args.arg as Record<string, unknown>);
  const stop = async () => { for (const x of gates.values()) x.go(); await settle(10); await act(async () => { root.unmount(); }); await settle(10); host.parentNode?.removeChild(host); delete g.window.__TAURI_INTERNALS__; };
  return { host, calls, world, hold, settle, press, screen, pick, emit, reads, stop, attached, text: () => host.textContent, box: () => find(host, (e) => e.tagName === 'textarea') };
}

test('spec 138b AC-A10-7: History is the open project\'s, then "No project"; a pick reads the next one\'s, and a late answer is not drawn', async () => {
  const w = await mounted();
  await w.screen('History');
  assert.deepEqual(w.reads('timeline').at(-1), { mission: 'm-atlas', project_id: A, zoom: 'day' });
  const t = w.text();
  assert.ok(t.indexOf('Merge of atlas') > 0 && t.indexOf('Merge of atlas') < t.indexOf('No project') && t.indexOf('No project') < t.indexOf('Merge of nobody'), t);
  const late = w.hold('timeline:atlas');
  await w.press('Week');
  await w.pick('beacon');
  late.go();
  await w.settle();
  assert.deepEqual(w.reads('timeline').at(-1)!.project_id, B);
  assert.ok(w.text().includes('Merge of beacon') && !w.text().includes('Merge of atlas'));
  await w.stop();
});

test('spec 138b AC-A10-7: a Delphi that lists every project\'s history is not drawn as one project\'s', async () => {
  const w = await mounted({ old: true });
  await w.screen('History');
  assert.match(w.text(), /must be updated to show one project’s history/);
  assert.ok(!w.text().includes('Merge of'));
  await w.stop();
});

test('spec 138b §21.2 items 4 and 7: in place of the composer, the daemon\'s reason, and a way to the project\'s own conversation', async () => {
  for (const [why, words] of [['no_project', NO_PROJECT_WORDS], ['outside_app', OUTSIDE_WORDS]] as const) {
    const w = await mounted({ readOnly: why });
    await w.screen('Chat');
    assert.ok(w.text().includes(words) && !w.box(), `${why}: ${w.text()}`);
    assert.ok(!byText(w.host, 'button', 'New Council'), 'a Council is started from the composer');
    // Its lists stay the open project's.
    await w.screen('History');
    assert.deepEqual(w.reads('handoffs').at(-1), why === 'no_project' ? { project_id: A } : { mission: 'm-atlas', project_id: A });
    await w.screen('Chat');
    w.world.readOnly = null;
    await w.press('Open this project’s conversation');
    await w.settle(100);
    assert.deepEqual(w.calls.filter((c) => c.cmd === 'open_project').at(-1)!.args, { key: `h1/${A}`, start: false });
    assert.ok(w.box() && !w.text().includes(words), 'the project\'s own conversation takes work again');
    await w.stop();
  }
});

test('spec 138b AC-A10-4: a key without `control` reads the project\'s History with the project alone, and each other place says which permission is off', async () => {
  const w = await mounted({ grants: ['read'] });
  assert.match(w.text(), /Merge of atlas/, 'the window shows History by itself');
  assert.deepEqual([w.reads('timeline').at(-1), w.reads('handoffs').at(-1)], [{ project_id: A, zoom: 'day' }, { project_id: A }]);
  assert.match(w.text(), /its permission “Send, pause and stop work” is off/);
  assert.ok(w.text().includes("delphi app grant 'app-0a1b2c' control"));
  assert.ok(!w.calls.some((c) => c.cmd === 'state' || c.cmd === 'privy' || c.cmd === 'request' || c.cmd === 'work_act'), 'no conversation is read, and nothing is asked for');
  await w.screen('Chat');
  assert.ok(!w.box() && w.text().includes("delphi app grant 'app-0a1b2c' control"));
  await w.press('Show its History');
  assert.match(w.text(), /Merge of atlas/);
  // The command was run: Try again opens the project as one that may be worked in.
  w.world.grants = ['read', 'control'];
  await w.press('Try again');
  await w.settle(100);
  await w.screen('Chat');
  assert.ok(w.box(), w.text());
  await w.stop();
});

test('spec 138b §21.2 item 2: a permission taken away while the project is open leaves it for reading once the connection is back', async () => {
  const w = await mounted();
  w.world.grants = ['read'];
  await w.emit('delphi://conn', { connected: false, detail: 'Reconnecting to Delphi…' });
  await w.emit('delphi://conn', { ...w.attached(), epoch: 7 });
  await w.settle(150);
  assert.match(w.text(), /its permission “Send, pause and stop work” is off/);
  assert.match(w.text(), /Merge of atlas/);
  await w.stop();
});

test('spec 138b §21.2 item 2: a permission that changes while another project is opening does not take that pick away; if it fails, the open one is read', async () => {
  for (const fails of [false, true]) {
    const w = await mounted();
    const slow = w.hold('open:beacon');
    await w.pick('beacon');
    w.world.grants = ['read'];
    await w.emit('delphi://conn', { connected: false, detail: 'Reconnecting to Delphi…' });
    await w.emit('delphi://conn', { ...w.attached(), epoch: 7 });
    if (fails) w.world.gone = B;
    slow.go();
    await w.settle(200);
    await w.screen('History');
    assert.equal(w.reads('timeline').at(-1)!.project_id, fails ? A : B);
    assert.ok(w.text().includes("delphi app grant 'app-0a1b2c' control"), w.text());
    if (fails) assert.ok(find(w.host, (e) => e.className.includes('open-strip') && e.textContent.includes('beacon')), 'why the pick failed stays');
    await w.stop();
  }
});

test('spec 138b §21.2 item 6: the missions are the project\'s, then those of no project; the handoffs are the project\'s', async () => {
  const w = await mounted();
  await w.screen('History');
  await w.press('Mission details');
  const t = w.text();
  assert.deepEqual(w.reads('missions').at(-1), { mission: 'm-atlas', project_id: A });
  assert.ok(t.indexOf('m-atlas') < t.indexOf('No project') && t.indexOf('No project') < t.indexOf('m-old'), t);
  await w.press('‹ History');
  await w.press('Open to resume');
  await w.settle();
  assert.ok(w.text().includes('carry on in atlas') && find(w.host, (e) => e.tagName === 'button' && e.textContent === 'Resume in this mission'));
  await w.stop();
  const ro = await mounted({ readOnly: 'no_project' });
  await ro.screen('History');
  await ro.press('Open to resume');
  await ro.settle();
  assert.deepEqual(ro.reads('handoff').at(-1), { id: 'ho_host_atlas000', project_id: A });
  assert.ok(ro.text().includes(NO_PROJECT_WORDS) && !find(ro.host, (e) => e.tagName === 'button' && e.textContent === 'Resume in this mission'));
  await ro.stop();
});

test('spec 138b §21.2 item 4: a conversation reopened just before another pick answers late, and the picked project keeps its own', async () => {
  for (const late of [false, true]) {
    const w = await mounted();
    await w.screen('History');
    await w.press('Mission details');
    await w.press('Choose');
    await w.settle(700);
    const answer = w.hold('act');
    await w.press('Reopen this mission here');
    assert.equal(w.calls.filter((c) => c.cmd === 'work_act').length, 1);
    if (late) await w.pick('beacon');
    w.calls.length = 0;
    answer.go();
    await w.settle(100);
    const asked = w.calls.filter((c) => c.cmd === 'state').map((c) => c.args.mission);
    assert.equal(asked.includes('m-old'), !late, late ? 'the new project reads no conversation of the last one' : 'the window follows it');
    await w.stop();
  }
});

test('spec 138b §23.1 item 3 and §23.2: the notices are drawn, read again when a timer\'s wait begins or ends, and never the last project\'s', async () => {
  const w = await mounted({ passed: true });
  assert.ok(w.text().includes(PASSED_OVER));
  const said = 'A timer of “atlas” waits: this project is on hold.';
  w.world.notices = [said];
  await w.emit('delphi://events', { daemon: 'h1', events: [{ type: 'daemon.notice', mission_id: 'm-elsewhere', timestamp: at(0), payload: { cause: 'timer_waits' } }] });
  assert.ok(w.text().includes(said));
  await act(async () => { click(find(w.host, (e) => e.tagName === 'button' && (e.getAttribute('aria-label') ?? '').includes(PASSED_OVER))!); });
  assert.ok(!w.text().includes(PASSED_OVER) && w.text().includes(said));
  w.world.notices = [];
  await w.emit('delphi://events', { daemon: 'h1', events: [{ type: 'timer.fired', mission_id: 'm-elsewhere', timestamp: at(0), payload: {} }] });
  assert.ok(!w.text().includes(said), 'it fired');
  // One read for the last project that answers after a pick is not drawn.
  w.world.notices = ['of the last project'];
  const late = w.hold('session:m-atlas');
  await w.emit('delphi://events', { daemon: 'h1', events: [{ type: 'daemon.notice', mission_id: 'm-atlas', timestamp: at(0), payload: {} }] });
  w.world.notices = [];
  await w.pick('beacon');
  late.go();
  await w.settle();
  assert.ok(!w.text().includes('of the last project'));
  assert.ok(all(w.host, (e) => e.className === 'notices').length <= 1);
  await w.stop();
});
