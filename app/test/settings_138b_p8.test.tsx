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
import { CANONICAL_ROLES, settingsCannot, settingsOf } from '../src/settings.ts';
import { readFileSync } from 'node:fs';
import type { Conn } from '../src/types.ts';
import { assertInert } from './hostile.ts';
import { all, byText, html, installDom } from './mount-dom.ts';

const doc = installDom();
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const info = fixtureInfo();
/**
 * Red-team t_0015 P1-2: the methods as the window is told them. The daemon's hello names `app.settings_get` (its owed reads,
 * `OWED_READS` in crates/delphi-core/src/app_keys.rs); the bridge hands the window `window_names` of that list (app/src-tauri/src/
 * bridge.rs: `app.` taken off, the first `_` made a `.`; its own test holds the Rust side). Built here from the daemon's source.
 */
const helloMethods = (): string[] => {
  const src = readFileSync(new URL('../../crates/delphi-core/src/app_keys.rs', import.meta.url), 'utf8');
  const line = src.split('\n').find((l) => l.includes('pub const OWED_READS'))!;
  return [...line.split('=')[1]!.matchAll(/"([^"]+)"/g)].map((x) => x[1]!);
};
const windowNames = (m: string[]) => m.filter((x) => x.startsWith('app.')).map((x) => x.slice(4)).map((x) => (x === 'approval_resolve' ? 'answer' : x.replace('_', '.')));
const paired: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read'], methods: windowNames(helloMethods()), epoch: 1 };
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
/** Where everything sits: each table row's first cell and cell count, then each section's label and heading, in document order. */
const layout = (host: unknown) => [
  ...all(host as never, (e) => e.tagName === 'tr').map((r) => `${all(r as never, (e) => e.tagName === 'td' || e.tagName === 'th').length}:${all(r as never, (e) => e.tagName === 'td' || e.tagName === 'th')[0]?.textContent}`),
  ...all(host as never, (e) => e.tagName === 'section' || e.className.includes('setting-row')).map((e) => (e.tagName === 'section' ? `section:${e.getAttribute?.('aria-label') ?? ''}` : 'row')),
];
const NO_CHANGE = /(>|\s)(Change|Narrow|Accept|Dismiss|Apply|Save|Reset)(<|\s)/;

test("spec 138b P8 row 40: Settings draws each role's shipped tier, override and tier in force from app.settings_get, and offers no change", async () => {
  const asked = { n: 0 };
  const m = await mount(<Settings bridge={bridgeOf(async () => reply(), asked)} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    assert.equal(asked.n, 1, 'one read when shown');
    // The daemon's canonical order, whatever the reply's order; a role the reply lacks keeps its row with `—`.
    assert.deepEqual(cells(m.host).slice(0, 12), ['orchestrator', '—', '—', '—', 'builder', 'workhorse', 'fast', 'fast', 'architect', 'frontier', 'none', 'frontier']);
    const page = html(m.host);
    assert.ok(page.includes('Pace: <strong>frugal</strong>'), 'the pace');
    assert.ok(page.includes('Tokens used this mission: <strong>2.5k tokens</strong>') && page.includes('Council token ceiling: <strong>400k tokens</strong>'), 'tokens');
    assert.ok(page.includes('Setting proposals: <strong>2 waiting for your yes · answered at a terminal</strong>'), 'a count, answered at a terminal');
    for (const how of ['/settings set role_tier.&lt;role&gt; &lt;tier&gt;', 'delphi chat, /pace', 'config.toml [budget] council_budget_tokens, read when the daemon starts', '/settings accept &lt;n&gt;', '◆ through /ratify']) assert.ok(page.includes(how), `names ${how}`);
    assert.ok(!page.includes('$') && !/usd/i.test(page), 'no money');
    // Settings changes nothing: the only buttons on this tab are the four tab pills.
    const buttons = all(m.host as never, (e) => e.tagName === 'button').map((e) => e.textContent);
    assert.deepEqual(buttons, ['Connectors & CLIs', 'Routing & Quotas', 'Workspace & Appearance', 'config.toml']);
    assert.ok(!NO_CHANGE.test(page), 'no Change, Narrow or Accept control');
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: the rows hold their place while the read is out, and a refresh keeps them until the reply', async () => {
  let release: (v: unknown) => void = () => {};
  const asked = { n: 0 };
  const held = () => new Promise((r) => { release = r; });
  const bridge = bridgeOf(held, asked);
  const m = await mount(<Settings bridge={bridge} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const loading = layout(m.host);
    assert.equal(all(m.host as never, (e) => e.tagName === 'tr').length, CANONICAL_ROLES.length + 1, 'a row for each canonical role, and the head, before the reply');
    assert.ok(html(m.host).includes('Pace: <strong>…</strong>'), 'the values wait in place');
    await act(async () => { release(reply()); await sleep(0); });
    assert.deepEqual(layout(m.host), loading, 'loaded: every row and section where it was');
    assert.equal(cells(m.host)[8], 'architect');
    // A refresh is a new attachment on the SAME bridge object: a second read goes out, and the drawn values stay until it answers.
    await m.render(<Settings bridge={bridge} info={info} conn={{ ...paired, epoch: 2 }} prefs={DEFAULTS} update={() => {}} tab="routing" />);
    assert.equal(asked.n, 2, 'the refresh asks again');
    assert.deepEqual(layout(m.host), loading, 'refreshing: nothing moves');
    assert.equal(cells(m.host)[9], 'frontier', 'no row empties on a refresh');
    assert.ok(html(m.host).includes('Pace: <strong>frugal</strong>'));
    // The second reply is partial and in another order: the rows stay where they were, the role it lacks shows `—`.
    await act(async () => { release(reply({ pace: 'sprint', roles: [{ role: 'advocate', shipped: 'fast', override: null, effective: 'fast' }, { role: 'builder', shipped: 'workhorse', override: null, effective: 'workhorse' }] })); await sleep(0); });
    assert.deepEqual(layout(m.host), loading, 'a partial, reordered reply moves no row');
    assert.ok(html(m.host).includes('Pace: <strong>sprint</strong>'));
    assert.deepEqual(cells(m.host).slice(4, 12), ['builder', 'workhorse', 'none', 'workhorse', 'architect', '—', '—', '—']);
    assert.deepEqual(cells(m.host).slice(-4), ['advocate', 'fast', 'none', 'fast']);
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: a malformed reply keeps the last good values and says so; a bad Council cap is never shown as off', async () => {
  const good = reply();
  const answers: unknown[] = [good, reply({ tokens: { ...good.tokens, council_cap: 'unlimited' } }), reply({ roles: [{ role: 'builder', shipped: 7, override: null, effective: 'fast' }] })];
  let n = 0;
  const bridge = bridgeOf(async () => answers[n++]);
  const m = await mount(<Settings bridge={bridge} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const first = html(m.host);
    assert.ok(first.includes('Council token ceiling: <strong>400k tokens</strong>'));
    for (const epoch of [2, 3]) {
      await m.render(<Settings bridge={bridge} info={info} conn={{ ...paired, epoch }} prefs={DEFAULTS} update={() => {}} tab="routing" />);
      const page = html(m.host);
      assert.ok(page.includes('Council token ceiling: <strong>400k tokens</strong>') && !page.includes('<strong>off</strong>'), `epoch ${epoch}: the last good cap, never off`);
      assert.ok(page.includes('the values shown are the last it read'), `epoch ${epoch}: the error is said`);
      assert.deepEqual(cells(m.host).slice(4, 8), ['builder', 'workhorse', 'fast', 'fast'], `epoch ${epoch}: the last good role row`);
    }
  } finally { await m.unmount(); }
  for (const cap of ['unlimited', -1, 1.5, {}]) assert.equal(settingsOf(reply({ tokens: { used: 1, calls: 1, council_cap: cap } })), null, `cap ${String(cap)}`);
  assert.equal(settingsOf(reply({ tokens: { used: 1, calls: 1 } })), null, 'a missing cap is not off');
  assert.equal(settingsOf(reply({ tokens: { used: 1, calls: 1, council_cap: null } }))?.tokens.councilCap, null, 'null is off');
  for (const row of [{ role: 'builder' }, { role: 'nobody', shipped: 'a', override: null, effective: 'a' }, { role: 'builder', shipped: 'a', override: 3, effective: 'a' }, null]) {
    assert.equal(settingsOf(reply({ roles: [row] })), null, JSON.stringify(row));
  }
  assert.equal(settingsOf(reply({ roles: [good.roles[0], good.roles[0]] })), null, 'a role twice');
});

test('spec 138b P8 row 40: a refusal after a good read clears the values and shows the unavailable state', async () => {
  let n = 0;
  const bridge = bridgeOf(async () => { n += 1; if (n === 2) throw new Error('the daemon refused (-32001): this key does not hold `read`'); return reply(); });
  const m = await mount(<Settings bridge={bridge} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const shape = layout(m.host);
    assert.ok(html(m.host).includes('Pace: <strong>frugal</strong>'));
    // Hello unchanged (still lists `read`): only the attachment is new.
    await m.render(<Settings bridge={bridge} info={info} conn={{ ...paired, epoch: 2 }} prefs={DEFAULTS} update={() => {}} tab="routing" />);
    const page = html(m.host);
    assert.ok(!page.includes('frugal') && !page.includes('frontier') && !page.includes('400k'), 'no value of the earlier read remains');
    assert.ok(page.includes('Pace: <strong>—</strong>') && page.includes('may not read these settings now'), 'the unavailable state, with the reason');
    assert.deepEqual(cells(m.host).slice(8, 12), ['architect', '—', '—', '—']);
    assert.deepEqual(layout(m.host), shape, 'and nothing moves');
    // Answered again at the next attachment.
    await m.render(<Settings bridge={bridge} info={info} conn={{ ...paired, epoch: 3 }} prefs={DEFAULTS} update={() => {}} tab="routing" />);
    assert.ok(html(m.host).includes('Pace: <strong>frugal</strong>'), 'a later good read shows again');
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: the stylesheet keeps the status line one reserved line and the cells unwrapped (AC-18)', () => {
  const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
  const rule = (sel: string) => new RegExp(`(^|\\n)${sel.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}\\s*\\{([^}]*)\\}`).exec(css)?.[2] ?? '';
  assert.match(rule('.settings-note'), /height: 1\.5em/);
  assert.match(rule('.settings-note'), /white-space: nowrap/);
  assert.match(rule('.settings-note'), /text-overflow: ellipsis/);
  assert.match(rule('.settings-tiers th, .settings-tiers td'), /white-space: nowrap/);
  assert.match(rule('.settings-tiers'), /table-layout: fixed/);
  assert.match(rule('.settings-values .setting-row'), /flex-wrap: nowrap/);
  assert.match(rule('.settings-values .setting-row > span'), /white-space: nowrap/);
});

test('spec 138b P8: the Settings markup carries the classes the stylesheet holds steady', async () => {
  const m = await mount(<Settings bridge={bridgeOf(async () => reply())} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    const has = (c: string) => all(m.host as never, (e) => e.className.split(' ').includes(c)).length;
    assert.deepEqual([has('settings-note'), has('settings-tiers'), has('settings-values')], [1, 1, 1]);
  } finally { await m.unmount(); }
});

test('spec 138b P8 row 40: every daemon string is drawn inert', async () => {
  const short = '<img src=x onerror=alert(1)>‮x';
  const hostile = reply({ roles: [{ role: 'builder', shipped: short, override: short, effective: short }, { role: 'scout', shipped: `‮${short.slice(0, 20)}`, override: null, effective: 'x' }], pace: short });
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

test('spec 138b P8 row 40: on a daemon without app.settings_get the notice holds the same layout, and nothing is asked', async () => {
  const asked = { n: 0 };
  const loaded = await mount(<Settings bridge={bridgeOf(async () => reply())} info={info} conn={paired} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  const shape = layout(loaded.host);
  await loaded.unmount();
  const old: Conn = { ...paired, methods: windowNames(helloMethods().filter((x) => x !== 'app.settings_get')) };
  const m = await mount(<Settings bridge={bridgeOf(async () => reply(), asked)} info={info} conn={old} prefs={DEFAULTS} update={() => {}} tab="routing" />);
  try {
    assert.equal(asked.n, 0, 'an older daemon is not asked');
    const page = html(m.host);
    assert.ok(page.includes('This daemon must be updated to show these settings here'), 'the update notice');
    assert.deepEqual(layout(m.host), shape, 'the notice: the same rows and sections as the values');
    assert.deepEqual(cells(m.host).slice(0, 4), ['orchestrator', '—', '—', '—']);
    assert.ok(page.includes('Pace: <strong>—</strong>'), 'the other rows keep their place');
    assert.ok(!byText(m.host, 'button', 'Update'), 'no button: the update is done at a terminal');
  } finally { await m.unmount(); }
  // The hello as a current daemon sends it, through the window's names: never said to need an update.
  assert.ok(paired.methods!.includes('settings.get'), String(paired.methods));
  assert.equal(settingsCannot('app', paired), '');
  assert.match(settingsCannot('app', { ...paired, methods: undefined }), /must be updated/);
  assert.match(settingsCannot('app', { ...paired, grants: [] }), /does not hold `read`/);
  assert.match(settingsCannot('app', { connected: true, detail: '', paired: null }), /paired key/);
});

test('spec 138b P8: the app keeps the daemon\'s canonical role order', () => {
  const src = readFileSync(new URL('../../crates/delphi-engine/src/frontmatter.rs', import.meta.url), 'utf8');
  const block = src.slice(src.indexOf('pub const ROLES'), src.indexOf('];', src.indexOf('pub const ROLES')));
  assert.deepEqual([...block.matchAll(/"([^"]+)"/g)].map((x) => x[1]), [...CANONICAL_ROLES]);
});
