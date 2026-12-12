// Spec 151 amendment 151-A3 (§11.1 item 1, §11.3 items 1-3, OD-7), slice S7-fix: Pin Notebook and Approve Direction are gone,
// Quarantine is not in the app, and Settings shows and never changes, with token use in place of dollars. Rendered and mounted.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act, type ReactElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { roleRows, usageFacts } from '../src/team.ts';
import type { Conn, OState } from '../src/types.ts';
import { byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Missions } = await import('../src/screens/Missions.tsx');
const { Output } = await import('../src/screens/Output.tsx');
const { Settings } = await import('../src/screens/Settings.tsx');
const { AgentPage, TeamBody } = await import('../src/screens/Team.tsx');

const H = '0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef';
const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));

async function mount(el: ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); await sleep(0); });
  return { host, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/151 §11.1 item 1 (S7-fix): the mission notebook has no Pin Notebook, and Continue in Chat stays', async () => {
  const conn: Conn = { connected: true, detail: '', paired: 'app-k', grants: ['read'], methods: ['missions.list'] };
  const bridge = {
    kind: 'app',
    workRead: async (what: string) => (what === 'missions' ? { mission_id: 'm-now', session_id: 's2', session_blake3: H, missions: [{ mission_id: 'm-now', last_active: null, open: true, held: false, current: true, mission_blake3: H }] } : {}),
    nonce: async () => 'n', guardRearm: async () => 'n',
  } as unknown as Bridge;
  const m = await mount(<Missions bridge={bridge} conn={conn} where="w1" onChat={() => {}} />);
  const open = byText(m.host, 'button', 'Open Notebook →');
  assert.ok(open, 'the current mission offers its notebook');
  await act(async () => { click(open!); await sleep(0); });
  const page = html(m.host);
  assert.ok(page.includes('Continue in Chat') && page.includes('notebook-title'), 'the notebook is open');
  assert.ok(!page.includes('Pin Notebook'), 'Pin Notebook is removed, not drawn as Not live yet');
  await m.unmount();
});

test('specs/151 §11.1 item 1 (S7-fix): a picture in Work Output opens without Approve Direction', async () => {
  const state = { mission_id: 'm1', agents: {}, nodes: {}, councils: [], tasks: {}, changes: [{ at_ms: Date.parse('2026-12-11T10:00:00Z'), summary: 'the hero picture', files: ['out/hero.png'], role: 'writer' }] } as unknown as OState;
  const m = await mount(<Output bridge={null} info={null} state={state} light={false} />);
  const open = find(m.host, (e) => e.tagName === 'button' && e.getAttribute('aria-label') === 'Open the hero picture');
  assert.ok(open, 'the picture has a thumbnail to open');
  await act(async () => { click(open!); await sleep(0); });
  const page = html(m.host);
  assert.ok(page.includes('the hero picture') && page.includes('out/hero.png'), 'the item is open');
  assert.ok(!page.includes('Approve Direction'), 'Approve Direction is removed');
  await m.unmount();
});

test('specs/151 §11.3 item 1 (S7-fix): no Quarantine on the agent page or in Agents & Skills', () => {
  const info = fixtureInfo();
  const rows = roleRows(Object.keys(info.roles), [], {}, null);
  const page = renderToStaticMarkup(<AgentPage bridge={null} info={info} light={false} a={rows.find((r) => r.role === 'builder')!} home={{ label: 'Agents & Skills', go: () => {} }} fresh="x" />);
  const body = renderToStaticMarkup(<TeamBody info={info} light={false} agents={rows} skills={[]} problem="" filter="" setFilter={() => {}} open={() => {}} />);
  assert.ok(!/Quarantine/i.test(page) && !/Quarantine/i.test(body), 'quarantine stays at chat /quarantine');
});

test('specs/151 §11.3 item 2 (S7-fix): Settings shows and never changes; each row is set at a terminal, naming the command', () => {
  const draw = (tab: 'routing' | 'workspace', still?: boolean) => renderToStaticMarkup(<Settings bridge={null} info={{ ...fixtureInfo(), reduce_motion: false }} conn={{ connected: false, detail: 'offline' }} prefs={DEFAULTS} update={() => {}} tab={tab} still={still} />);
  const routing = draw('routing');
  const workspace = draw('workspace', true);
  for (const h of [routing, workspace]) {
    assert.ok(!/>Change<|>Narrow</.test(h), 'no Change or Narrow control');
    assert.ok(!h.includes('Not live yet'), 'no Not live yet control on these rows');
    assert.ok(!/the console/.test(h), 'the frozen console is not where the operator is sent');
  }
  assert.match(routing, /<code>assignment<\/code><span class="rel-time push">set at a terminal: <span class="mono">config\.toml<\/span>/);
  assert.match(routing, /<code>max_cost_class ◆<\/code><span[^>]*>set at a terminal: <span class="mono">config\.toml, then \/ratify</);
  assert.match(routing, /<code>budget cap<\/code><span[^>]*>set at a terminal: <span class="mono">delphi chat, \/budget or \/settings</);
  assert.ok(routing.includes('use <span class="mono">delphi chat</span> in a terminal'));
  // The window's own still state (App's), not only the environment flag: on from /reduce-motion or the system while the flag is off (red-team P2-a).
  assert.match(workspace, /Reduce motion: <strong>on<\/strong> <span class="rel-time">\(in this window: /, 'read-only, the window\'s computed state');
  assert.match(draw('workspace', false), /Reduce motion: <strong>off<\/strong>/);
  assert.match(draw('workspace'), /Reduce motion: <span class="rel-time">not read<\/span>/);
  assert.match(workspace, /Daemon guardrails \(narrowing only\)<\/span><span[^>]*>set at a terminal: <span class="mono">delphi chat, \/permissions</);
  assert.ok(workspace.includes('<code>[theme] name</code></span><span class="rel-time push">set at a terminal'));
  assert.ok(workspace.includes('<code>[privacy] default_mode</code></span><span class="rel-time push">set at a terminal'));
});

test('specs/151 §11.3 item 3, OD-7 (S7-fix): token use replaces the dollar rows, and the cap is only "set at a terminal"', async () => {
  const reply = { mission_id: 'm1', rows: [{ key: 'm1', calls: 3, input_tokens: 1200, cache_read_tokens: 300, cache_write_tokens: 0, output_tokens: 500, thinking_tokens: 0, cost_usd: 9.99 }], budget: { cap_usd: 25, spent_usd: 9.99 } };
  assert.deepEqual(usageFacts(reply), [
    { label: 'Tokens used', value: '2k tokens' }, { label: 'Input', value: '1.2k tokens' }, { label: 'Output', value: '500 tokens' },
    { label: 'Cache read', value: '300 tokens' }, { label: 'Model calls', value: '3' },
  ]);
  assert.deepEqual(usageFacts({ rows: [] }), []);
  assert.deepEqual(usageFacts('nonsense'), []);
  const conn: Conn = { connected: true, detail: '' };
  const bridge = {
    kind: 'app',
    session: async () => ({ mission_id: 'm1', mode: 'default', budget: { cap_usd: 25, spent_usd: 9.99, available_usd: 15.01 }, running_tasks: [] }),
    usage: async () => reply,
  } as unknown as Bridge;
  const m = await mount(<Settings bridge={bridge} info={null} conn={conn} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  await act(async () => { await sleep(0); });
  const page = html(m.host);
  assert.ok(page.includes('<dt>Tokens used</dt><dd>2k tokens</dd>') && page.includes('<dt>Model calls</dt><dd>3</dd>'), 'the mission\'s token use');
  assert.ok(!page.includes('$') && !/Budget cap<\/dt>|Spent<\/dt>|Still available/.test(page), 'no dollar figure anywhere');
  assert.ok(page.includes('The budget cap is set at a terminal'));
  await m.unmount();
});
