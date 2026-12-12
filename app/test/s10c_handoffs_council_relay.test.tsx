// Spec 151 amendment 151-A3 §11.5 rows 14, 2-3 and 1, slice S10c: the Handoffs split view (app.handoff_list beside app.handoff_get),
// the Council detail's head (the record path beside the crumbs, a stance line a seat from its Round 2 recommendation), and the
// browser fixture's relayed cross-session message. Rendered and mounted.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act, createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import type { Bridge } from '../src/bridge.ts';
import { relayOf } from '../src/relay.ts';
import { handoffRows } from '../src/sessions.ts';
import type { Conn, Envelope, Info, OState } from '../src/types.ts';
import { stream } from '../src/view.ts';
import { byText, click, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { HandoffList, Handoffs } = await import('../src/screens/Handoff.tsx');
const { Council, STANCE_MAX, stanceLine, stanceWords } = await import('../src/screens/Council.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const A = 'ho_host_abcdef0123456789';
const B = 'ho_host_0123456789abcdef';
const listed = { handoffs: [{ handoff_id: A, host: 'codex', at: '2026-12-11T10:00:00.000Z', size_bytes: 900 }, { handoff_id: B, host: 'agy', at: '2026-12-11T09:00:00.000Z', size_bytes: 2048 }] };

test('specs/151 §11.5 row 14 (S10c): the handoff list is the split view\'s rows, the opened one marked, none resuming', () => {
  const rows = handoffRows(listed);
  const page = renderToStaticMarkup(createElement(HandoffList, { rows, active: B, onOpen: () => {} }));
  const buttons = [...page.matchAll(/<button([^>]*)>([\s\S]*?)<\/button>/g)];
  assert.equal(buttons.length, 2);
  assert.ok(buttons.every((b) => b[1]!.includes('class="split-row') && !/Resume/.test(b[2]!)));
  assert.ok(buttons[1]![1]!.includes('aria-current="true"') && !buttons[0]![1]!.includes('aria-current'), 'the opened one is marked');
  assert.ok(buttons[0]![2]!.includes('codex') && buttons[0]![2]!.includes(A));
  // The whole view: the list beside the detail, under the head bar; no breadcrumbs.
  const view = renderToStaticMarkup(createElement(Handoffs, { bridge: null, conn: { connected: false, detail: '' } }));
  assert.ok(view.includes('class="split-list"') && view.includes('class="split-detail"') && !view.includes('aria-label="Breadcrumb"'));
});

test('specs/151 §11.5 row 14 (S10c) mounted: choosing a row opens it beside the list, and the list stays', async () => {
  const reads: string[] = [];
  const bridge = { kind: 'app', workRead: async (what: string) => { reads.push(what); return what === 'handoffs' ? listed : null; } } as unknown as Bridge;
  // `read` without `private`: the body is not read, and the detail says why.
  const conn: Conn = { connected: true, detail: '', paired: 'app-k', grants: ['read'], methods: ['handoff.list', 'handoff.get'] };
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(createElement(Handoffs, { bridge, conn })); await sleep(5); });
  assert.ok(html(host).includes('Choose a handoff to read it before you resume it.'));
  const row = find(host, (e) => e.tagName === 'button' && (e.textContent ?? '').includes(B))!;
  await act(async () => { click(row); await sleep(5); });
  const got = html(host);
  assert.ok(got.includes('a private record') && got.includes(A), 'the detail beside a list that still shows every row');
  assert.ok(find(host, (e) => e.tagName === 'button' && e.getAttribute?.('aria-current') === 'true' && (e.textContent ?? '').includes(B)));
  assert.deepEqual(reads, ['handoffs'], 'no body read without the private grant');
  assert.equal(byText(host, 'button', 'Resume in this mission'), null);
  await act(async () => { root.unmount(); });
  doc.body.removeChild(host);
});

const info: Info = { workspace: '~/w', workspace_name: 'w', version: '0.7.1', roles: { orchestrator: { name: 'Athena', chassis: '•─•', face: '•─•' }, 'red-team': { name: 'Ares', chassis: '¬_¬', face: '¬_¬' } }, reduce_motion: false };
const council = (critiques: OState['councils'][number]['critiques'], path = 'missions/m1/councils/001.md'): OState => ({
  mission_id: 'm1', agents: {}, tasks: {}, nodes: {},
  councils: [{
    task_id: 'c1', proposition: 'Lock Option B chrome?', phase: 'decided', homogeneous: false, escalation: null, path, lenses: [], lens_note: '', synthesis: 'Adopt B.', unresolved: [], options: [],
    seats: [{ role: 'orchestrator', family: 'claude' }, { role: 'red-team', family: 'gemini' }],
    stances: [{ role: 'orchestrator', answered: true, text: 'Yes' }, { role: 'red-team', answered: true, text: 'With changes' }],
    critiques,
  }],
} as unknown as OState);

test('specs/151 §11.5 rows 2-3 (S10c): the record path sits beside the crumbs, and each seat has a stance line from its recommendation', () => {
  const page = renderToStaticMarkup(createElement(Council, { info, state: council([{ role: 'red-team', recommendation: 'proceed with changes', concur: false, findings: [], text: 'x' }]), events: [], light: false, pick: 0, view: 'detail' }));
  const head = /<div class="head-row"><nav[^>]*aria-label="Breadcrumb"[\s\S]*?<\/nav>(<span[^>]*>[^<]*<\/span>)<\/div>/.exec(page);
  assert.ok(head && head[1]!.includes('missions/m1/councils/001.md'), 'the path is in the crumbs\' row');
  assert.equal(page.split('missions/m1/councils/001.md').length - 1, 1, 'drawn once: no longer under the verdict');
  const grid = /aria-label="Where each seat stands">([\s\S]*?)<div class="seats">/.exec(page)![1]!;
  assert.ok(grid.includes('Recommends proceed with changes') && grid.includes('No Round 2 recommendation yet'));
  assert.equal(stanceLine(null), 'No Round 2 recommendation yet');
  // Red-team read of #1142, P2-4: the recommendation is cut at STANCE_MAX characters with an ellipsis and its hidden characters escaped,
  // in the stance line and in the seat's chip alike.
  const long = `proceed ${'x'.repeat(200)}`;
  assert.equal(Array.from(stanceWords(long)).length, STANCE_MAX);
  assert.ok(stanceWords(long).endsWith('…') && stanceWords('proceed') === 'proceed');
  const evil = `proceed\u202Eevil`;
  assert.ok(!stanceWords(evil).includes('\u202E') && stanceWords(evil).includes('\\u{202E}'));
  const cut = renderToStaticMarkup(createElement(Council, { info, state: council([{ role: 'red-team', recommendation: `${long}\u202E`, concur: false, findings: [], text: 'x' }]), events: [], light: false, pick: 0, view: 'detail' }));
  assert.ok(!cut.includes('x'.repeat(100)) && !cut.includes('\u202E'), 'neither the line nor the chip draws it whole or raw');
  assert.ok(cut.includes(`Recommends ${stanceWords(long)}`) && cut.includes(`recommends ${stanceWords(long)}`));
  // No critique in: no stance lines at all; no path: nothing beside the crumbs.
  const bare = renderToStaticMarkup(createElement(Council, { info, state: council([], ''), events: [], light: false, pick: 0, view: 'detail' }));
  assert.ok(!bare.includes('Where each seat stands') && !bare.includes('councils/'));
});

test('specs/151 §11.5 row 1 (S10c): the browser fixture carries one relayed message, from an agent, with no private record', () => {
  const sim = JSON.parse(readFileSync(new URL('../src/fixture/sim.json', import.meta.url), 'utf8')) as { state: OState; events: Envelope[] };
  const relays = sim.events.map(relayOf).filter((r) => r !== null);
  assert.equal(relays.length, 1);
  assert.equal(relays[0]!.record, null, 'agent text, not recorded operator words');
  const env = sim.events.find((e) => e.type === 'messenger.delivered')!.payload!.envelope as { scope: { private: boolean } };
  assert.equal(env.scope.private, false);
  assert.ok(stream(sim.events, sim.state).some((e) => e.kind === 'relayed' && e.role === 'messenger'), 'the stream draws it under the messenger');
});
