// Spec 146 §12.3: evidence for the `app (main)` rows of the parity ledger (missions/2026-12-03-app-control-plane-138a/146-parity-ledger.md)
// that had no named test: row 12 (a long reply read whole), row 50 (what each agent read) and row 58 (the app's own theme). Each test
// mounts the view with `react-dom/client` in the small DOM of test/mount-dom.ts and does the row's act with clicks. Events reach a view
// through the bridge, which escapes them (`escapeDeep`), so the hostile fixture is passed the same way.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement, type ReactNode } from 'react';
import { colorOf, fillOf } from '../src/avatar.ts';
import { fixtureInfo } from '../src/bridge.ts';
import { escapeDeep } from '../src/inert.ts';
import { DEFAULTS, load, save, type Prefs } from '../src/prefs.ts';
import type { Envelope, OState } from '../src/types.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { all, byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Activity } = await import('../src/screens/Activity.tsx');
const { Settings } = await import('../src/screens/Settings.tsx');
const { useLight } = await import('../src/App.tsx');

const info = fixtureInfo();
const state: OState = { mission_id: 'm-tides', agents: {}, nodes: {}, councils: [], approvals: {}, changes: [], tasks: {} };
const at = (n: number) => `2026-12-12T10:0${n}:00Z`;

async function mount(el: ReactNode) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); });
  return {
    host,
    render: async (next: ReactNode) => { await act(async () => { root.render(next); }); },
    press: async (label: string) => { const b = byText(host, 'button', label); assert.ok(b, `a button "${label}"`); await act(async () => { click(b); }); },
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}

test('spec 146 row 12 mounted: a long reply in Chat shows its start, and Show all draws the whole reply in place, inert', async () => {
  // A reply of 3,000 characters with the hostile fixture in its middle and a last line that only the whole reply holds.
  const text = `${'The tide tables, line by line. '.repeat(50)}\n\n${HOSTILE}\n\n${'More of the same. '.repeat(60)}THE LAST LINE`;
  const events = escapeDeep([
    { seq: 1, timestamp: at(0), type: 'task.created', agent: 'operator', task_id: 't1', payload: { source: 'operator', target: 'scout', prompt: 'the tide tables' } },
    { seq: 2, timestamp: at(1), type: 'task.output', agent: 'scout', task_id: 't1', payload: { role: 'scout', text } },
  ]) as Envelope[];
  const whole = Array.from((events[1]!.payload.text as string)).length;
  const m = await mount(createElement(Activity, { bridge: null, info, state, events, light: false }));
  try {
    const folded = html(m.host);
    assert.ok(folded.includes('The tide tables, line by line.'), 'the start of the reply is drawn');
    assert.ok(!folded.includes('THE LAST LINE'), 'a long reply is folded');
    // Spec 138b-A8 §19.4 item 1: "Show more", still with the reply's length.
    const label = `Show more (${whole.toLocaleString('en')} characters)`;
    assert.ok(byText(m.host, 'button', label), `the fold says how long the reply is: ${label}`);
    assert.equal(byText(m.host, 'button', label)!.getAttribute('aria-expanded'), 'false');
    assertInert(folded, 'the folded reply', false);

    await m.press(label);
    const open = html(m.host);
    assert.ok(open.includes('THE LAST LINE') && open.includes('More of the same.'), 'Show all draws the whole reply');
    assert.equal(byText(m.host, 'button', 'Show less')!.getAttribute('aria-expanded'), 'true');
    assertInert(open, 'the whole reply', false);

    await m.press('Show less');
    assert.ok(!html(m.host).includes('THE LAST LINE'), 'and folds again');
  } finally {
    await m.unmount();
  }
});

test("spec 146 row 50 mounted: Chat's Tool calls shows what each agent read, under that agent's name, and a hostile argument is drawn inert", async () => {
  const call = (seq: number, role: string, task: string, name: string, args: Record<string, unknown>): Envelope => ({
    seq, timestamp: at(seq), type: 'agent.block.complete', agent: role, task_id: task, payload: { role, block: { type: 'tool_call', name, arguments: args } },
  });
  const events = escapeDeep([
    { seq: 1, timestamp: at(1), type: 'task.output', agent: 'scout', task_id: 't1', payload: { role: 'scout', text: 'Here is what the tables say.' } },
    call(2, 'scout', 't1', 'Read', { file_path: '/work/tides/harbour-tables.md' }),
    call(3, 'builder', 't2', 'search_kb', { query: 'spring tide heights' }),
    call(4, 'builder', 't2', 'Read', { file_path: `/work/tides/${HOSTILE.slice(0, 120)}` }),
  ]) as Envelope[];
  const m = await mount(createElement(Activity, { bridge: null, info, state, events, light: false }));
  try {
    // Replies only, by default: the tool calls are one click away.
    assert.ok(!html(m.host).includes('harbour-tables.md'));
    await m.press('Tool calls');
    assert.equal(byText(m.host, 'button', 'Tool calls')!.getAttribute('aria-pressed'), 'true');
    const msgs = all(m.host, (e) => e.tagName === 'article');
    assert.equal(msgs.length, 3, 'one entry per tool call, and the reply is not among them');
    assert.ok(!html(m.host).includes('Here is what the tables say.'));
    // Each entry is headed by the agent that made the call, in the order they were made (a chat reads down).
    const who = msgs.map((a) => find(a, (e) => e.getAttribute('class') === 'msg-who')?.textContent);
    assert.deepEqual(who, [info.roles.scout?.name || 'scout', info.roles.builder?.name || 'builder', info.roles.builder?.name || 'builder']);
    // Its details say what it read: open each.
    for (const a of msgs) {
      const fold = find(a, (e) => e.tagName === 'button' && e.getAttribute('class') === 'tool-fold');
      assert.ok(fold && fold.textContent!.startsWith('Ran 1 tool call'), 'each call has its details folded under it');
      await act(async () => { click(fold!); });
    }
    const open = html(m.host);
    assert.ok(open.includes('Read {&quot;file_path&quot;:&quot;/work/tides/harbour-tables.md&quot;}') || open.includes('Read {"file_path":"/work/tides/harbour-tables.md"}'), 'the scout read the harbour tables');
    assert.ok(open.includes('search_kb') && open.includes('spring tide heights'), 'the builder searched the knowledge base');
    assertInert(open, 'the tool calls', false);
  } finally {
    await m.unmount();
  }
});

test("spec 146 row 58 mounted: the app's own theme is dark by default, light with the system, pinned from Settings, and readable in both", async () => {
  // The system's setting, as `window.matchMedia` reports it, and the listeners the window gave it.
  let systemLight = false;
  const heard = new Set<(e: { matches: boolean }) => void>();
  (globalThis as unknown as { window: Record<string, unknown> }).window.matchMedia = (q: string) => ({
    matches: q === '(prefers-color-scheme: light)' ? systemLight : false, media: q,
    addEventListener: (_: string, f: (e: { matches: boolean }) => void) => heard.add(f),
    removeEventListener: (_: string, f: (e: { matches: boolean }) => void) => heard.delete(f),
  });
  let light: boolean | null = null;
  const Probe = ({ theme }: { theme: Prefs['theme'] }) => { light = useLight(theme); return null; };
  const root = doc.documentElement;
  const m = await mount(createElement(Probe, { theme: DEFAULTS.theme }));
  try {
    assert.equal(DEFAULTS.theme, 'system', 'the window follows the system until told otherwise');
    assert.equal(light, false, 'a dark system: dark');
    assert.equal(root.getAttribute('data-theme'), null, 'following the system pins nothing');
    systemLight = true;
    await act(async () => { for (const f of [...heard]) f({ matches: true }); });
    assert.equal(light, true, 'the system turned light: so does the window');
    await m.render(createElement(Probe, { theme: 'dark' }));
    assert.equal(light, false);
    assert.equal(root.getAttribute('data-theme'), 'dark', 'Dark pins dark over a light system');
    await m.render(createElement(Probe, { theme: 'light' }));
    assert.equal(root.getAttribute('data-theme'), 'light');
    await m.render(createElement(Probe, { theme: 'system' }));
    assert.equal(root.getAttribute('data-theme'), null);
  } finally {
    await m.unmount();
  }

  // Settings' Workspace & Appearance tab sets it, and the choice is kept by this window.
  const patches: Partial<Prefs>[] = [];
  const s = await mount(createElement(Settings, { bridge: null, info, conn: { connected: false, detail: 'offline' }, prefs: DEFAULTS, update: (p: Partial<Prefs>) => patches.push(p), tab: 'workspace' }));
  try {
    assert.equal(byText(s.host, 'button', 'Follow the system')!.getAttribute('aria-pressed'), 'true');
    await s.press('Light');
    await s.press('Dark');
    await s.press('Follow the system');
    assert.deepEqual(patches, [{ theme: 'light' }, { theme: 'dark' }, { theme: 'system' }]);
  } finally {
    await s.unmount();
  }
  const kept = new Map<string, string>();
  const g = globalThis as unknown as { localStorage?: unknown };
  g.localStorage = { getItem: (k: string) => kept.get(k) ?? null, setItem: (k: string, v: string) => { kept.set(k, v); } };
  try {
    save({ ...DEFAULTS, theme: 'light' });
    assert.equal(load().theme, 'light', 'the choice is kept by this window');
  } finally {
    delete g.localStorage;
  }

  // The palette (specs/151 §15.2, held shade by shade by `colours.test.ts`), with text that reads (WCAG AA, 4.5:1) on every surface; and each role's name,
  // in its light text colour from the daemon's avatar table, readable on the light surfaces, its fill a separate, brighter colour.
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const block = (sel: RegExp) => { const b = css.slice(css.search(sel)); return b.slice(b.indexOf('{') + 1, b.indexOf('}')); };
  const own = (b: string) => Object.fromEntries([...b.matchAll(/--([\w-]+):\s*(#[0-9a-f]{6}|var\(--[\w-]+\))/gi)].map((x) => [x[1]!, x[2]!]));
  // A token that takes another's (`--text2: var(--text)`) is set once, in the first block, and follows it in light.
  const first = own(block(/^:root \{/m));
  const tokens = (b: string) => { const all: Record<string, string> = { ...first, ...own(b) }; const at = (v: string): string => { const m = /^var\(--([\w-]+)\)$/.exec(v); return m ? at(all[m[1]!]!) : v; }; return Object.fromEntries(Object.entries(all).map(([k, v]) => [k, at(v)])); };
  const dark = tokens('');
  const pinned = tokens(block(/^:root\[data-theme='light'\] \{/m));
  const system = tokens(block(/:root:not\(\[data-theme='dark'\]\) \{/));
  assert.deepEqual(system, pinned, 'light from the system and light pinned are the same palette');
  const lum = (hex: string) => {
    const [r, g, b] = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255).map((c) => (c <= 0.03928 ? c / 12.92 : ((c + 0.055) / 1.055) ** 2.4));
    return 0.2126 * r! + 0.7152 * g! + 0.0722 * b!;
  };
  const ratio = (a: string, b: string) => { const [x, y] = [lum(a), lum(b)].sort((p, q) => q - p); return (x! + 0.05) / (y! + 0.05); };
  for (const [name, t] of [['dark', dark], ['light', pinned]] as const) {
    for (const surface of ['bg', 'side', 'panel']) {
      for (const ink of ['text', 'text2', 'muted']) assert.ok(ratio(t[ink]!, t[surface]!) >= 4.5, `${name}: --${ink} on --${surface} is ${ratio(t[ink]!, t[surface]!).toFixed(2)}:1`);
    }
  }
  assert.ok(lum(dark.bg!) < lum(pinned.bg!), 'dark is dark and light is light');
  const roles = Object.keys(info.roles).filter((r) => r !== 'operator');
  assert.ok(roles.length >= 13, 'every role of the table');
  for (const r of roles) {
    for (const surface of ['#ffffff', pinned.bg!, pinned.panel!]) assert.ok(ratio(colorOf(info, r, true), surface) >= 4.5, `${r}'s name on ${surface} in light: ${ratio(colorOf(info, r, true), surface).toFixed(2)}:1`);
    assert.notEqual(fillOf(info, r, true), colorOf(info, r, true), `${r}: two light colours, a text colour and a brighter fill`);
    assert.equal(fillOf(info, r, false), colorOf(info, r, false), `${r}: one colour on dark`);
  }
});
