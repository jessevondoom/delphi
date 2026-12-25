// Spec 151 §18.2 (slice S12f, AC-A6-19): the Status column of Settings' first page. The lines `delphi connect <host> --status` prints are
// reduced to a tag by the native side, whose tests read them from the source (`src-tauri/src/work.rs`); here, what the window draws of
// that answer, and when it asks. Every answer is made up.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { connectCommand, STATUS_WORDS, statusHint, statusOf, UNKNOWN, type Status } from '../src/connect.ts';
import { DEFAULTS } from '../src/prefs.ts';
import type { Conn } from '../src/types.ts';
import { all, click, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
(doc as unknown as { oninput: null }).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const HOSTS = ['claude-code', 'agy', 'copilot', 'codex', 'gemini'];
const every = (tag: string, missing: string[] = [], old: string[] = []) => ({ hosts: HOSTS.map((host) => ({ host, tag, missing, old })) });
const paired: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: [], epoch: 1 };

/** A bridge whose reads are answered by hand, in any order: `reads[n]` settles the n-th. */
function byHand(over: Record<string, unknown> = {}) {
  const reads: { ok: (v: unknown) => void; fail: (e: unknown) => void }[] = [];
  const bridge = inertBridge({ kind: 'app', session: async () => ({}), usage: async () => ({ rows: [] }), settings: async () => ({}), connectStatus: () => new Promise((ok, fail) => { reads.push({ ok, fail }); }), nonce: async () => 'n'.repeat(32), guardRearm: async () => 'm'.repeat(32), ...over } as unknown as Bridge);
  return { bridge, reads };
}
async function mount(bridge: Bridge | null, conn: Conn = paired) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const go = async (f: () => void) => { await act(async () => { f(); await sleep(1); }); };
  const render = (c: Conn) => go(() => { root.render(<Settings bridge={bridge} info={fixtureInfo()} conn={c} prefs={DEFAULTS} update={() => {}} tab="connectors" />); });
  await render(conn);
  /** The Status cell of each row, without the words only a screen reader gets. */
  const cells = () => all(host as never, (e) => e.tagName === 'tr').slice(1).map((r) => (r.childNodes[5]!.childNodes[0] as unknown as { textContent: string }).textContent);
  const by = (label: string) => find(host as never, (e) => e.getAttribute('aria-label') === label);
  return { host, go, render, cells, by, focus: () => go(() => { dispatch((globalThis as unknown as { window: never }).window, 'focus'); }), refresh: () => go(() => click(by('Refresh status') as never)), unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}
const column = (word: string) => [...Array(5).fill(word), '—', '—', '—'];

test('specs/151 AC-A6-19: each tag has its words and a hint of this app, and the native side gives no other', () => {
  const native = readFileSync(new URL('../src-tauri/src/work.rs', import.meta.url), 'utf8');
  const from = native.indexOf('fn tag_of(');
  const tagOf = native.slice(from, native.indexOf('    (tag, missing, old)\n', from));
  assert.deepEqual([...tagOf.matchAll(/^\s+"(\w+)"$/gm)].map((m) => m[1]).sort(), Object.keys(STATUS_WORDS).filter((t) => t !== 'unknown').sort());
  assert.deepEqual(Object.values(STATUS_WORDS), ['Connected', 'Out of date', 'Partly set up', 'Not connected', 'Not compatible', 'Not known']);
  assert.ok(native.includes('if plugin { ["plugin", "launch"] } else { ["server", "section"] }'));
  for (const p of ['plugin', 'launch', 'server', 'section']) assert.notEqual(statusOf(every('partly', [p]), 'agy'), UNKNOWN, p);
  assert.equal(statusHint(statusOf(every('partly', ['section'], ['server']), 'agy')), "Missing: Delphi's instructions. Out of date: the Delphi server.");
  assert.equal(statusHint(statusOf(every('none', ['plugin']), 'copilot')), 'Missing or turned off: the Delphi plugin.');
  for (const tag of Object.keys(STATUS_WORDS) as Status['tag'][]) assert.ok(statusHint({ tag, missing: [], old: [] }) && !/daemon/i.test(statusHint({ tag, missing: [], old: [] })));
});

test('specs/151 AC-A6-19: an answer of another shape is not known', () => {
  const good = every('connected');
  assert.deepEqual(statusOf(good, 'agy'), { tag: 'connected', missing: [], old: [] });
  for (const bad of [null, 'x', {}, { hosts: 'x' }, { hosts: [null] }, { ...good, from_cache: true }, { hosts: [...good.hosts, ...good.hosts] }, every('toString'), every('Connected'), every('partly', ['constructor']), every('partly', ['/Users/me/x']), { hosts: [{ host: 'agy', tag: 'connected' }] }]) assert.equal(statusOf(bad, 'agy'), UNKNOWN, JSON.stringify(bad));
  assert.equal(statusOf(good, 'vim'), UNKNOWN);
});

test('specs/151 AC-A6-19: "Checking…" at first, then a tag for each tool and a dash for the endpoints; no text of the answer is drawn', async () => {
  const f = byHand();
  const m = await mount(f.bridge);
  try {
    assert.deepEqual(all(m.host as never, (e) => e.tagName === 'th').map((e) => e.childNodes[0]!.textContent.trim()), ['CLI / Endpoint', 'Host', 'Seat', 'Bridged', 'Quota source ◆', 'Status', 'Connect']);
    assert.deepEqual(m.cells(), column('Checking…'));
    const answer = every('connected') as { hosts: Record<string, unknown>[] };
    Object.assign(answer.hosts[1]!, { tag: 'old', old: ['server'], output: 'SECRET /Users/me' });
    Object.assign(answer.hosts[2]!, { tag: 'SECRET /Users/me' });
    Object.assign(answer.hosts[3]!, { tag: 'none', missing: ['server', 'section'] });
    Object.assign(answer.hosts[4]!, { tag: 'partly', missing: ['SECRET'] });
    await m.go(() => f.reads[0]!.ok(answer));
    assert.deepEqual(m.cells(), ['Connected', 'Out of date', 'Not connected', 'Not known', 'Not known', '—', '—', '—']);
    assert.ok(!/SECRET|Healthy/.test(html(m.host as never)));
    const tag = find(m.host as never, (e) => e.getAttribute('class') === 'tag amber')!;
    assert.equal(tag.getAttribute('title'), 'Out of date: the Delphi server.');
    assert.equal(tag.parentNode!.textContent, 'Out of date. Out of date: the Delphi server.', 'the hint is also said to a screen reader');
    assert.ok(m.host.textContent.includes("Status shows whether Delphi's tools are set up in that program on this computer, not whether it is signed in or has quota left."));
  } finally { await m.unmount(); }
});

test('specs/151 AC-A6-19: a failure, no permission and no connection are "Not known"; nothing is asked without a paired connection', async () => {
  const f = byHand();
  const m = await mount(f.bridge);
  try {
    await m.go(() => f.reads[0]!.fail(new Error('the daemon refused: SECRET /Users/me')));
    assert.deepEqual(m.cells(), column('Not known'));
    assert.ok(!html(m.host as never).includes('SECRET'));
    // A later failure takes an earlier answer away: it may no longer be so.
    await m.refresh();
    await m.go(() => f.reads[1]!.ok(every('connected')));
    assert.deepEqual(m.cells(), column('Connected'));
    await m.refresh();
    assert.deepEqual(m.cells(), column('Connected'), 'a later read does not blank the column');
    await m.go(() => f.reads[2]!.fail(new Error('x')));
    assert.deepEqual(m.cells(), column('Not known'));
    for (const c of [{ ...paired, connected: false }, { ...paired, paired: null }]) {
      await m.render(c);
      await m.focus();
      await m.refresh();
      assert.deepEqual(m.cells(), column('Not known'));
    }
    assert.equal(f.reads.length, 3);
  } finally { await m.unmount(); }
  const none = await mount(null);
  try { assert.deepEqual(none.cells(), column('Not known')); } finally { await none.unmount(); }
});

test('specs/151 AC-A6-19: a late answer to an older read changes nothing', async () => {
  const f = byHand();
  const m = await mount(f.bridge);
  try {
    await m.render({ ...paired, epoch: 2 });
    assert.equal(f.reads.length, 2, 'a new connection is read at once');
    await m.go(() => f.reads[0]!.ok(every('connected')));
    assert.deepEqual(m.cells(), column('Checking…'));
    await m.go(() => f.reads[1]!.ok(every('old', [], ['server'])));
    await m.go(() => f.reads[0]!.ok(every('connected')));
    assert.deepEqual(m.cells(), column('Out of date'));
  } finally { await m.unmount(); }
});

test('specs/151 §18.2 item 5: a focus that flickers starts one read and at most one more; nothing is read after the page closes', async () => {
  const f = byHand();
  const m = await mount(f.bridge);
  try {
    for (let i = 0; i < 20; i++) await m.focus();
    await m.refresh();
    assert.equal(f.reads.length, 1, 'no read beside the one that runs');
    await m.go(() => f.reads[0]!.ok(every('none', ['server', 'section'])));
    assert.equal(f.reads.length, 2, 'one more, for what changed since');
    await m.go(() => f.reads[1]!.ok(every('connected')));
    assert.deepEqual([f.reads.length, m.cells()], [2, column('Connected')]);
    await m.focus();
    assert.equal(f.reads.length, 3, 'a focus with nothing running reads');
    await m.focus();
  } finally { await m.unmount(); }
  f.reads[2]!.ok(every('connected'));
  await sleep(5);
  await m.focus();
  assert.equal(f.reads.length, 3);
});

test('specs/151 §18.2 items 1 and 5: no answer in 10 seconds is "Not known", its late answer is not drawn, and no read follows by itself', async () => {
  const real = globalThis.setTimeout;
  const asked: number[] = [];
  globalThis.setTimeout = ((fn: () => void, ms?: number, ...a: unknown[]) => { if (ms === 10_000) asked.push(ms); return real(fn, ms === 10_000 ? 40 : ms, ...(a as [])); }) as typeof setTimeout;
  const f = byHand();
  const m = await mount(f.bridge);
  try {
    await m.focus();
    await act(async () => { await sleep(120); });
    assert.deepEqual([m.cells(), f.reads.length, asked.length], [column('Not known'), 1, 1]);
    await m.go(() => f.reads[0]!.ok(every('connected')));
    assert.deepEqual(m.cells(), column('Not known'));
    await m.refresh();
    await m.go(() => f.reads[1]!.ok(every('connected')));
    await act(async () => { await sleep(120); });
    assert.deepEqual([m.cells(), f.reads.length], [column('Connected'), 2]);
  } finally { globalThis.setTimeout = real; await m.unmount(); }
});

test('specs/151 §18.2 item 5: the end of a Connect run is read anew, whether it worked or not; opening the card and its plan are not', async () => {
  for (const ends of ['ok', 'fails']) {
    const f = byHand({
      connectPlan: async (host: string, action: 'connect') => ({ host, action, command: connectCommand(host, action), plan: 'would connect', plan_blake3: 'c'.repeat(64), phrase: `${action} ${host}` }),
      connectRun: async () => { if (ends === 'fails') throw new Error('lost'); return { ok: true, output: 'would connect\nwrote /x' }; },
    });
    const m = await mount(f.bridge);
    try {
      await m.go(() => f.reads[0]!.ok(every('none', ['server', 'section'])));
      await m.go(() => click(m.by('Connect codex…') as never));
      const phrase = find(m.host as never, (e) => e.tagName === 'input' && !e.getAttribute('aria-label'));
      await m.go(() => { Object.assign(phrase as object, { value: 'connect codex' }); dispatch(phrase as never, 'input'); });
      await act(async () => { await sleep(700); });
      assert.equal(f.reads.length, 1);
      await m.go(() => click(find(m.host as never, (e) => e.tagName === 'button' && e.textContent === 'Run') as never));
      assert.equal(f.reads.length, 2, ends);
      await m.go(() => f.reads[1]!.ok(every('connected')));
      assert.deepEqual(m.cells(), column('Connected'));
    } finally { await m.unmount(); }
  }
});

test('specs/151 AC-A6-19: the status is asked for in one place, with a read that names no host and cannot write', () => {
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
  assert.equal([...src('screens/Connectors.tsx').matchAll(/connectStatus!\(/g)].length, 1);
  assert.ok(!/setInterval/.test(src('screens/Connectors.tsx')));
  assert.match(src('bridge-app.ts'), /connectStatus: \(\) => invoke<unknown>\('work_read', \{ what: 'connect_status', arg: \{\} \}\)/);
});
