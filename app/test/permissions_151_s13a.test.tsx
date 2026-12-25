// Spec 151 §14.7 item 1, §16.1 and AC-A6-14 (erratum 151-A6-E2, slice S13a): Settings lists what this app may do, from the grants the
// window already receives. The table is held equal to the spec's and to the code's own list of grants.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo } from '../src/bridge.ts';
import { PERMISSIONS } from '../src/permissions.ts';
import { DEFAULTS } from '../src/prefs.ts';
import type { Conn, Info } from '../src/types.ts';
import { all, byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { AppPermissions, Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const read = (path: string) => readFileSync(new URL(`../../${path}`, import.meta.url), 'utf8');
const ALL = PERMISSIONS.map(([, grant]) => grant as string);
const KEY = 'app-01f5a5';
const paired = (grants: string[]): Conn => ({ connected: true, detail: '', paired: KEY, grants, epoch: 1 });
const isList = (e: { getAttribute?: (n: string) => string | null }) => e.getAttribute?.('aria-label') === 'What this app may do';
/** The list as drawn: each line's words and what stands beside them. */
const lines = (host: unknown) => all(host as never, (e) => e.getAttribute?.('role') === 'listitem').map((r) => all(r as never, (e) => e.tagName === 'span').map((e) => e.textContent));
const said = (host: unknown) => find(find(host as never, isList)! as never, (e) => e.getAttribute?.('role') === 'status')!.textContent;

async function mount(el: ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const render = async (next: ReactElement) => { await act(async () => { root.render(next); await sleep(0); }); };
  await render(el);
  return { host, render, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}
const settings = (conn: Conn, info: Info | null = fixtureInfo(), bridge: Bridge | null = null) => <Settings bridge={bridge} info={info} conn={conn} prefs={DEFAULTS} update={() => {}} tab="workspace" />;

test("specs/151 §14.7 item 1: the list, the spec's table and the code's list of grants are the same nine", () => {
  const section = /^### 14\.7 [\s\S]*?(?=^### 14\.8 )/m.exec(read('specs/151-app-control-evolution.md'))?.[0] ?? '';
  const table = [...section.matchAll(/^\s*\| ([^|]+) \| `([a-z]+)` \|$/gm)].map((m) => [m[1]!, m[2]!]);
  assert.deepEqual(PERMISSIONS.map((p) => [...p]), table, 'the words and their grants are §14.7\'s, in its order');
  const rust = /pub const GRANTS: \[Grant; (\d+)\] = \[([\s\S]*?)\n\];/.exec(read('crates/delphi-core/src/app_keys.rs'));
  assert.ok(rust, 'the list of grants is where it was in app_keys.rs');
  const code = [...rust[2]!.matchAll(/\bname: "([a-z]+)"/g)].map((m) => m[1]!);
  assert.equal(code.length, Number(rust[1]), 'every grant of the code was read');
  assert.deepEqual([...ALL].sort(), code.sort(), 'the grants in app_keys.rs and the table of specs/151 §14.7 differ: stop and ask, the spec gives each grant its words');
});

test('specs/151 AC-A6-14: each line is on exactly when the key holds its grant, for all 512 sets a key can hold', () => {
  for (let set = 0; set < 1 << ALL.length; set++) {
    const grants = ALL.filter((_, i) => set & (1 << i));
    const page = renderToStaticMarkup(<AppPermissions conn={paired([...grants].reverse())} />);
    const drawn = [...page.matchAll(/role="listitem"><span>([^<]+)<\/span><span class="([^"]+)">([^<]+)<\/span>/g)].map((m) => [m[1], m[2], m[3]]);
    assert.deepEqual(drawn, PERMISSIONS.map(([words, g]) => (grants.includes(g) ? [words, 'tag green', 'on'] : [words, 'tag', 'off'])), `the key holds: ${grants.join(', ') || 'none'}`);
  }
});

test('specs/151 §14.7 item 1: a grant this app does not know turns no line on and adds none', async () => {
  const m = await mount(settings(paired(['read', 'readmore', 'everything', 'toString'])));
  try { assert.deepEqual(lines(m.host), PERMISSIONS.map(([w, g]) => [w, g === 'read' ? 'on' : 'off'])); } finally { await m.unmount(); }
});

test('specs/151 §16.1 item 3: not paired says this window can only read; not connected says it can\'t tell; neither shows on or off', async () => {
  const none = PERMISSIONS.map(([w]) => [w, '—']);
  const m = await mount(settings(paired(ALL)));
  try {
    assert.deepEqual(lines(m.host), PERMISSIONS.map(([w]) => [w, 'on']));
    // What the last connection said does not stay when it is lost, even if its key and grants were still in the message.
    for (const conn of [{ connected: false, detail: 'the connection closed' }, { ...paired(ALL), connected: false }]) {
      await m.render(settings(conn));
      assert.equal(said(m.host), "This window can't tell until Delphi answers.");
      assert.deepEqual(lines(m.host), none);
      assert.equal(byText(m.host, 'summary', 'Details'), null);
    }
    for (const conn of [{ connected: true, detail: '' }, { connected: true, detail: '', paired: null, grants: ALL, unpaired_because: 'the key was refused' }]) {
      await m.render(settings(conn));
      assert.match(said(m.host), /^This window can only read\. /);
      assert.deepEqual(lines(m.host), none);
      assert.equal(byText(m.host, 'summary', 'Details'), null);
    }
    await m.render(settings(paired(['read', 'answer'])));
    assert.deepEqual(lines(m.host), PERMISSIONS.map(([w, g]) => [w, g === 'read' || g === 'answer' ? 'on' : 'off']));
  } finally { await m.unmount(); }
});

test('specs/151 AC-A6-8, AC-A6-14: two workspaces of one home show the same list, which names no project and no workspace', async () => {
  const at = (name: string): Info => ({ ...fixtureInfo(), workspace_name: name, projects: [{ name: `${name}-project`, root: `~/${name}`, home: true }] });
  const text = (host: unknown) => find(host as never, isList)!.textContent;
  const m = await mount(settings(paired(['read', 'request']), at('harbour')));
  try {
    const first = [text(m.host), lines(m.host)];
    await m.render(settings({ ...paired(['read', 'request']), epoch: 2 }, at('orchard')));
    assert.deepEqual([text(m.host), lines(m.host)], first);
    assert.ok(!/harbour|orchard/.test(text(m.host)));
  } finally { await m.unmount(); }
});

test('specs/151 §14.7: drawing the list asks for nothing of its own, offers no change, and keeps the key\'s name behind Details', async () => {
  // `onMove` asks nothing: it listens for the window moving, and the tab without the list does.
  // Every call Settings makes to the bridge is recorded: a tab without the list, then the one with it.
  const recorder = (asked: string[]) => new Proxy({ kind: 'app' } as Record<string, unknown>, { get: (t, k) => (k === 'kind' ? t.kind : k === 'onMove' ? undefined : async () => { asked.push(String(k)); return {}; }) }) as unknown as Bridge;
  const [without, withList]: [string[], string[]] = [[], []];
  const other = await mount(<Settings bridge={recorder(without)} info={null} conn={paired(['read'])} prefs={DEFAULTS} update={() => {}} tab="connectors" />);
  assert.equal(find(other.host, isList), null);
  await other.unmount();
  const m = await mount(settings(paired(['read']), fixtureInfo(), recorder(withList)));
  try {
    assert.ok(without.length > 0, 'the recorder sees calls');
    assert.deepEqual(withList, without);
    const list = find(m.host, isList)!;
    assert.equal(all(list, (e) => ['button', 'input', 'select', 'a'].includes(e.tagName)).length, 0, 'nothing to press');
    const details = find(list, (e) => e.tagName === 'details')!;
    assert.ok(details.textContent.includes(KEY), 'Details names the key');
    assert.ok(!list.textContent.replace(details.textContent, '').includes(KEY), 'and nothing else does');
    // §14.6 item 6's words, and the grants' own names, are not in what a person reads here.
    assert.ok(!/daemon|launchd|socket|grant|scope|app-key/i.test(list.textContent));
  } finally { await m.unmount(); }
});

test('specs/151 §14.7 item 1: the list is under Workspace & Appearance, and a hidden character in the key\'s name is shown', async () => {
  const m = await mount(<Settings bridge={null} info={null} conn={{ ...paired(['read']), paired: 'app-\u202e01' }} prefs={DEFAULTS} update={() => {}} />);
  try {
    assert.equal(find(m.host, isList), null);
    await act(async () => { click(byText(m.host, 'button', 'Workspace & Appearance')!); await sleep(0); });
    const list = find(m.host, isList)!;
    assert.equal(lines(list).length, 9);
    assert.ok(!list.textContent.includes('\u202e'));
  } finally { await m.unmount(); }
});

test('specs/151 §16.1: on every tab, Settings says the window only reads exactly when it is connected and not paired', async () => {
  const says = /read[- ]only|only reads?\b|narrator/i;
  // Other uses of these words that may stay, each about something else than this window: none today. Name a new one here.
  const elsewhere: string[] = [];
  const answers = { kind: 'app', session: async () => ({ mode: 'default', running_tasks: [] }), usage: async () => ({ rows: [] }), settings: async () => ({}) } as unknown as Bridge;
  const states: [string, Conn, boolean][] = [
    ['paired, every grant', paired(ALL), false],
    ['paired, read alone', paired(['read']), false],
    ['paired, no grant', paired([]), false],
    ['not paired', { connected: true, detail: '', paired: null, grants: [] }, true],
    ['not connected', { connected: false, detail: 'No daemon is running' }, false],
  ];
  for (const [state, conn, reads] of states) {
    const said: string[] = [];
    for (const tab of ['connectors', 'routing', 'workspace', 'toml'] as const) {
      const m = await mount(<Settings bridge={answers} info={fixtureInfo()} conn={conn} prefs={DEFAULTS} update={() => {}} tab={tab} />);
      try {
        const page = elsewhere.reduce((t, words) => t.replaceAll(words, ''), html(m.host));
        if (says.test(page)) said.push(tab);
      } finally { await m.unmount(); }
    }
    assert.deepEqual(said, reads ? ['workspace'] : [], `${state}: the tabs that say the window only reads`);
  }
});
