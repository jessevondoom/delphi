// Spec 138b §2.2 P6 (AC-2, AC-10, AC-17, AC-18, AC-24) and the red-team read of #1129 (P0-2, P1 a, b, e, f, g): the restart banner,
// mounted with `react-dom/client` in a small DOM (test/mount-dom.ts). A fake bridge answers its reads and records every call; the tests
// resolve a snapshot, deliver events, click each control and inspect what was sent. It never acts on its own; Resume sends exactly the
// task ids drawn with the daemon's hash, all of them or none; no row or button moves on first load, on a refresh or after an act.
// No app timers (the operator's decision of 2026-12-11). Positions are tree paths and the slot's reserved height: there is no layout
// engine here.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { bannerCursor, bannerOf, CUT, RESUME_MAX, refusalOf, resumeArg } from '../src/restart.ts';
import type { Conn, Envelope } from '../src/types.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { all, byText, click, find, html, installDom, path, pointerInto, type Element } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { BANNER_HEIGHT, RestartBanner, restartWords } = await import('../src/screens/Restart.tsx');

const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const H2 = 'fedcba9876543210fedcba9876543210fedcba9876543210fedcba9876543210';
const GUARD_WAIT = 560;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const task = (n: number, action = 'continues from its last step') => ({ task_id: `t_${String(n).padStart(4, '0')}`, role: 'builder', action });
const snap = (tasks: unknown[], hash = H, extra: Record<string, unknown> = {}) => ({ mission_id: 'm-tides', recovery: { recovery_blake3: hash, paused: false, tasks, ...extra } });
const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['recovery.resume', 'recovery.pause', 'session.snapshot'] };

type Call = { name: string; arg?: unknown };
/** A bridge whose `session()` answers with what `next` holds (or a pending read until `release`), and whose acts answer `actWith`. */
function fakeBridge() {
  const calls: Call[] = [];
  let next: unknown | Error = snap([task(1)]);
  let hold: Promise<void> | null = null;
  let release = () => {};
  let actWith: () => Promise<unknown> = async () => ({ ok: true });
  // A read answered synchronously when `fire` is called (a thenable, not a promise), so a test can commit its draw inside `flushSync`.
  let syncRead = false;
  let fireRead: ((v: unknown) => void) | null = null;
  let n = 0;
  const bridge = {
    kind: 'app',
    session: (() => {
      if (syncRead) {
        calls.push({ name: 'session' });
        return { then: (ok: (v: unknown) => void) => { fireRead = ok; } };
      }
      return (async () => {
      calls.push({ name: 'session' });
      if (hold) await hold;
      if (next instanceof Error) throw next;
      return structuredClone(next) as Record<string, unknown>;
      })();
    }) as unknown as () => Promise<Record<string, unknown>>,
    nonce: async (item: unknown) => { calls.push({ name: 'nonce', arg: item }); return `nonce-${++n}`; },
    guardRearm: async (item: unknown) => { calls.push({ name: 'guardRearm', arg: item }); return `nonce-${++n}`; },
    workAct: async (arg: unknown) => { calls.push({ name: 'workAct', arg }); return actWith(); },
  } as unknown as Bridge;
  return {
    bridge, calls,
    set: (v: unknown | Error) => { next = v; },
    pend: () => { hold = new Promise<void>((r) => { release = () => { hold = null; r(); }; }); },
    release: () => release(),
    actWith: (f: () => Promise<unknown>) => { actWith = f; },
    syncReads: (on: boolean) => { syncRead = on; },
    fire: (v: unknown) => { const ok = fireRead; fireRead = null; ok?.(structuredClone(v)); },
    acts: () => calls.filter((c) => c.name === 'workAct').map((c) => c.arg),
    reads: () => calls.filter((c) => c.name === 'session').length,
  };
}

/** Mount the banner in a view, with a row of the view below it, as the Work view and the Chat stream hold it. */
function mount(props: { bridge: Bridge | null; conn: Conn; mission: string; events?: Envelope[]; workspace?: string; steady?: { current: ((px: number) => boolean) | null } }, wrap = '') {
  const host = doc.createElement('div');
  if (wrap) host.setAttribute('class', wrap);
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const draw = (p: typeof props) => (
    <div className="view" data-view="work">
      <RestartBanner {...p} />
      <div className="row" data-row="below"><button type="button">a row of the view</button></div>
    </div>
  );
  return {
    host, root,
    render: async (p: typeof props) => { await act(async () => { root.render(draw(p)); }); },
    view: () => find(host, (e) => e.getAttribute('data-view') === 'work')!,
    slot: () => find(host, (e) => e.getAttribute('data-slot') === 'restart-banner')!,
    btn: (actName: string) => find(host, (e) => e.tagName === 'button' && e.getAttribute('data-act') === actName),
    below: () => byText(host, 'button', 'a row of the view')!,
    said: () => find(host, (e) => e.getAttribute('data-area') === 'said')?.textContent ?? '',
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}

/** Where every task row and button of the banner, and the view's row below it, is drawn; and the slot's reserved height. */
function layout(m: ReturnType<typeof mount>) {
  const slot = m.slot();
  const rows = all(slot, (e) => !!e.getAttribute('data-task')).map((e) => [e.getAttribute('data-task'), path(m.host, e).join('.')]);
  const buttons = all(slot, (e) => e.tagName === 'button' && ['resume', 'pause'].includes(e.getAttribute('data-act') ?? '')).map((e) => [e.getAttribute('data-act'), path(m.host, e).join('.')]);
  return { height: slot.style.height, below: path(m.host, m.below()).join('.'), rows, buttons };
}

const flush = async () => { await act(async () => { await sleep(0); }); };
const press = async (el: Element | null) => { assert.ok(el, 'the control is drawn'); await act(async () => { click(el); await sleep(0); }); };

test('spec 138b AC-10 and AC-18 mounted: nothing acts on a read or an event; no row or button moves on first load, on a refresh or after an act', async () => {
  const f = fakeBridge();
  f.pend();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides', events: [] });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [] });
  // First load: the slot's space is reserved before the read answers.
  assert.equal(m.slot().getAttribute('data-state'), 'reserved');
  assert.equal(m.slot().style.height, `${BANNER_HEIGHT}px`);
  const before = path(m.host, m.below()).join('.');
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  assert.equal(m.slot().getAttribute('data-state'), 'shown');
  const first = layout(m);
  assert.deepEqual([first.height, first.below], [`${BANNER_HEIGHT}px`, before], 'the view below did not move when the banner was drawn');
  assert.deepEqual(first.rows.map((r) => r[0]), ['t_0001']);
  assert.ok(m.slot().textContent.includes('continues from its last step'), 'the planned action is drawn');
  assert.deepEqual(f.acts(), [], 'no act on a read');
  // A refresh: an event arrives (by its cursor, not by a count), the banner is read again; still no act, nothing moved.
  const reads = f.reads();
  f.set(snap([task(1, 'continues from its last step')], H));
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [{ type: 'task.failed', seq: 7, timestamp: 't', payload: {} }] });
  await flush();
  assert.equal(f.reads(), reads + 1, 'read again on the event');
  assert.deepEqual(layout(m), first, 'a refresh moves nothing');
  assert.deepEqual(f.acts(), [], 'no act on an event');
  // Click Resume once the guard has stood 500 ms: exactly the ids drawn and the daemon's hash, with the banner's nonce.
  await act(async () => { await sleep(GUARD_WAIT); });
  f.set(snap([]));
  const issued = f.calls.filter((c) => c.name === 'nonce' || c.name === 'guardRearm').length;
  assert.ok(issued >= 1);
  await press(m.btn('resume'));
  await flush();
  assert.deepEqual(f.acts(), [{ act: 'recovery_resume', mission_id: 'm-tides', payload_blake3: H, task_ids: ['t_0001'], nonce: `nonce-${issued}` }], 'the last nonce issued for the banner drawn');
  assert.match(m.said(), /Resumed/);
  const after = layout(m);
  assert.deepEqual([after.height, after.below, after.buttons], [first.height, first.below, first.buttons], 'after the act the buttons and the view stay where they were');
  assert.match(m.slot().textContent, /Nothing waits any more/);
  await m.unmount();
});

test('spec 138b AC-24 mounted: a cut list refuses Resume; Show all, 500 ms, then the exact ids are sent', async () => {
  const f = fakeBridge();
  const six = [1, 2, 3, 4, 5, 6].map((n) => task(n));
  f.set(snap(six));
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, CUT, 'cut');
  const at = layout(m);
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'refused while cut');
  assert.match(m.said(), /Show all/);
  await press(m.btn('show-all'));
  assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, 6, 'every task drawn, in the bounded list');
  assert.deepEqual([layout(m).height, layout(m).below, layout(m).buttons], [at.height, at.below, at.buttons], 'Show all moves nothing outside the list');
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'not before the guard has stood 500 ms again');
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  const sent = f.acts() as { task_ids: string[]; payload_blake3: string; act: string }[];
  assert.equal(sent.length, 1);
  assert.deepEqual([sent[0]!.act, sent[0]!.payload_blake3, sent[0]!.task_ids], ['recovery_resume', H, six.map((t) => t.task_id)]);
  await m.unmount();
});

test('spec 138b AC-2 and P1 (a) mounted: Leave paused is sent without a nonce, no seat is named (138a AC-10); an older daemon says update', async () => {
  const f = fakeBridge();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  assert.doesNotMatch(m.said(), /driver seat|Drive here/);
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('pause'));
  assert.deepEqual(f.acts(), [{ act: 'recovery_pause', mission_id: 'm-tides' }], 'Leave paused, bound to the mission drawn, without a nonce');
  await m.unmount();
  // Method availability before grant wording: a daemon without the method says "update", whatever the key holds.
  const old: Conn = { ...conn, grants: ['read'], methods: undefined };
  assert.match(restartWords(old, 'app', 'recovery.pause'), /must be updated/);
  assert.match(restartWords({ ...conn, methods: ['session.snapshot'] }, 'app', 'recovery.pause'), /must be updated/);
  assert.match(restartWords({ ...conn, grants: ['read'] }, 'app', 'recovery.pause'), /does not hold `control`/);
  assert.equal(restartWords(conn, 'app', 'recovery.resume'), '', 'spec 138a AC-10: Resume needs no seat');
});

test('spec 138b P1 (b) mounted: a change of mission, connection or workspace, or a failed read, disarms both answers at once', async () => {
  const f = fakeBridge();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides', workspace: 'w1' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', workspace: 'w1' });
  await flush();
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'armed');
  for (const p of [{ mission: 'm-other' }, { workspace: 'w2' }, { conn: { ...conn, connected: false } }]) {
    f.pend();
    await m.render({ bridge: f.bridge, conn, mission: 'm-tides', workspace: 'w1', ...p });
    // In the very draw of the change: no task of the old scope is drawn, and both answers are off.
    assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, 0, JSON.stringify(p));
    for (const b of ['resume', 'pause']) {
      const el = m.btn(b);
      assert.ok(!el || el.getAttribute('disabled') !== null || el.getAttribute('aria-disabled') === 'true', `${b} off after ${JSON.stringify(p)}`);
      if (el) await press(el);
    }
    assert.deepEqual(f.acts(), [], `nothing sent after ${JSON.stringify(p)}`);
    await act(async () => { f.release(); await sleep(0); });
    await m.render({ bridge: f.bridge, conn, mission: 'm-tides', workspace: 'w1' });
    await flush();
  }
  // A read that fails is shown, and nothing is armed.
  f.set(new Error('the daemon refused (-32000): no such mission'));
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', workspace: 'w1', events: [{ type: 'session.started', seq: 9, timestamp: 't', payload: {} }] });
  await flush();
  assert.match(m.said(), /could not be read: the daemon refused \(-32000\): no such mission/);
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  await press(m.btn('pause'));
  assert.deepEqual(f.acts(), [], 'nothing sent on a failed read');
  await m.unmount();
});

test('spec 138b P1 (f) mounted: more than RESUME_MAX tasks offer no Resume that would send them', async () => {
  const f = fakeBridge();
  f.set(snap(Array.from({ length: RESUME_MAX + 1 }, (_, i) => task(i + 1))));
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  assert.match(m.said(), /More than 64 tasks wait: resume them at a terminal/);
  await press(m.btn('show-all'));
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), []);
  assert.ok(!f.calls.some((c) => c.name === 'nonce'), 'no nonce for it either');
  await m.unmount();
});

test('spec 138b AC-18 mounted: with the pointer on the list, rows hold their places, a new one waits, and Resume is off until the list is the one read', async () => {
  const f = fakeBridge();
  f.set(snap([task(1), task(2)]));
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  const list = find(m.slot(), (e) => e.getAttribute('data-area') === 'tasks')!;
  await act(async () => { pointerInto(list, doc.body); });
  f.set(snap([task(3), task(1), task(2)], H2));
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [{ type: 'task.created', seq: 3, timestamp: 't', payload: {} }] });
  await flush();
  assert.deepEqual(all(m.slot(), (e) => !!e.getAttribute('data-task')).map((e) => e.getAttribute('data-task')), ['t_0001', 't_0002'], 'held in place');
  assert.ok(m.btn('show-new'), '1 new: show');
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'not while the list drawn is not the list read');
  await press(m.btn('show-new'));
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  assert.deepEqual((f.acts()[0] as { task_ids: string[]; payload_blake3: string }).task_ids, ['t_0003', 't_0001', 't_0002']);
  assert.equal((f.acts()[0] as { payload_blake3: string }).payload_blake3, H2);
  await m.unmount();
});

test('spec 138b AC-18 mounted: with nothing waiting the reserved slot gives its space back only when the pointer has left the view', async () => {
  const f = fakeBridge();
  f.set({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [] } });
  f.pend();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await act(async () => { pointerInto(m.below(), doc.body); });
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  assert.equal(m.slot().getAttribute('data-state'), 'reserved', 'held while the pointer is over the view');
  await act(async () => { pointerInto(doc.body, m.below()); });
  await flush();
  assert.equal(m.slot().getAttribute('data-state'), null, 'empty');
  assert.ok(!m.slot().style.height, 'no height kept');
  await m.unmount();
});

test('spec 138b AC-18 mounted: in a view that keeps its rows in place the empty slot goes at once, though the pointer is over it', async () => {
  const f = fakeBridge();
  f.set({ mission_id: 'm-tides', recovery: { recovery_blake3: H, tasks: [] } });
  f.pend();
  const asked: number[] = [];
  const steady = { current: (px: number) => { asked.push(px); return true; } };
  const p = { bridge: f.bridge, conn, mission: 'm-tides', steady };
  const m = mount(p);
  await m.render(p);
  await act(async () => { pointerInto(m.below(), doc.body); });
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  assert.equal(m.slot().getAttribute('data-state'), null, 'empty, with the pointer still over the view');
  assert.ok(asked.length && asked.every((px) => px === BANNER_HEIGHT));
  // A reconnect with nothing waiting takes no space again, and a failed read is one line, never an empty banner.
  f.pend();
  await m.render({ ...p, conn: { ...conn, epoch: 2 } });
  assert.equal(m.slot().getAttribute('data-state'), null, 'no space while the new connection is read');
  f.set(new Error('not connected to the daemon'));
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  assert.ok(!m.slot().style.height, 'no height kept for a failed read');
  assert.equal(m.btn('resume'), null, 'no dead buttons');
  await m.unmount();
});

test('spec 138b P6 mounted: once answered, the banner gives its space back a second after the click and keeps what it did as one line', async () => {
  const f = fakeBridge();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  await act(async () => { await sleep(GUARD_WAIT); });
  f.set(snap([]));
  await press(m.btn('resume'));
  await flush();
  assert.equal(m.slot().style.height, `${BANNER_HEIGHT}px`, 'held just after the click');
  await act(async () => { await sleep(1100); });
  assert.ok(!m.slot().style.height, 'no height kept');
  assert.match(m.said(), /Resumed: the tasks continue/);
  await m.unmount();
});

test('spec 138b AC-22 mounted with reduce motion on: a hostile action and a hostile refusal are drawn inert, and nothing moves on its own', async () => {
  const f = fakeBridge();
  f.set(snap([task(1, HOSTILE)]));
  (globalThis as unknown as { window: Record<string, unknown> }).window.matchMedia = () => ({ matches: true, addEventListener() {}, removeEventListener() {} });
  f.actWith(async () => { throw new Error(`the daemon refused (-32000): ${HOSTILE}`); });
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' }, 'still');
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  assert.ok(bannerOf(snap([task(1, HOSTILE)])), 'the hostile action is within the drawn length');
  assertInert(html(m.slot()), 'the banner with a hostile action', false);
  await press(m.btn('show-all'));
  assertInert(html(m.slot()), 'the banner with a hostile action, in full', false);
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  await flush();
  assert.equal(f.acts().length, 1);
  const out = html(m.slot());
  assertInert(out, 'the banner with a hostile refusal');
  assert.ok(!all(m.slot(), (e) => /spin|pulse|blink|anim/.test(e.className)).length, 'no spinner or animation');
  await m.unmount();
});

test('spec 138b AC-18 mounted: an expanded list refreshed under the pointer stays expanded and in place; Resume is off at once and re-arms on the new list', async () => {
  const f = fakeBridge();
  const six = [1, 2, 3, 4, 5, 6].map((n) => task(n));
  f.set(snap(six));
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  await press(m.btn('show-all'));
  const rowOf = (id: string) => find(m.slot(), (e) => e.getAttribute('data-task') === id);
  const sixth = path(m.host, rowOf('t_0006')!).join('.');
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'armed on the whole list');
  const at = layout(m);
  // The pointer rests on task 6; a refresh changes one task's action, so the daemon's hash changes.
  await act(async () => { pointerInto(rowOf('t_0006')!, doc.body); });
  const changed = six.map((t, i) => (i === 2 ? { ...t, action: 'starts its step again' } : t));
  f.set(snap(changed, H2));
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [{ type: 'task.failed', seq: 11, timestamp: 't', payload: {} }] });
  await flush();
  assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, 6, 'not cut back to 4');
  assert.equal(path(m.host, rowOf('t_0006')!).join('.'), sixth, 'the row under the pointer is where it was');
  assert.deepEqual([layout(m).height, layout(m).below, layout(m).buttons], [at.height, at.below, at.buttons]);
  assert.ok(m.slot().textContent.includes('starts its step again'), 'the refreshed action is drawn');
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), 'true', 'Resume is off at once on the new hash');
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'nothing sent on the old banner');
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  const sent = f.acts() as { payload_blake3: string; task_ids: string[] }[];
  assert.deepEqual([sent.length, sent[0]?.payload_blake3, sent[0]?.task_ids], [1, H2, six.map((t) => t.task_id)], 'the new list, once drawn whole, with its own hash');
  await m.unmount();
});

test('spec 138b P1 (2) mounted: a reconnect to the same mission, key and workspace, and a key change, draw nothing stale and arm nothing until that read returns', async () => {
  const f = fakeBridge();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'armed');
  const off = async (why: string) => {
    assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, 0, `${why}: no stale row`);
    for (const b of ['resume', 'pause']) {
      const el = m.btn(b)!;
      assert.ok(el.getAttribute('disabled') !== null || el.getAttribute('aria-disabled') === 'true', `${why}: ${b} off`);
      await press(el);
    }
    assert.deepEqual(f.acts(), [], `${why}: nothing sent`);
  };
  // The connection drops and comes back to the very same scope: a new generation, so nothing is drawn until its own read returns.
  await m.render({ bridge: f.bridge, conn: { ...conn, connected: false }, mission: 'm-tides' });
  f.pend();
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await off('same-scope reconnect');
  await act(async () => { await sleep(GUARD_WAIT); });
  await off('same-scope reconnect, read still out');
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-task')).length, 1, 'drawn once its read returned');
  // A reconnect the window sees only as a new epoch (`connected` true before and after, both changes drawn at once).
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'armed again');
  f.pend();
  await m.render({ bridge: f.bridge, conn: { ...conn, epoch: 7 }, mission: 'm-tides' });
  await off('same-scope reconnect seen only as a new epoch');
  await act(async () => { f.release(); await sleep(0); });
  await flush();
  // Another key: the same at once.
  f.pend();
  await m.render({ bridge: f.bridge, conn: { ...conn, paired: 'app-other' }, mission: 'm-tides' });
  await off('key change');
  await act(async () => { f.release(); await sleep(0); });
  // A bridge replaced by another is a new generation too.
  const g = fakeBridge();
  g.pend();
  await m.render({ bridge: g.bridge, conn: { ...conn, paired: 'app-other' }, mission: 'm-tides' });
  await off('bridge replaced');
  assert.deepEqual(g.acts(), []);
  await act(async () => { g.release(); await sleep(0); });
  await m.unmount();
});

test('spec 138b H3 mounted: a method this daemon lacks gets an update notice in its place, never a button', async () => {
  const f = fakeBridge();
  const noResume: Conn = { ...conn, methods: ['recovery.pause', 'session.snapshot'] };
  const m = mount({ bridge: f.bridge, conn: noResume, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn: noResume, mission: 'm-tides' });
  await flush();
  assert.equal(m.btn('resume'), null, 'no Resume button');
  const notice = find(m.slot(), (e) => e.getAttribute('data-notice') === 'resume')!;
  assert.match(notice.textContent, /delphi update/);
  assert.equal(notice.className, 'btn', 'the same box as the button it stands for');
  assert.ok(m.btn('pause'), 'Leave paused is still offered');
  const answers = find(m.slot(), (e) => e.getAttribute('role') === 'group')!;
  assert.equal(answers.childNodes.indexOf(notice as never), 0, 'in the button\'s place');
  // A daemon that predates the method list lacks both.
  const old: Conn = { ...conn, methods: undefined };
  await m.render({ bridge: f.bridge, conn: old, mission: 'm-tides' });
  await flush();
  assert.deepEqual([m.btn('resume'), m.btn('pause')], [null, null]);
  assert.equal(all(m.slot(), (e) => !!e.getAttribute('data-notice')).length, 2);
  assert.deepEqual(f.acts(), []);
  await m.unmount();
});

test('spec 138b AC-24 mounted: a click on the first committed draw of a change, before any effect has run, is refused (hash, epoch, key)', async () => {
  const { flushSync } = await import('react-dom');
  const f = fakeBridge();
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  const draw = (c: Conn) => <div className="view" data-view="work"><RestartBanner bridge={f.bridge} conn={c} mission="m-tides" /><div className="row" data-row="below"><button type="button">a row of the view</button></div></div>;
  const asked = () => f.calls.filter((c) => c.name === 'nonce' || c.name === 'guardRearm').length;
  // Armed on the banner as drawn: before each case, drawn again with the original connection and the guard stood 500 ms.
  const rearm = async () => {
    f.syncReads(false);
    await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [{ type: 'task.created', seq: f.reads() + 100, timestamp: 't', payload: {} }] });
    await flush();
    await act(async () => { await sleep(GUARD_WAIT); });
    assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'armed before the change');
  };
  /** Commit `change` synchronously and click Resume at once, in the same task: no effect of the changed draw has run. */
  const clickOnFirstDraw = async (why: string, change: () => void) => {
    const before = asked();
    let effectsRan = true;
    await act(async () => {
      flushSync(change);
      effectsRan = asked() !== before;
      const b = m.btn('resume');
      if (b) click(b);
    });
    assert.equal(effectsRan, false, `${why}: clicked before any effect of the changed draw ran`);
    assert.deepEqual(f.acts(), [], `${why}: refused on the first changed draw`);
  };
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  // A hash-only change: the read that brings it is answered synchronously, inside the committed draw.
  await rearm();
  f.syncReads(true);
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides', events: [{ type: 'task.failed', seq: 9001, timestamp: 't', payload: {} }] });
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), null, 'still armed on the old banner while the read is out');
  await clickOnFirstDraw('a hash-only change', () => f.fire(snap([task(1, 'starts its step again')], H2)));
  assert.ok(m.slot().textContent.includes('starts its step again'), 'the changed banner was drawn in that commit');
  f.set(snap([task(1)]));
  await rearm();
  await clickOnFirstDraw('a reconnect seen only as a new epoch', () => m.root.render(draw({ ...conn, epoch: 2 })));
  await rearm();
  await clickOnFirstDraw('another key', () => m.root.render(draw({ ...conn, paired: 'app-other' })));
  await m.unmount();
});

test('spec 138b AC-24 mounted: a row whose text is cut is a cut item: marked, Resume refused, then shown in full, 500 ms, the exact send', async () => {
  const f = fakeBridge();
  const long = `rewrites the parser module from the last checkpoint, then reruns ${'the whole suite '.repeat(4)}and reports`;
  const tasks = [task(1), task(2, long)];
  f.set(snap(tasks));
  const m = mount({ bridge: f.bridge, conn, mission: 'm-tides' });
  await m.render({ bridge: f.bridge, conn, mission: 'm-tides' });
  await flush();
  const row2 = () => find(m.slot(), (e) => e.getAttribute('data-task') === 't_0002')!;
  assert.equal(row2().getAttribute('data-cut'), 'true', 'marked as cut');
  assert.equal(row2().style.whiteSpace, 'nowrap', 'on one line while collapsed');
  assert.ok(m.btn('show-all'), 'Show all is offered for a cut row, with only two tasks');
  const at = layout(m);
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(m.btn('resume')!.getAttribute('aria-disabled'), 'true', 'Resume is off while a row is cut');
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'refused while cut');
  assert.match(m.said(), /in full/);
  await press(m.btn('show-all'));
  assert.equal(row2().getAttribute('data-cut'), null);
  assert.equal(row2().style.whiteSpace, 'normal', 'the whole text, wrapping inside the list');
  assert.ok(row2().textContent.includes(long), 'every word the hash covers is drawn');
  assert.deepEqual([layout(m).height, layout(m).below, layout(m).buttons], [at.height, at.below, at.buttons], 'nothing outside the list moved');
  await press(m.btn('resume'));
  assert.deepEqual(f.acts(), [], 'not before 500 ms more');
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(m.btn('resume'));
  const sent = f.acts() as { payload_blake3: string; task_ids: string[] }[];
  assert.deepEqual([sent.length, sent[0]?.payload_blake3, sent[0]?.task_ids], [1, H, ['t_0001', 't_0002']]);
  await m.unmount();
});

test('spec 138b P6 the arguments, the cursor and the refusals', () => {
  const b = bannerOf(snap([task(1), task(2)]))!;
  assert.deepEqual(resumeArg(b, 'n', true), { act: 'recovery_resume', mission_id: 'm-tides', payload_blake3: H, task_ids: ['t_0001', 't_0002'], nonce: 'n' });
  assert.equal(resumeArg(b, 'n', false), null, 'never a cut list');
  assert.equal(bannerOf(snap([{ task_id: 't_abc', role: 'builder', action: 'x' }])), null, 'task ids of the daemon form only');
  assert.equal(bannerOf(snap([{ task_id: 't_0001', role: 'builder' }])), null, 'the action is part of what is drawn and hashed');
  assert.equal(bannerOf(snap([task(1, 'x'.repeat(1001))])), null);
  const ev = (seq: number): Envelope => ({ type: 'task.created', seq, timestamp: 't', payload: {} });
  assert.notEqual(bannerCursor([ev(1), ev(2)]), bannerCursor([ev(2), ev(3)]), 'a sliding window of the same length still moves the cursor');
  assert.equal(bannerCursor([{ type: 'agent.said', timestamp: 't' }]), '');
  assert.match(refusalOf(new Error('the daemon refused (-32000): the app resumes every task the banner drew, or none: name them all, as drawn')), /every task listed or none/);
  assert.equal(refusalOf(new Error('odd')), 'odd');
});
