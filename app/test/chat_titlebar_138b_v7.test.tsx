// Spec 138b-A8 slice V7 (§19.3, §19.4; AC-33 for Chat, the title bar and the sidebar): the sidebar's three groups, the switcher's dots
// and ⌘1-⌘9, the connection's dot, word and popover, segmented filters, plain words for codes, ids behind Details, and Chat's replies
// drawn once, clamped with Show more, their acts in a ⋯ menu. Mounted where a click matters (test/mount-dom.ts); the hostile fixture
// goes in where a daemon or an agent writes. The side-by-side capture against v2 and the 1,024 px check are `dev/visual-check.mjs`'s.
import assert from 'node:assert/strict';
import { readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import React, { act, createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo } from '../src/bridge.ts';
import { escapeDeep, escapeHidden } from '../src/inert.ts';
import { plainLine } from '../src/plain.ts';
import type { Conn, Envelope, Info, OState } from '../src/types.ts';
import { shortcutNumber, shortcuts, shortcutTarget, stateDot, type WorkspaceEntry, type WorkspaceList } from '../src/workspaces.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Activity, FILTERS, clampOf, FOLD_AT } = await import('../src/screens/Activity.tsx');
const { ConnButton, ConnPopover, connFacts, connLabel } = await import('../src/components/Conn.tsx');
const { Segmented } = await import('../src/components/Segmented.tsx');
const { Workspaces } = await import('../src/screens/Workspaces.tsx');
const { OwedList, RunStrip, Work } = await import('../src/screens/Work.tsx');

const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
const rule = (sel: string): string => {
  const at = css.indexOf(`\n${sel} {`);
  assert.ok(at >= 0, `no rule ${sel}`);
  return css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
};
const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const GUARD_WAIT = 560;
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const info = fixtureInfo();
const at = (n: number) => `2026-12-14T10:0${n}:00Z`;

const ws = (hash: string, name: string, state: string, pid: number | null = 1): WorkspaceEntry => ({ hash, name, state, path: `~/.delphi/workspaces/${name}`, version: '0.7.4', needs_you: state === 'needs you' ? 1 : 0, started_from: 'launchd', pid, selector: `--workspace ${name}`, command: `delphi --workspace ${name}` });

test('specs/138b AC-33 (title bar): the switcher numbers the running workspaces ⌘1-⌘9 in an order no summary changes', () => {
  const list: WorkspaceList = { home: '~/.delphi', not_shown: 0, overflow: null, workspaces: [
    ws('h3', 'zeta', 'needs you'), ws('h1', 'alpha', 'idle'), ws('h2', 'beta', 'not checked'), ws('h4', 'gone', 'not running', null), ws('h5', 'old', 'stopped', null),
    ...Array.from({ length: 9 }, (_, i) => ws(`hx${i}`, `w${i}`, 'working')),
  ] };
  const keys = shortcuts(list);
  assert.equal(keys.size, 9, 'the first nine running workspaces only');
  assert.deepEqual([keys.get('h1'), keys.get('h2')], [1, 2], 'by name, whatever the state');
  assert.equal(keys.get('h4'), undefined, 'a workspace with no daemon has no number');
  // A summary that turns `not checked` into `needs you` moves the row in the menu, never its number.
  const later = { ...list, workspaces: list.workspaces.map((w) => (w.hash === 'h2' ? { ...w, state: 'needs you' } : w)) };
  assert.equal(shortcuts(later).get('h2'), 2);
  assert.equal(shortcutTarget(list, 1), 'h1');
  assert.equal(shortcutTarget(list, 9), shortcutTarget(later, 9));
  // ⌘ and a digit on macOS, Ctrl and a digit elsewhere; anything else is no shortcut.
  assert.equal(shortcutNumber({ key: '3', metaKey: true }, true), 3);
  assert.equal(shortcutNumber({ key: '3', ctrlKey: true }, false), 3);
  for (const e of [{ key: '3' }, { key: '3', ctrlKey: true }, { key: '0', metaKey: true }, { key: '3', metaKey: true, shiftKey: true }, { key: '3', metaKey: true, repeat: true }, { key: 'a', metaKey: true }]) {
    assert.equal(shortcutNumber(e, true), null, JSON.stringify(e));
  }
  assert.equal(shortcutNumber({ key: '3', metaKey: true }, false), null);
  // Each row has a status dot; a numbered row shows its key.
  assert.deepEqual(['needs you', 'working', 'idle', 'not checked', 'not running', 'stopped', 'older daemon'].map(stateDot), ['amber', 'on', 'on', 'hollow', 'off', 'off', 'amber']);
  const menu = renderToStaticMarkup(createElement(Workspaces, { list, current: 'h1', conn: null, onChoose: () => {}, mac: true }));
  assert.match(menu, /<span class="live-dot amber" aria-hidden="true"><\/span><b>zeta<\/b>/);
  assert.match(menu, /<b>alpha<\/b><span class="daemon-state" data-state="idle">idle<\/span><span class="kbd-hint" aria-label="shortcut Command 1">⌘1<\/span>/);
  assert.ok(!/<b>gone<\/b>[^]*?kbd-hint[^]*?<b>/.test(menu.slice(menu.indexOf('<b>gone</b>'), menu.indexOf('<b>gone</b>') + 200)), 'a row with no daemon has no key');
  assert.match(renderToStaticMarkup(createElement(Workspaces, { list, current: 'h1', conn: null, onChoose: () => {}, mac: false })), />Ctrl\+1</);
  // The frame reads the list again at the press and attaches only to another workspace.
  const app = src('App.tsx');
  assert.match(app, /const n = shortcutNumber\(e, MAC\);\s*if \(n === null\) return;\s*e\.preventDefault\(\);\s*void bridge\.workspaces\(false\)\.then\(\(l\) => \{\s*const hash = shortcutTarget\(l, n\);\s*if \(hash && hash !== \(chosen\.current \?\? list\?\.current \?\? null\)\) chooseRef\.current\(hash\);/);
});

test('specs/138b AC-33 (title bar): the switcher is as wide as its name; the connection is a dot and one word, the rest in a popover', () => {
  assert.match(rule('.where-btn'), /width: auto; max-width: \d+px/);
  assert.match(rule('.conn-btn'), /white-space: nowrap/);
  const off: Conn = { connected: false, detail: 'looking for the daemon' };
  const paired: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'private'] };
  const ro: Conn = { connected: true, detail: '', unpaired_because: 'the key was rotated' };
  assert.deepEqual([connLabel(paired, false, false), connLabel(ro, false, false), connLabel(off, false, false), connLabel(paired, false, true), connLabel(off, false, true), connLabel(paired, true, false)],
    ['Connected', 'Connected · read-only', 'Not connected', 'Updating…', 'Cached', 'Sample data']);
  const facts = Object.fromEntries(connFacts(paired, { ...info, version: '0.7.4', workspace_name: 'delphi', workspace: '/Users/x/.delphi/workspaces/delphi' }, false, true));
  assert.equal(facts['Status'], 'Connected · Updating…', 'Updating… while a refresh runs');
  assert.equal(facts['Pairing ID'], 'app-0a1b2c');
  assert.equal(facts['Daemon'], 'delphi 0.7.4');
  assert.equal(facts['Workspace'], 'delphi');
  assert.equal(facts['Grants'], 'read, control, private');
  assert.equal(Object.fromEntries(connFacts(ro, null, false, false))['Pairing ID'], 'none: this window only reads');
  assert.equal(Object.fromEntries(connFacts(ro, null, false, false))['Not paired because'], 'the key was rotated');
  // What the daemon wrote (its version, the workspace's name, the key's name, why a key was refused) is drawn inert.
  const hostileConn: Conn = { connected: true, detail: '', paired: escapeHidden(`app-x${HOSTILE}`), grants: ['read'] };
  const hostileInfo: Info = { ...info, version: escapeHidden(HOSTILE), workspace_name: escapeHidden(HOSTILE), workspace: escapeHidden(`/w/${HOSTILE}`) };
  const pop = renderToStaticMarkup(createElement(ConnPopover, { anchor: { current: null }, conn: hostileConn, info: hostileInfo, fixture: false, stale: false, onRefresh: () => {}, onClose: () => {} }));
  assertInert(pop, 'the connection popover');
  // Spec 151 §15.1: the prototype's Refresh is its one control.
  assert.deepEqual([...pop.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['Refresh']);
  const btn = renderToStaticMarkup(createElement(ConnButton, { conn: paired, fixture: false, stale: false, open: false, onToggle: () => {}, anchor: { current: null } }));
  assert.equal(btn, '<button type="button" class="conn-btn" aria-haspopup="dialog" aria-expanded="false" aria-label="Connected: show the connection"><span class="live-dot on" aria-hidden="true"></span><span class="conn-text" role="status">Connected</span></button>');
  // The popover is drawn outside the bar (its drag region), as the switcher's menu is.
  const app = src('App.tsx');
  assert.ok(app.indexOf('<ConnPopover') > app.indexOf('</header>'), 'the popover is a sibling of the bar');
});

test('specs/138b AC-33: every filter is a segmented control; no pill group is left', () => {
  const html = renderToStaticMarkup(createElement(Segmented, { label: 'Show', segments: [{ key: 'a', label: 'A' }, { key: 'b', label: 'B' }], value: 'b', onChange: () => {} }));
  assert.equal(html, '<div class="segmented" role="group" aria-label="Show"><button type="button" class="seg-btn" aria-pressed="false">A</button><button type="button" class="seg-btn" aria-pressed="true">B</button></div>');
  const dir = new URL('../src/screens/', import.meta.url);
  for (const f of readdirSync(dir)) {
    const s = readFileSync(new URL(f, dir), 'utf8');
    assert.ok(!/className="pills[^"]*" role=|className="pill"/.test(s), `${f} still draws a pill filter`);
  }
  // A segment changes colour, never slides: nothing in it moves, so reduce motion has nothing to still.
  for (const sel of ['.segmented', '.seg-btn', ".seg-btn[aria-pressed='true']", '.conn-btn', '.conn-popover', '.msg-menu', '.show-more-btn', '.chat-stream-inner']) {
    assert.ok(!/transition|animation/.test(rule(sel)), `${sel} moves`);
  }
});

test('specs/138b AC-33: codes read in plain words, and ids sit behind Details', () => {
  assert.equal(plainLine('kb: kb_empty'), 'Knowledge base: The knowledge base had nothing on this yet');
  assert.equal(plainLine('trusted: no_results'), 'Trusted sources: The search found nothing');
  assert.equal(plainLine('the run stopped: no_new_claims'), 'the run stopped: The last searches found nothing new');
  assert.equal(plainLine('an unknown_code stays'), 'an unknown_code stays', 'a code the list does not know is not hidden');
  assert.match(src('screens/Encyclopedia.tsx'), /gaps\.map\(\(g, i\) => <li key=\{i\}>\{plainLine\(g\)\}<\/li>\)/);
  // The Work view: a task's id and its card's are behind Details, never in the row's first line.
  const state: OState = { mission_id: 'm', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: { t_0042: { id: 't_0042', flow: 'f', prompt: 'look', status: 'running' } } };
  const work = renderToStaticMarkup(createElement(Work, { bridge: null, state, cards: [], conn: { connected: false, detail: '' }, now: 0 }));
  const row = work.slice(work.indexOf('class="card work-row"'));
  assert.ok(row.indexOf('t_0042') > row.indexOf('<details class="item-details"><summary>Details</summary>'), 'the id is inside Details');
  const owed = renderToStaticMarkup(createElement(OwedList, { rows: [{ kind: 'rule', id: 'r-77', label: 'proposed rule', age: '5m', count: 1 }] }));
  assert.ok(owed.indexOf('r-77') > owed.indexOf('<summary>Details</summary>'));
});

test('specs/138b §19.4 item 2: Stop all is a plain button, and a short thread anchors to the bottom', () => {
  const state: OState = { mission_id: 'm', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: { t1: { id: 't1', flow: 'f', prompt: 'a', status: 'running' }, t2: { id: 't2', flow: 'f', prompt: 'b', status: 'running' } } };
  const conn: Conn = { connected: true, detail: '', paired: 'app-1', grants: ['read', 'control'], methods: ['task.cancel'] };
  const strip = renderToStaticMarkup(createElement(RunStrip, { bridge: { kind: 'app' } as unknown as Bridge, state, cards: [], conn, now: 0, send: async () => ({ request: 'r' }) as never, workOpen: false, onWork: () => {} }));
  assert.match(strip, /<button type="button" class="btn small">Stop all<\/button>/);
  assert.ok(!strip.includes('danger'), 'not drawn as a danger button');
  assert.match(rule('.chat-stream-inner'), /margin-top: auto/);
  const chat = renderToStaticMarkup(createElement(Activity, { bridge: null, info, state, events: [], light: false }));
  assert.match(chat, /<div class="chat-stream"><div class="chat-stream-inner">/);
});

const reply = (text: string, task = 't1'): Envelope[] => escapeDeep([
  { seq: 1, timestamp: at(0), type: 'task.created', agent: 'operator', task_id: task, payload: { source: 'operator', target: 'architect', prompt: 'the plan' } },
  { seq: 2, timestamp: at(1), type: 'task.output', agent: 'architect', task_id: task, payload: { role: 'architect', text } },
]) as Envelope[];

test('specs/138b §19.4 items 1, 3 and 4: a reply is drawn once, its links shown and not followed, and the five filters', () => {
  assert.deepEqual(FILTERS.map((f) => f.label), ['Replies only', 'All activity', 'Tool calls', 'Recorded changes', 'All relays']);
  const text = '# Plan\n\nThe **retry** queue, see [the docs](https://example.com/docs) and ![a picture](https://example.com/p.png).';
  const state: OState = { mission_id: 'm', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: { t1: { id: 't1', flow: 'f', prompt: 'the plan', status: 'done', output: text, output_blake3: H } } };
  const app = { kind: 'app', openUrl: async () => {}, open: async () => {} } as unknown as Bridge;
  const html = renderToStaticMarkup(createElement(Activity, { bridge: app, info, state, events: reply(text), light: false }));
  assert.match(html, /<strong><span>retry<\/span><\/strong>/, 'rendered as formatted text');
  assert.ok(!html.includes('**retry**') && !html.includes('# Plan'), 'never its raw Markdown beside it');
  assert.equal((html.match(/queue, see/g) ?? []).length, 1, 'the reply is drawn once');
  // An agent's link and picture are shown, not followed: the only buttons in the stream are the app's own.
  const stream = html.slice(html.indexOf('class="chat-stream"'), html.indexOf('class="composer-wrap"'));
  assert.deepEqual([...stream.matchAll(/<button[^>]*>([^<]*)<\/button>/g)].map((m) => m[1]), ['⋯']);
  assert.ok(!/md-link|md-picture/.test(stream));
  // The hostile fixture in a reply stays text.
  assertInert(renderToStaticMarkup(createElement(Activity, { bridge: app, info, state, events: reply(HOSTILE), light: false })), 'a reply in Chat', false);
  // A long reply is clamped by code point, with Show more and its length.
  const long = `${'😀'.repeat(FOLD_AT + 5)}`;
  assert.equal(Array.from(clampOf(long).shown).length, FOLD_AT + 1);
  assert.equal(clampOf('short').clamped, false);
});

async function mount(el: () => React.ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el()); });
  return {
    host,
    press: async (label: string) => { const b = byText(host, 'button', label); assert.ok(b, `a button "${label}"`); await act(async () => { click(b); await sleep(0); }); },
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}

test('specs/138b §19.4 item 1 mounted: the ⋯ menu draws a clamped reply whole, then Pins and Saves it with its own nonces; Copy sends nothing', async () => {
  const text = `${'The tide tables, line by line. '.repeat(30)}THE LAST LINE`;
  const calls: { name: string; arg?: unknown; gave?: string }[] = [];
  let n = 0;
  const bridge = {
    kind: 'app',
    session: async () => ({}),
    nonce: async (item: unknown) => { const gave = `nonce-${++n}`; calls.push({ name: 'nonce', arg: item, gave }); return gave; },
    guardRearm: async (item: unknown) => { const gave = `nonce-${++n}`; calls.push({ name: 'guardRearm', arg: item, gave }); return gave; },
    pin: async (arg: unknown) => { calls.push({ name: 'pin', arg }); return {}; },
    kbSave: async (arg: unknown) => { calls.push({ name: 'kbSave', arg }); return { outcome: 'new' }; },
  } as unknown as Bridge;
  const conn: Conn = { connected: true, detail: '', paired: 'app-1', grants: ['read', 'control'], methods: ['notes.pin', 'kb.save'] };
  const state: OState = { mission_id: 'm-tides', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: { t1: { id: 't1', flow: 'f', prompt: 'the plan', status: 'done', output: escapeHidden(text), output_blake3: H } } };
  const copied: string[] = [];
  const nav = globalThis.navigator as unknown as { clipboard?: unknown } | undefined;
  Object.defineProperty(globalThis, 'navigator', { value: { ...(nav ?? {}), clipboard: { writeText: async (s: string) => { copied.push(s); } } }, configurable: true });
  const m = await mount(() => createElement(Activity, { bridge, info, state, events: reply(text), light: false, conn }));
  try {
    await act(async () => { await sleep(GUARD_WAIT); });
    assert.equal(calls.length, 0, 'mounting asks for nothing');
    assert.ok(!html(m.host).includes('THE LAST LINE'), 'clamped');
    assert.equal(byText(m.host, 'button', 'Pin to notebook'), null, 'no Pin before the menu is open');
    await m.press('⋯');
    assert.ok(html(m.host).includes('THE LAST LINE'), 'opening the menu draws the reply whole');
    assert.ok(byText(m.host, 'button', 'Show less'), 'and says so on its fold');
    // A click before the guard has run sends nothing.
    await m.press('Pin to notebook');
    assert.equal(calls.filter((c) => c.name === 'pin').length, 0);
    await act(async () => { await sleep(GUARD_WAIT); });
    await m.press('Pin to notebook');
    const pins = calls.filter((c) => c.name === 'pin').map((c) => c.arg as Record<string, unknown>);
    assert.equal(pins.length, 1);
    assert.deepEqual({ ...pins[0], nonce: undefined }, { from: 'reply', task_id: 't1', content_blake3: H, mission: 'm-tides', nonce: undefined });
    assert.ok(calls.some((c) => (c.name === 'nonce' || c.name === 'guardRearm') && (c.arg as Record<string, unknown>).of === 'pin' && c.gave === pins[0]!.nonce));
    await act(async () => { await sleep(GUARD_WAIT); });
    await m.press('Save');
    const saves = calls.filter((c) => c.name === 'kbSave').map((c) => c.arg as Record<string, unknown>);
    assert.equal(saves.length, 1);
    assert.ok(calls.some((c) => (c.name === 'nonce' || c.name === 'guardRearm') && (c.arg as Record<string, unknown>).of === 'save' && c.gave === saves[0]!.nonce), 'a save spends a save nonce');
    const sends = () => calls.filter((c) => c.name === 'pin' || c.name === 'kbSave').length;
    const before = sends();
    await m.press('Copy');
    assert.deepEqual(copied, [escapeHidden(text)]);
    assert.equal(sends(), before, 'Copy sends nothing to the daemon (the guard may ask for fresh nonces as the line moves)');
    // The task id and the hash are behind Details.
    assert.ok(!html(m.host).includes(H));
    await m.press('Details');
    assert.ok(html(m.host).includes(H));
  } finally {
    await m.unmount();
    Object.defineProperty(globalThis, 'navigator', { value: nav, configurable: true });
  }
});

test('specs/138b §19.4 item 1 mounted: part of a reply, or a window with no paired key, gets Copy and never Pin or Save', async () => {
  const state: OState = { mission_id: 'm', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: { t1: { id: 't1', flow: 'f', prompt: 'p', status: 'done', output: 'the whole reply', output_blake3: H } } };
  const bridge = { kind: 'app', session: async () => ({}), nonce: async () => 'n', guardRearm: async () => 'n' } as unknown as Bridge;
  for (const [conn, events, why] of [
    [{ connected: true, detail: '', paired: 'app-1', grants: ['read', 'control'], methods: ['notes.pin', 'kb.save'] }, reply('part of it'), 'Pin and Save take the finished reply'],
    [{ connected: true, detail: '' }, reply('the whole reply'), 'only reads'],
  ] as [Conn, Envelope[], string][]) {
    const m = await mount(() => createElement(Activity, { bridge, info, state, events, light: false, conn }));
    try {
      await m.press('⋯');
      assert.equal(byText(m.host, 'button', 'Pin to notebook'), null);
      assert.equal(byText(m.host, 'button', 'Save'), null);
      assert.ok(byText(m.host, 'button', 'Copy'));
      assert.ok(find(m.host, (e) => e.textContent.includes(why)), why);
    } finally {
      await m.unmount();
    }
  }
});

test('specs/138b §19.4 item 3: All relays lists the relays of other sessions only, and says so when there are none', async () => {
  const state: OState = { mission_id: 'm', agents: {}, nodes: {}, councils: [], changes: [], approvals: {}, tasks: {} };
  const m = await mount(() => createElement(Activity, { bridge: null, info, state, events: reply('a reply'), light: false }));
  try {
    await m.press('All relays');
    assert.ok(!html(m.host).includes('a reply'));
    assert.ok(html(m.host).includes('No relays yet.'));
  } finally {
    await m.unmount();
  }
});
