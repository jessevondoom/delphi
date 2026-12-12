// Spec 138b §2.2 P4b, mounted (red-team read of #1137, P1 items 2, 3 and P2): the save buttons and the dropped-file list in a small DOM
// (test/mount-dom.ts) with a fake bridge that records every call. Nothing is saved on mount or on a drop; a reply is saved only once it
// is shown whole and its nonce's guard has run, with exactly the reply's ids and hash; a dropped file by its token alone. A drop while
// the pointer is over the list, or within 1 s of a click there, moves no row: it waits behind "N new: show". "Cite in prompt" says
// what it did, a full list included. Positions are tree paths: there is no layout engine here.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import React, { act } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { citeResult } from '../src/compose.ts';
import { DROPS_MAX, dropsOf, withDrop, type DropItem } from '../src/drop.ts';
import { useCites } from '../src/cites.ts';
import type { Conn } from '../src/types.ts';
import { all, byText, click, find, installDom, path, pointerInto } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { CITE_WORDS, CiteButton, DropSaves, ReplyPin } = await import('../src/screens/Pin.tsx');

const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const GUARD_WAIT = 560;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const conn: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control'], methods: ['kb.save', 'notes.pin', 'observe.state'] };
const SAVE = 'Save to the knowledge base';

type Call = { name: string; arg?: unknown; gave?: string };
function fakeBridge() {
  const calls: Call[] = [];
  let n = 0;
  const bridge = {
    kind: 'app',
    nonce: async (item: unknown) => { const gave = `nonce-${++n}`; calls.push({ name: 'nonce', arg: item, gave }); return gave; },
    guardRearm: async (item: unknown) => { const gave = `nonce-${++n}`; calls.push({ name: 'guardRearm', arg: item, gave }); return gave; },
    kbSave: async (arg: unknown) => { calls.push({ name: 'kbSave', arg }); return { saved: true, outcome: 'new' }; },
    pin: async (arg: unknown) => { calls.push({ name: 'pin', arg }); return { pinned: true }; },
  } as unknown as Bridge;
  return { bridge, calls, saves: () => calls.filter((c) => c.name === 'kbSave').map((c) => c.arg) };
}

function mountEl(el: () => React.ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  return {
    host,
    render: async () => { await act(async () => { root.render(el()); }); },
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}

const press = async (el: unknown) => { assert.ok(el, 'the control is drawn'); await act(async () => { click(el as never); await sleep(0); }); };
const drop = (key: string, name: string): DropItem => ({ key, name, size: 10, token: key.replace(/[^0-9a-f]/g, '').padEnd(32, 'a').slice(0, 32), refused: null });

test('spec 138b P4b mounted: a reply is saved only once shown whole and armed, with exactly its ids and hash; nothing on mount', async () => {
  const f = fakeBridge();
  const m = mountEl(() => <ReplyPin bridge={f.bridge} conn={conn} mission="m-tides" task="t_0007" output="# Tides\n\nThe tide turns at six." hash={H} />);
  await m.render();
  await act(async () => { await sleep(GUARD_WAIT); });
  assert.equal(f.calls.length, 0, 'mounting asks for nothing and saves nothing');
  assert.equal(byText(m.host, 'button', SAVE), null, 'no Save before the reply is shown whole');
  await press(byText(m.host, 'button', 'Show the reply'));
  assert.ok(m.host.textContent.includes('The tide turns at six.'), 'the reply is drawn whole');
  // A click before the guard has run and the nonce is in hand sends nothing.
  await press(byText(m.host, 'button', SAVE));
  assert.deepEqual(f.saves(), [], 'no save before the nonce guard is ready');
  await act(async () => { await sleep(GUARD_WAIT); });
  await press(byText(m.host, 'button', SAVE));
  const saves = f.saves();
  assert.equal(saves.length, 1);
  const sent = saves[0] as Record<string, unknown>;
  assert.deepEqual(Object.keys(sent).sort(), ['content_blake3', 'from', 'mission', 'nonce', 'task_id']);
  assert.deepEqual({ ...sent, nonce: undefined }, { from: 'reply', task_id: 't_0007', content_blake3: H, mission: 'm-tides', nonce: undefined });
  const forSave = f.calls.filter((c) => (c.name === 'nonce' || c.name === 'guardRearm') && (c.arg as Record<string, unknown>).of === 'save');
  assert.ok(forSave.every((c) => { const a = c.arg as Record<string, unknown>; return a.hash === H && a.task_id === 't_0007' && a.mission === 'm-tides'; }));
  assert.ok(forSave.some((c) => c.gave === sent.nonce), 'the nonce spent is one drawn for this save, not the pin\'s');
  assert.equal(f.calls.filter((c) => c.name === 'pin').length, 0, 'a save is not a pin');
  await m.unmount();
});

test('spec 138b P4b mounted: nothing is saved on mount or on a drop; each Save sends that file\'s token alone', async () => {
  const f = fakeBridge();
  let drops: DropItem[] = [drop('1:0', 'a.md')];
  const m = mountEl(() => <DropSaves bridge={f.bridge} conn={conn} drops={drops} onClear={() => {}} />);
  await m.render();
  drops = [...drops, drop('2:0', 'b.md')];
  await m.render();
  assert.equal(f.calls.length, 0, 'a drop saves nothing');
  const buttons = all(m.host, (e) => e.tagName === 'button' && e.textContent === SAVE);
  assert.equal(buttons.length, 2);
  await press(buttons[1]);
  assert.deepEqual(f.saves(), [{ drop_token: drops[1]!.token }]);
  await act(async () => { await sleep(1100); });
  await press(all(m.host, (e) => e.tagName === 'button' && e.textContent === SAVE)[0]);
  assert.deepEqual(f.saves(), [{ drop_token: drops[1]!.token }, { drop_token: drops[0]!.token }]);
  await m.unmount();
});

test('spec 138b AC-18 mounted: a second drop with a row hovered, or right after a click, moves no row; it waits behind "N new: show"', async () => {
  const f = fakeBridge();
  let drops: DropItem[] = [drop('1:0', 'a.md'), drop('1:1', 'b.md')];
  const m = mountEl(() => <DropSaves bridge={f.bridge} conn={conn} drops={drops} onClear={() => {}} />);
  await m.render();
  const list = find(m.host, (e) => e.getAttribute('data-list') === 'drops')!;
  const where = () => all(m.host, (e) => !!e.getAttribute('data-drop')).map((e) => [e.getAttribute('data-drop'), path(m.host, e).join('.')]);
  const saveAt = () => all(m.host, (e) => e.tagName === 'button' && e.textContent === SAVE).map((e) => path(m.host, e).join('.'));
  const before = where();
  const buttons = saveAt();
  // Hovered: a drop comes in.
  await act(async () => { pointerInto(list, doc.body); });
  drops = [...drops, drop('2:0', 'c.md')];
  await m.render();
  assert.deepEqual(where(), before, 'no row moves under the pointer');
  assert.deepEqual(saveAt(), buttons, 'no Save button moves under the pointer');
  assert.ok(byText(m.host, 'button', '1 new: show'), 'the new drop waits');
  await act(async () => { pointerInto(doc.body, list); });
  await m.render();
  assert.equal(where().length, 3, 'let go, the list is the latest');
  // Right after a click in the list: another drop.
  const now = where();
  await press(all(m.host, (e) => e.tagName === 'button' && e.textContent === SAVE)[0]);
  await act(async () => { pointerInto(doc.body, list); });
  drops = [...drops, drop('3:0', 'd.md')];
  await m.render();
  assert.deepEqual(where(), now, 'no row moves within 1 s of a click');
  await act(async () => { await sleep(1100); });
  assert.equal(where().length, 4, 'the hold ends on its own and the new row comes in after the others');
  assert.deepEqual(where().slice(0, 3), now);
  await m.unmount();
});

test('spec 138b P4b mounted: "Cite in prompt" says what it did, and a full list says to remove a cite', async () => {
  let cites = Array.from({ length: 8 }, (_, i) => `kb/n${i}.md`);
  const m = mountEl(() => <CiteButton pointer="kb/new.md" onCite={(p) => citeResult(cites, p)} />);
  await m.render();
  await press(byText(m.host, 'button', 'Cite in prompt'));
  assert.ok(m.host.textContent.includes(CITE_WORDS.full) && /Remove one/.test(CITE_WORDS.full), m.host.textContent);
  assert.ok(!m.host.textContent.includes(CITE_WORDS.added));
  cites = [];
  await press(byText(m.host, 'button', 'Cite in prompt'));
  assert.ok(m.host.textContent.includes(CITE_WORDS.added));
  await m.unmount();
});

/** The window's own handling of a native drop, as App holds it: each `delphi://drop` payload read by `dropsOf` and added by `withDrop`. */
function DropsHost({ bridge, feed }: { bridge: Bridge; feed: (deliver: (payload: unknown) => void) => void }) {
  const [drops, setDrops] = React.useState<DropItem[]>([]);
  React.useEffect(() => { feed((payload) => { const got = dropsOf(payload, Date.now()); if (got.length) setDrops((old) => withDrop(old, got)); }); }, []);
  return <DropSaves bridge={bridge} conn={conn} drops={drops} onClear={() => setDrops([])} />;
}

const payload = (from: number, n: number) => Array.from({ length: n }, (_, i) => ({ token: (from + i).toString(16).padStart(32, '0'), name: `n${from + i}.md`, size: 4 }));

test('spec 138b AC-18 mounted at the limit: with the pointer on a Save and right after a click, a native drop moves nothing and pushes nothing out', async () => {
  const f = fakeBridge();
  let deliver: (p: unknown) => void = () => {};
  const m = mountEl(() => <DropsHost bridge={f.bridge} feed={(d) => { deliver = d; }} />);
  await m.render();
  await act(async () => { deliver(payload(0, DROPS_MAX)); await sleep(0); });
  const rows = () => all(m.host, (e) => !!e.getAttribute('data-drop')).map((e) => [e.textContent.slice(0, 8), path(m.host, e).join('.')]);
  const saves = () => all(m.host, (e) => e.tagName === 'button' && e.textContent === SAVE);
  assert.equal(rows().length, DROPS_MAX);
  const before = rows();
  const target = saves()[0]!;
  const at = path(m.host, target).join('.');
  // The pointer on the first Save; a drop arrives.
  const list = find(m.host, (e) => e.getAttribute('data-list') === 'drops')!;
  await act(async () => { pointerInto(list, doc.body); });
  await act(async () => { deliver(payload(100, 3)); await sleep(0); });
  assert.deepEqual(rows(), before, 'no row moves and none is pushed out');
  assert.equal(path(m.host, saves()[0]!).join('.'), at, 'the Save under the pointer stays where it is');
  assert.ok(m.host.textContent.includes(`The list is full (${DROPS_MAX} files)`));
  // Right after a click on it, another drop.
  await press(saves()[0]);
  await act(async () => { deliver(payload(200, 2)); await sleep(0); });
  assert.deepEqual(rows(), before, 'within 1 s of a click nothing moves');
  await act(async () => { pointerInto(doc.body, list); await sleep(1100); });
  assert.deepEqual(rows(), before, 'and nothing was pushed out after the hold either');
  assert.deepEqual(f.saves(), [{ drop_token: payload(0, 1)[0]!.token }]);
  await m.unmount();
});

/** The cites as App holds them (`useCites`), with "Cite in prompt" and the composer's chips, each removable. */
function CitesHost({ pointer }: { pointer: string }) {
  const cite = useCites();
  return (
    <div>
      <CiteButton pointer={pointer} onCite={cite.onCite} />
      <div data-chips="">{cite.cites.map((c) => <span key={c} data-chip={c}>@{c}<button type="button" onClick={() => cite.uncite(c)}>×</button></span>)}</div>
      {/* Eight other documents cited first. */}
      <button type="button" onClick={() => { for (let i = 0; i < 8; i++) cite.onCite(`kb/n${i}.md`); }}>fill</button>
    </div>
  );
}

test('spec 138b P4b mounted, as App holds the cites: a ninth is not added and says so; after removing one, a retry adds it and says so', async () => {
  const m = mountEl(() => <CitesHost pointer="kb/new.md" />);
  await m.render();
  const chips = () => all(m.host, (e) => !!e.getAttribute('data-chip')).map((e) => e.getAttribute('data-chip'));
  for (let i = 0; i < 8; i++) await press(byText(m.host, 'button', 'fill'));
  assert.equal(chips().length, 8);
  await press(byText(m.host, 'button', 'Cite in prompt'));
  assert.equal(chips().length, 8, 'the ninth chip is not added');
  assert.ok(!chips().includes('kb/new.md'));
  assert.ok(m.host.textContent.includes(CITE_WORDS.full), m.host.textContent);
  await press(find(m.host, (e) => e.getAttribute('data-chip') === 'kb/n3.md')!.childNodes.find((c) => (c as { tagName?: string }).tagName === 'button'));
  assert.equal(chips().length, 7);
  await press(byText(m.host, 'button', 'Cite in prompt'));
  assert.deepEqual(chips().slice(-1), ['kb/new.md'], 'a retry adds it');
  assert.ok(m.host.textContent.includes(CITE_WORDS.added) && !m.host.textContent.includes(CITE_WORDS.full));
  await m.unmount();
});
