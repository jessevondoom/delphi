// Spec 138b P1 (AC-6): the project history in the app, under the `private` grant. Without it the view says what the grant is and
// how to give it, and shows nothing else; with it, the records are drawn inert; with history off it says so and nothing else; nothing
// in the view exports, copies, pins or saves.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { escapeDeep } from '../src/inert.ts';
import { fixtureBridge, inertBridge, type Bridge } from '../src/bridge.ts';
import { privateWords } from '../src/owed.ts';
import { History, HistoryBody, type HistoryView } from '../src/screens/History.tsx';
import type { Conn } from '../src/types.ts';
import { HOSTILE, assertInert } from './hostile.ts';

const app = { kind: 'app' } as unknown as Bridge;
const base: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'request', 'answer', 'control'], methods: ['owed.list', 'answer'] };
const held: Conn = { ...base, grants: [...base.grants!, 'private'], methods: [...base.methods!, 'notes.get'] };
const records: HistoryView = {
  state: 'records', message: null, project: 'default', capture: 'on', total: 2, hidden: 0, verified: 2, chain_broken: 0, unverifiable: 0,
  records: [
    { id: 'hr_2', at: '2026-12-05T10:00:00Z', mission: 'm1', trigger: 'merge', kind: 'exchange', status: 'verified', prompt: { text: `ship it ${HOSTILE}`, cut: false }, reply: { label: 'the agent said', asked: 'a', did: 'd', open: 'o' }, outcome: { value: 'done', provenance: 'observed' }, artifacts: [] },
    { id: 'hr_1', at: '2026-12-04T10:00:00Z', mission: 'm1', trigger: 'research', kind: 'exchange', status: 'verified', prompt: null, reply: null, outcome: { value: 'done', provenance: 'self-reported' }, artifacts: [{ artifact: 'kb/x.md', log: 'l' }] },
  ],
  report: { text: 'Two exchanges.', error: null },
};

test('spec 138b AC-6 History without `private` says what the grant is and how to give it, and shows nothing else', () => {
  const html = renderToStaticMarkup(createElement(History, { bridge: app, conn: base }));
  assert.ok(html.includes('`private` grant') && html.includes('delphi app grant &#x27;app-0a1b2c&#x27; private'), html);
  assert.ok(!html.includes('Reading the history') && !html.includes('hr_'), 'nothing is read or drawn without the grant');
  // An older daemon has no `private` at all: update it. No key: pair first. Sample data: nothing to read.
  assert.match(privateWords({ ...held, methods: undefined }, 'app'), /must be updated/);
  assert.match(privateWords({ ...base, paired: null }, 'app'), /no paired key/);
  assert.match(privateWords(held, 'fixture'), /Sample data/);
  assert.equal(privateWords(held, 'app'), '');
  // A key name not of the daemon's form is never put in the command (red-team read of #1049).
  for (const bad of ['app-0a1b2c; rm -rf ~', '$(id)', "x'y", 'app-0A1B2C']) {
    const w = privateWords({ ...base, paired: bad }, 'app');
    assert.ok(!w.includes(bad) && w.includes('delphi app grant <name> private'), w);
  }
});

test('spec 138b AC-6 History with `private` draws the records inert and offers no export, copy, pin or save', () => {
  const html = renderToStaticMarkup(createElement(HistoryBody, { view: escapeDeep(records) }));
  assertInert(html, 'History');
  assert.ok(html.includes('hr_2') && html.includes('Project report') && html.includes('Two exchanges.'), html);
  assert.ok(!/<button/.test(html), 'the records carry no button at all');
  const src = readFileSync(new URL('../src/screens/History.tsx', import.meta.url), 'utf8').replace(/\/\*[\s\S]*?\*\//g, '').replace(/\/\/.*$/gm, '');
  assert.ok(!/export(Page)?\(|\bprint\(|clipboard|\bpin\b|\bsave\b|notes_pin|kb_save|\.request\(|\.answer\(/i.test(src.replace(/export (function|type)/g, '')), 'History holds no export, copy, pin or save');
  // The view reads once through the bridge's private read; the window never names the daemon's method.
  assert.ok(src.includes("bridge.privy('history')") && !src.includes('history.view'));
  // A switch between workspaces clears what was shown before it reads again, and the read follows the workspace (red-team read of #1049).
  assert.match(src, /useEffect\(\(\) => \{\s*setView\(null\);/);
  assert.match(src, /\[bridge, blocked, conn\.connected, conn\.paired, where\]/);
});

test('spec 138b AC-6 with history off the view says so and nothing else', () => {
  const html = renderToStaticMarkup(createElement(HistoryBody, { view: { state: 'off', message: 'history is off: [history] enabled in config.toml turns it on', records: [], report: { text: 'x' } } }));
  assert.equal(html, '<div class="empty">history is off: [history] enabled in config.toml turns it on</div>');
});

test('spec 138b AC-6 the bridge refuses a private read without a daemon, and escapes what it is given', async () => {
  const sample = await fixtureBridge();
  await assert.rejects(sample.privy('history'), /sample data/);
  const raw = { ...sample, privy: async () => ({ records: [{ id: '‮x' }] }) } as Bridge;
  const got = (await inertBridge(raw).privy('history')) as { records: { id: string }[] };
  assert.ok(!got.records[0]!.id.includes('‮'));
});
