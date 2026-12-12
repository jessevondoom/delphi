// Spec 138b §18.2 P8, spec 146 row 40 (`/settings`): Settings shows each role's settings from the daemon's `app.settings_get`, read-only,
// under Routing & Quotas (spec 151 §2.5 item 2, the prototype's layout). Mounted with `react-dom/client` in the small DOM of
// test/mount-dom.ts. A reply reaches the view through the bridge, which escapes it (`inertBridge`), so the hostile fixture is passed the
// same way. The parity ledger cites this file for row 40.
import assert from 'node:assert/strict';
import { test } from 'node:test';
import { act, type ReactElement } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { settingsCannot, settingsOf } from '../src/settings.ts';
import type { Conn } from '../src/types.ts';
import { assertInert, HOSTILE } from './hostile.ts';
import { all, byText, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const info = fixtureInfo();
const paired: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read'], methods: ['owed.list', 'settings.get'] };
const reply = (over: Record<string, unknown> = {}) => ({
  mission_id: 'm1',
  roles: [
    { role: 'architect', shipped: 'frontier', override: null, effective: 'frontier' },
    { role: 'builder', shipped: 'workhorse', override: 'fast', effective: 'fast' },
  ],
  pace: 'frugal',
  tokens: { used: 2500, input: 2000, output: 500, cache_read: 0, cache_write: 0, thinking: 0, calls: 3, council_cap: 400000 },
  proposals: { waiting: 2 },
  ...over,
});

/** A bridge whose `settings` read answers with `answer` (a promise the test may hold), as the app's bridge hands it over: escaped. */
function bridgeOf(answer: () => Promise<unknown>, asked = { n: 0 }): Bridge {
  const raw = { kind: 'app', session: async () => ({}), usage: async () => ({ rows: [] }), settings: () => { asked.n += 1; return answer(); } } as unknown as Bridge;
  return { ...raw, settings: inertBridge(raw).settings } as Bridge;
}

async function mount(el: ReactElement) {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  await act(async () => { root.render(el); await sleep(0); });
  return {
    host,
    render: async (next: ReactElement) => { await act(async () => { root.render(next); await sleep(0); }); },
    unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); },
  };
}

const cells = (host: unknown) => all(host as never, (e) => e.tagName === 'td').map((e) => e.textContent);
const NO_CHANGE = /(>|\s)(Change|Narrow|Accept|Dismiss|Apply|Save|Reset)(<|\s)/;

test('spec 138b P8 row 40: Settings draws each role\'s shipped tier, override and tier in force from app.settings_get, and offers no change', async () => {
  const asked = { n: 0 };
  const m = await mount(<Settings bridge={bridgeOf(async () => reply(), asked)} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    assert.equal(asked.n, 1, 'one read when shown');
    assert.deepEqual(cells(m.host).slice(0, 8), ['architect', 'frontier', 'none', 'frontier', 'builder', 'workhorse', 'fast', 'fast']);
    const page = html(m.host);
    assert.ok(page.includes('Pace: <strong>frugal</strong>'), 'the pace');
    assert.ok(page.includes('Tokens used this mission: <strong>2.5k tokens</strong>') && page.includes('Council token ceiling: <strong>400k tokens</strong>'), 'tokens');
    assert.ok(page.includes('Setting proposals: <strong>2 waiting for your yes · answered at a terminal</strong>'), 'a count, answered at a terminal');
    for (const how of ['/settings set role_tier.&lt;role&gt; &lt;tier&gt;', 'delphi chat, /pace', 'delphi chat, /budget', '/settings accept &lt;n&gt;', '◆ through /ratify']) assert.ok(page.includes(how), `names ${how}`);
    assert.ok(!page.includes('$') && !/usd/i.test(page), 'no money');
    // Settings changes nothing: the only buttons on this tab are the four tab pills.
    const buttons = all(m.host as never, (e) => e.tagName === 'button').map((e) => e.textContent);
    assert.deepEqual(buttons, ['Connectors & CLIs', 'Routing & Quotas', 'Workspace & Theme', 'config.toml']);
    assert.ok(!NO_CHANGE.test(page), 'no Change, Narrow or Accept control');
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: the rows hold their place while the read is out, and a refresh keeps them until the reply', async () => {
  let release: (v: unknown) => void = () => {};
  const held = () => new Promise((r) => { release = r; });
  const m = await mount(<Settings bridge={bridgeOf(held)} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const known = Object.keys(info.roles).length;
    const waiting = all(m.host as never, (e) => e.tagName === 'tr').length;
    assert.equal(waiting, known + 1, 'a row for each role the window knows, and the head, before the reply');
    assert.ok(html(m.host).includes('Pace: <strong>…</strong>'), 'the values wait in place');
    await act(async () => { release(reply()); await sleep(0); });
    assert.equal(cells(m.host)[0], 'architect');
    // A refresh (a reconnect) asks again; the drawn values stay until the new reply.
    await m.render(<Settings bridge={bridgeOf(held)} info={info} conn={{ ...paired, epoch: 2 } as Conn} prefs={DEFAULTS} update={() => {}} tab="routing" />);
    assert.equal(cells(m.host)[0], 'architect', 'no row empties on a refresh');
    assert.ok(html(m.host).includes('Pace: <strong>frugal</strong>'));
    await act(async () => { release(reply({ pace: 'sprint' })); await sleep(0); });
    assert.ok(html(m.host).includes('Pace: <strong>sprint</strong>'));
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: every daemon string is drawn inert', async () => {
  const short = '<img src=x onerror=alert(1)>‮x';
  const hostile = reply({ roles: [{ role: short, shipped: short, override: short, effective: short }, { role: HOSTILE, shipped: 'x', override: null, effective: 'x' }], pace: short });
  const m = await mount(<Settings bridge={bridgeOf(async () => hostile)} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const page = html(m.host);
    assertInert(page, 'Settings, role tiers', false);
    assert.ok(page.includes('&lt;img src=x onerror=alert(1)&gt;\\u{202E}x'), 'drawn as escaped text');
    assert.ok(!page.includes('‮'), 'no raw bidirectional mark');
  } finally { await m.unmount(); }
  // A reply not of the daemon's shape is not drawn.
  assert.equal(settingsOf({ roles: 'x', pace: 'a', tokens: { used: 1, calls: 1 }, proposals: { waiting: 0 } }), null);
  assert.equal(settingsOf({ roles: [], pace: 'a', tokens: { used: -1, calls: 1 }, proposals: { waiting: 0 } }), null);
});

test('spec 138b P8 row 40: on a daemon without app.settings_get the notice takes the rows\' place, and nothing is asked', async () => {
  const asked = { n: 0 };
  const old: Conn = { ...paired, methods: ['owed.list'] };
  const m = await mount(<Settings bridge={bridgeOf(async () => reply(), asked)} info={info} conn={old} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    assert.equal(asked.n, 0, 'an older daemon is not asked');
    const page = html(m.host);
    assert.ok(page.includes('This daemon must be updated to show these settings here'), 'the update notice');
    const hold = all(m.host as never, (e) => e.className.includes('settings-hold'))[0];
    const rows = Object.keys(info.roles).length;
    assert.equal(hold?.style.minHeight, `${rows * 41 + 38}px`, 'the notice is the size of the rows it replaces');
    assert.ok(page.includes('Pace: <strong>—</strong>'), 'the other rows keep their place');
    assert.ok(!byText(m.host, 'button', 'Update'), 'no button: the update is done at a terminal');
  } finally { await m.unmount(); }
  assert.match(settingsCannot('app', { ...paired, methods: undefined }), /must be updated/);
  assert.match(settingsCannot('app', { ...paired, grants: [] }), /does not hold `read`/);
  assert.match(settingsCannot('app', { connected: true, detail: '', paired: null }), /paired key/);
  assert.equal(settingsCannot('app', paired), '');
});
