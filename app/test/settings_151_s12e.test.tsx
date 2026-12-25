// Spec 151 §17.2 (slice S12e, AC-A6-17): Settings' first page in the prototype's layout, the check that a pasted key never leaves the
// window, the one card at the top of the column, and the connect card (spec 152). Mounted with `react-dom/client` in the small DOM of
// test/mount-dom.ts; every reply reaches the view through `inertBridge`. Every key here is made up.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { act } from 'react';
import type { Bridge } from '../src/bridge.ts';
import { fixtureInfo, inertBridge } from '../src/bridge.ts';
import { connectCommand, planOf, plainError, ranOf, unsureRun, updatesByConnect } from '../src/connect.ts';
import { DEFAULTS } from '../src/prefs.ts';
import { CONNECTOR_FIELDS, proposedOf, RATIFIED_BLOCKS, RATIFIED_KEYS, ratifyOff, REFUSED_WORDS, refusalOf, unsureApply, valueRefused } from '../src/ratify.ts';
import type { Conn } from '../src/types.ts';
import { all, click, dispatch, find, html, installDom } from './mount-dom.ts';

const doc = installDom();
(doc as unknown as { oninput: null }).oninput = null;
const { createRoot } = await import('react-dom/client');
const { Settings } = await import('../src/screens/Settings.tsx');

const sleep = (ms: number) => new Promise((r) => setTimeout(r, ms));
const H = 'c'.repeat(64);
const KEY = 'sk-live-MADEUP1';
const methods = ['settings.get', 'ratify.preview', 'ratify.apply'];
const allowed: Conn = { connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'ratify', 'control'], methods, epoch: 1 };
const CASES = JSON.parse(readFileSync(new URL('./ratify-values.json', import.meta.url), 'utf8')) as { why: string; target: string; proposed: string; refused: string | null }[];

type Call = [string, ...unknown[]];
function fake(over: Record<string, unknown> = {}): { bridge: Bridge; calls: Call[] } {
  const calls: Call[] = [];
  const raw: Record<string, unknown> = {
    session: async () => ({}), usage: async () => ({ rows: [] }), settings: async () => ({}),
    ratifyPreview: async (a: { target: string; proposed: string }) => ({ preview_id: 'rp_0123456789abcdef01234567', hash: H, kind: 'setting', target: a.target, red: true, apply: true, diff: `+ ${a.proposed}\n`, what_changes: [`\`${a.target}\` changes.`], expires_in: 600 }),
    ratifyApply: async () => ({ applied: true }),
    connectPlan: async (host: string, action: string) => plan(host, action),
    connectRun: async () => ({ ok: true, output: 'wrote 2 files' }),
    nonce: async () => 'n'.repeat(32), guardRearm: async () => 'm'.repeat(32), ...over,
  };
  const recorded = Object.fromEntries(Object.entries(raw).map(([k, f]) => [k, f && ((...a: unknown[]) => { calls.push([k, ...a]); return (f as (...x: unknown[]) => unknown)(...a); })]).filter(([, f]) => f));
  return { bridge: inertBridge({ kind: 'app', ...recorded } as unknown as Bridge), calls };
}
const plan = (host: string, action: string) => ({ host, action, command: connectCommand(host, action as 'connect'), plan: `would ${action} ${host}`, plan_blake3: H, phrase: `${action} ${host}` });
const sent = (calls: Call[], ...names: string[]) => calls.filter(([n]) => names.includes(n));

async function mount(bridge: Bridge | null, conn: Conn = allowed, tab: 'connectors' | 'routing' = 'connectors') {
  const host = doc.createElement('div');
  doc.body.appendChild(host);
  const root = createRoot(host as never);
  const render = async (c: Conn) => { await act(async () => { root.render(<Settings bridge={bridge} info={fixtureInfo()} conn={c} prefs={DEFAULTS} update={() => {}} tab={tab} />); await sleep(0); }); };
  await render(conn);
  const by = (label: string) => find(host as never, (e) => e.getAttribute('aria-label') === label);
  const btn = (text: string) => find(host as never, (e) => e.tagName === 'button' && e.textContent === text);
  const press = async (el: unknown) => { await act(async () => { click(el as never); await sleep(0); }); };
  const type = async (el: unknown, value: string) => { await act(async () => { Object.assign(el as object, { value }); dispatch(el as never, 'input'); await sleep(0); }); };
  const value = (label: string) => (by(label) as unknown as { value: string }).value;
  const off = (el: unknown) => (el as { hasAttribute?(n: string): boolean; getAttribute(n: string): string | null }).getAttribute('disabled') !== null;
  const wait = async (ms: number) => { await act(async () => { await sleep(ms); }); };
  return { host, render, by, btn, press, type, value, off, wait, unmount: async () => { await act(async () => { root.unmount(); }); doc.body.removeChild(host); } };
}

test('specs/151 AC-A6-17: the window refuses every listed value that is not a plain value or a whole reference, and the words never repeat it', () => {
  for (const c of CASES) assert.equal(valueRefused(c.target, c.proposed), c.refused, c.why);
  assert.equal(valueRefused('search.providers', '['.repeat(100_000)), 'unreadable');
  for (const w of Object.values(REFUSED_WORDS)) assert.ok(!w.includes('MADEUP') && !/daemon/.test(w));
  // The quotes are added to a whole reference only; anything else goes to the check as it was typed.
  assert.equal(proposedOf('search.brave.credential', ' keychain:brave '), '"keychain:brave"');
  assert.equal(proposedOf('search.brave.credential', `keychain:brave ${KEY}`), `keychain:brave ${KEY}`);
  assert.equal(proposedOf('seats.spread', 'keychain:brave'), 'keychain:brave');
  // The native side's refusal, met only when this check is passed by, is said in the same words.
  assert.deepEqual(refusalOf('ratify_credential: a credential is …'), { reason: 'ratify_credential', words: REFUSED_WORDS.credential, again: false, unsure: false });
});

test('specs/151 AC-A6-17: on the first page and the second tab, a pasted key is in no request, no message and no log, and the field is empty after', async () => {
  const g = globalThis as { console: Console };
  const kept = g.console;
  const logged: string[] = [];
  g.console = new Proxy(kept, { get: () => (...a: unknown[]) => { logged.push(a.map(String).join(' ')); } });
  const f = fake();
  const first = await mount(f.bridge);
  try {
    await first.press(first.by('Edit search.brave.credential ◆'));
    assert.equal(first.value('Setting'), 'search.brave.credential');
    for (const c of CASES.filter((x) => x.refused)) {
      await first.type(first.by('Setting'), c.target);
      await first.type(first.by('Proposed value'), c.proposed);
      await first.press(first.btn('Preview (Red)'));
      assert.equal(first.value('Proposed value'), '', c.why);
      if (c.refused === 'name') assert.equal(first.value('Setting'), '', c.why);
      assert.ok(!/MADEUP|sk-live/.test(html(first.host)), c.why);
      assert.ok(first.host.textContent.includes(REFUSED_WORDS[c.refused as 'secret']), c.why);
    }
    // The connector card's own field, whose preview is drawn in the card at the top.
    await first.press(first.btn('Close'));
    await first.type(first.by('Connector name'), 'docs');
    await first.type(first.by('Proposed value of the connector field'), `{ credential = "${KEY}" }`);
    await first.press(first.btn('Preview (Red) ◆'));
    assert.equal(first.value('Proposed value of the connector field'), '');
    assert.equal(first.value('Proposed value'), '');
    assert.ok(first.host.textContent.includes(REFUSED_WORDS.table) && !html(first.host).includes('MADEUP'));
  } finally { await first.unmount(); }
  const second = await mount(f.bridge, allowed, 'routing');
  try {
    for (const target of ['bridge.claude.credential', 'search.parallel']) {
      await second.type(second.by('Key'), target);
      await second.press(all(second.host as never, (e) => e.tagName === 'button' && e.textContent === 'Edit').at(-1));
      const box = `New value for ${target}`;
      await second.type(second.by(box), target.endsWith('credential') ? `env:${KEY}` : `{ credential = "${KEY}" }`);
      await second.press(second.btn('Preview'));
      assert.equal(second.value(box), '');
      assert.ok(!html(second.host).includes('MADEUP'));
      await second.press(second.btn('Cancel'));
    }
  } finally { await second.unmount(); g.console = kept; }
  assert.deepEqual(sent(f.calls, 'ratifyPreview', 'ratifyApply'), []);
  assert.ok(!JSON.stringify(f.calls).includes('MADEUP') && !logged.join('\n').includes('MADEUP'));
});

test('specs/151 §17.2 item 3: a preview opens in the one card at the top; Apply waits 500 ms and sends that preview once; a change to what is typed drops it', async () => {
  const f = fake();
  const m = await mount(f.bridge);
  try {
    await m.type(m.by('Connector name'), 'docs');
    await m.type(m.by('Proposed value of the connector field'), '"https://docs.example/mcp"');
    await m.press(m.btn('Preview (Red) ◆'));
    assert.deepEqual(sent(f.calls, 'ratifyPreview'), [['ratifyPreview', { kind: 'setting', target: 'connectors.docs.url', proposed: '"https://docs.example/mcp"' }]]);
    assert.equal(m.value('Proposed value of the connector field'), '', 'the value is in one place');
    const page = html(m.host);
    assert.ok(page.indexOf('Change a ratified setting') < page.indexOf('cap-table'), 'above the table');
    assert.ok(m.off(m.btn('Apply')) && page.includes('No auto-focus'));
    await m.press(m.btn('Apply'));
    assert.deepEqual(sent(f.calls, 'ratifyApply'), []);
    // What is typed is no longer what was previewed: no Apply for it.
    await m.type(m.by('Proposed value'), '"https://other.example/mcp"');
    assert.equal(m.btn('Apply'), null);
    await m.press(m.btn('Preview (Red)'));
    await m.wait(1200);
    assert.ok(m.host.textContent.includes('Guard elapsed · Ready to apply'));
    await m.press(m.btn('Apply'));
    assert.deepEqual(sent(f.calls, 'ratifyApply').map(([, a]) => (a as { hash: string }).hash), [H]);
    assert.equal(m.btn('Apply'), null);
    assert.equal(m.value('Proposed value'), '');
    // Another card takes its place.
    await m.press(m.by('Connect codex…'));
    assert.equal(m.by('Change a ratified setting'), null);
    await m.press(m.by('Edit quota_source of claude ◆'));
    assert.ok(m.by('Connect codex') === null && m.value('Setting') === 'harness.claude.quota_source' && m.value('Proposed value') === '');
  } finally { await m.unmount(); }
});

test('specs/151 §17.2 item 3: a preview that answers late, for a value that has changed, is not drawn', async () => {
  const waits: ((v: unknown) => void)[] = [];
  const f = fake({ ratifyPreview: () => new Promise((r) => { waits.push(r); }) });
  const m = await mount(f.bridge);
  try {
    await m.press(m.by('Edit search.providers ◆'));
    await m.type(m.by('Proposed value'), '["brave"]');
    await m.press(m.btn('Preview (Red)'));
    await m.type(m.by('Proposed value'), '["parallel"]');
    await act(async () => { waits[0]!({ preview_id: 'rp_0123456789abcdef01234567', hash: H, kind: 'setting', target: 'search.providers', red: true, apply: true, diff: '+ brave\n', what_changes: ['x'], expires_in: 600 }); await sleep(0); });
    assert.equal(m.btn('Apply'), null);
    assert.ok(!m.host.textContent.includes('What changes'));
  } finally { await m.unmount(); }
});

test('specs/151 §17.2 item 6, specs/152: opening the card or changing the choice asks for a new plan and clears the phrase; an earlier answer is dropped; a failed plan says why', async () => {
  const waits: { host: string; action: string; ok: (v: unknown) => void; no: (e: unknown) => void }[] = [];
  const f = fake({ connectPlan: (host: string, action: string) => new Promise((ok, no) => { waits.push({ host, action, ok, no }); }) });
  const m = await mount(f.bridge);
  const settle = async (go: () => void) => { await act(async () => { go(); await sleep(0); }); };
  const phrase = () => find(m.host as never, (e) => e.tagName === 'input' && !e.getAttribute('aria-label')) as unknown as { value: string } | null;
  try {
    await m.press(m.by('Connect codex…'));
    await settle(() => waits[0]!.ok(plan('codex', 'connect')));
    assert.ok(m.host.textContent.includes('would connect codex'));
    await m.type(phrase(), 'connect codex');
    await m.press(m.btn('Update'));
    assert.ok(!m.host.textContent.includes('would connect codex') && !phrase() && m.off(m.btn('Run')));
    await m.press(m.btn('Connect'));
    await settle(() => { waits[2]!.ok(plan('codex', 'connect')); });
    await settle(() => { waits[1]!.ok(plan('codex', 'update')); });
    assert.ok(m.host.textContent.includes('would connect codex') && !m.host.textContent.includes('would update'), 'the answer for the earlier choice is dropped');
    assert.equal(phrase()!.value, '');
    // Another tool starts over.
    await m.press(m.by('Connect copilot…'));
    assert.ok(!m.host.textContent.includes('would connect codex'));
    await m.press(m.btn('Update'));
    await settle(() => waits[4]!.no(new Error('the daemon refused (-32000): delphi connect: copilot has no --update; the daemon says so')));
    assert.ok(m.host.textContent.includes('There is no plan for this: copilot has no --update; Delphi says so'), m.host.textContent);
    // A plan for something else is not a plan for this.
    await m.press(m.btn('Connect'));
    await settle(() => waits[5]!.ok(plan('codex', 'connect')));
    assert.ok(m.host.textContent.includes('did not answer with a plan') && !phrase());
    assert.deepEqual(waits.map((w) => `${w.action} ${w.host}`), ['connect codex', 'update codex', 'connect codex', 'connect copilot', 'update copilot', 'connect copilot']);
  } finally { await m.unmount(); }
});

test('specs/152 AC-3: a run needs the phrase, `control` and the guard, sends the plan\'s hash once, and its answer is said', async () => {
  const f = fake({ connectRun: async () => ({ ok: false, tty_required: true, output: 'x' }) });
  const m = await mount(f.bridge);
  const phrase = () => find(m.host as never, (e) => e.tagName === 'input' && !e.getAttribute('aria-label'));
  try {
    await m.press(m.by('Connect claude…'));
    await m.type(phrase(), 'connect claude');
    await m.wait(1200);
    assert.ok(m.off(m.btn('Run')), 'the phrase names the host as the command does');
    await m.type(phrase(), 'connect claude-code');
    await m.press(m.btn('Run'));
    assert.deepEqual(sent(f.calls, 'connectRun'), []);
    await m.wait(1200);
    await m.press(m.btn('Run'));
    assert.deepEqual(sent(f.calls, 'connectRun').map(([, a]) => ({ ...(a as object), nonce: 0 })), [{ host: 'claude-code', action: 'connect', plan_blake3: H, phrase: 'connect claude-code', nonce: 0 }]);
    assert.ok(m.host.textContent.includes('Not run: this one asks its question at a terminal. Run it there: delphi connect claude-code'));
    assert.equal(m.btn('Run'), null, 'the plan is spent');
    await m.render({ ...allowed, grants: ['read', 'ratify'] });
    await m.press(m.by('Connect codex…'));
    assert.ok(m.host.textContent.includes('This app may not start work') && !phrase() && m.off(m.btn('Run')));
  } finally { await m.unmount(); }
});

test('specs/152: a plan or an answer of another shape is not taken for one', () => {
  const p = plan('agy', 'connect');
  assert.equal(planOf(p, 'agy', 'connect')?.phrase, 'connect agy');
  for (const bad of [null, {}, { ...p, host: 'codex' }, { ...p, action: 'update' }, { ...p, plan: '' }, { ...p, plan_blake3: 'preview' }, { ...p, phrase: 'yes' }, { ...p, command: 'rm -rf /' }, { ...p, from_cache: true }]) assert.equal(planOf(bad, 'agy', 'connect'), null);
  const ok = planOf(p, 'agy', 'connect')!;
  assert.equal(ranOf({ ok: true, output: `${p.plan}\nwrote /x` }, ok).ok, true);
  assert.equal(ranOf({}, ok).command, 'delphi connect agy --status');
  assert.equal(ranOf({ ok: false, output: 'no' }, ok).command, 'delphi connect agy');
  assert.equal(plainError('the daemon refused (-32000): '), 'no reason was given');
});

test('specs/151 §17.2 item 5: without the permission the buttons are off, and the reason and its command are said once', async () => {
  const states: [string, Conn, string][] = [
    ['no ratify', { ...allowed, grants: ['read'] }, "delphi app grant 'app-0a1b2c' ratify"],
    ['not paired', { connected: true, detail: '', paired: null, grants: [] }, 'delphi app'],
    ['not connected', { ...allowed, connected: false }, 'delphi doctor'],
    ['an older Delphi', { ...allowed, methods: ['settings.get'] }, 'delphi update'],
  ];
  for (const [state, conn, command] of states) {
    const f = fake();
    const m = await mount(f.bridge, conn);
    try {
      assert.equal(ratifyOff('app', conn, true)?.command, command, state);
      assert.equal(m.host.textContent.split(command).length - 1, 1, `${state}: once`);
      const marked = all(m.host as never, (e) => e.tagName === 'button' && e.textContent.includes('◆'));
      assert.ok(marked.length >= 5 && marked.every((b) => m.off(b)), state);
      await m.press(m.by('Edit search.providers ◆'));
      assert.equal(m.by('Change a ratified setting'), null, state);
      assert.equal(m.off(m.by('Connect codex…')), !conn.connected || !conn.paired, state);
      assert.ok(!/daemon/i.test(m.host.textContent), state);
    } finally { await m.unmount(); }
  }
  const m = await mount(fake().bridge);
  try {
    assert.ok(m.host.textContent.includes('Ratified settings (◆) preview in red with a 500 ms guard'));
    // The permission taken away closes the card and what was typed in it.
    await m.press(m.by('Edit search.providers ◆'));
    await m.render({ ...allowed, grants: ['read'] });
    assert.equal(m.by('Change a ratified setting'), null);
  } finally { await m.unmount(); }
});

test('specs/151 §17.2: the table and the cards draw no value or connector, and no status without an answer (§18.2); the connector fields are the config reader\'s', async () => {
  const m = await mount(fake().bridge);
  try {
    const rows = all(m.host as never, (e) => e.tagName === 'tr').slice(1).map((r) => r.childNodes[0]!.textContent);
    assert.deepEqual(rows, ['claude', 'agy', 'codex', 'copilot', 'gemini', 'anthropic-api', 'gemini-api', 'local-ollama']);
    assert.deepEqual(all(m.host as never, (e) => e.tagName === 'th').map((e) => e.textContent), ['CLI / Endpoint', 'Host', 'Seat', 'Bridged', 'Quota source ◆', 'Status Refresh', 'Connect']);
    assert.ok(m.host.textContent.includes('The ticks show what Delphi supports.'));
    assert.ok(m.host.textContent.includes('Connector list not wired yet'));
    assert.ok(!/Ready|\bConnected\b|Healthy|Active|Warning/.test(m.host.textContent));
    assert.deepEqual(all(m.host as never, (e) => e.tagName === 'button' && e.getAttribute('role') === 'tab').map((e) => e.textContent), ['Connectors & CLIs', 'Routing & Quotas', 'Workspace & Appearance', 'config.toml']);
  } finally { await m.unmount(); }
  const config = readFileSync(new URL('../../crates/delphi-adapter/src/config.rs', import.meta.url), 'utf8');
  const reader = config.split('pub struct Connector {')[1]!.split('\n}')[0]!;
  for (const field of CONNECTOR_FIELDS) assert.match(reader, new RegExp(`pub ${field}:`), field);
  assert.ok(!(CONNECTOR_FIELDS as readonly string[]).includes('tools'), 'a table: set at a terminal');
});

test('specs/151 §17.2 item 4: a plan and a run are asked for from the connect card alone, and no form of the first page is submitted or remembered', () => {
  const src = (f: string) => readFileSync(new URL(`../src/${f}`, import.meta.url), 'utf8');
  const card = src('screens/Connect.tsx');
  assert.equal([...card.matchAll(/bridge\.connectRun!\(/g)].length, 1);
  assert.match(card, /const run = \(\) => \{\s*if \(!plan \|\| !can \|\| !typed\) return;\s*const nonce = armed\.take\(\);\s*if \(!nonce\) return;[\s\S]{0,300}bridge\.connectRun!\(/);
  for (const f of ['App.tsx', 'screens/Settings.tsx', 'screens/Connectors.tsx', 'screens/Ratify.tsx', 'connect.ts']) assert.ok(!/\.connect(Plan|Run)!?\(/.test(src(f)), f);
  // Nothing typed is kept by the window, and no spelling service is asked about it.
  for (const f of ['screens/Connectors.tsx', 'screens/Ratify.tsx', 'screens/Connect.tsx']) assert.ok(!/localStorage|sessionStorage|console\./.test(src(f)), f);
  assert.match(src('screens/Ratify.tsx'), /export const PLAIN = \{ type: 'text', autoComplete: 'off', autoCorrect: 'off', autoCapitalize: 'off', spellCheck: false \}/);
});

const repo = (f: string) => readFileSync(new URL(`../../${f}`, import.meta.url), 'utf8');
const between = (s: string, a: string, b: string) => { const i = s.indexOf(a), j = s.indexOf(b, i); assert.ok(i >= 0 && j > i, `the source still has ${a}`); return s.slice(i, j); };
/** A Rust format string with a sample put in each `{…}`. */
const filled = (f: string) => f.replace(/\{[^}]*\}/g, '/Users/me/made-up file');
const phraseOf = (m: { host: unknown }) => find(m.host as never, (e) => e.tagName === 'input' && !e.getAttribute('aria-label')) as unknown as { value: string } | null;

test('specs/152 AC-3: "Connected." is never said of a run that left a part undone, in the words delphi connect prints', () => {
  // Every line the file-writing hosts (codex, gemini, agy) print after the plan, from the code that prints it.
  const files = between(repo('crates/delphi/src/connect_files.rs'), 'match hi::write_owned_retiring(', 'fn sanitize_lines(');
  const printed = [...files.matchAll(/ println!\("((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!).filter((l) => l !== '{}');
  const report = between(repo('crates/delphi-engine/src/host_install.rs'), 'pub fn report(&self)', '\n    }\n');
  printed.push(...[...report.matchAll(/format!\("((?:[^"\\]|\\.)*)"/g)].map((m) => m[1]!));
  const undone = printed.filter((l) => /^(Not run|Not changed|left alone|left as it is|conflict|an interrupted)/.test(l));
  assert.equal(printed.length, 15, `a line was added or taken away: ${printed.join(' | ')}`);
  assert.equal(undone.length, 8, undone.join(' | '));
  const plan0 = 'delphi connect codex: plan (nothing has been run or written yet)\nThe host\'s own command, to add the server (run only at a terminal after you type yes):\n  codex mcp add delphi -- /x/delphi mcp';
  const p = { ...plan('codex', 'connect'), action: 'connect' as const, plan: `${plan0}\nDry run: nothing was run or written.` };
  const said = (...lines: string[]) => ranOf({ ok: true, output: [plan0, ...lines].join('\n') }, p);
  for (const l of printed) {
    const got = said('wrote /x', filled(l));
    if (undone.includes(l)) {
      assert.ok(!got.ok && /^Not finished\. Delphi's own files were written\. Still to do:$/.test(got.words) && got.left.length === 1 && got.command === '', `${l}: ${JSON.stringify(got)}`);
    } else assert.ok(got.ok && got.words === 'Connected.' && !got.left.length, `${l}: ${JSON.stringify(got)}`);
  }
  // codex, whole: its files, the server it did not add, and the section it did not add.
  const codex = said('wrote /h/.codex/delphi/DELPHI.md', 'Not run. To add the server yourself: codex mcp add delphi -- /x/delphi mcp', 'Not changed: /h/.codex/AGENTS.md. To add the section yourself, paste the block above into it.');
  assert.deepEqual(codex.left.map((l) => l.command), ['codex mcp add delphi -- /x/delphi mcp', '']);
  assert.ok(codex.left[1]!.words.includes('/h/.codex/AGENTS.md'));
  assert.match(said('left alone (Delphi did not write it): /x').words, /No new file was written/);
  // A line this app does not know, or an output that is not this plan's, is never taken for done.
  for (const odd of [said('wrote /x', 'Skipped: the server'), ranOf({ ok: true, output: 'wrote /x' }, p), ranOf({ ok: true }, p)]) assert.ok(!odd.ok && !odd.words.includes('Connected') && odd.command === 'delphi connect codex --status', JSON.stringify(odd));
  assert.equal(said('Not run. To add the server yourself: x', 'Skipped: y').command, 'delphi connect codex --status');
});

test('specs/152 AC-3: Connect on a tool whose files are there already is said as an update; the plan tells the two apart in its own words', () => {
  const notes = [...between(repo('crates/delphi-engine/src/host_install.rs'), 'let note = match f.state {', '};').matchAll(/=> "([^"]+)"/g)].map((m) => m[1]!);
  assert.equal(notes.length, 3, notes.join(' | '));
  const words = notes.map((n) => {
    const text = `delphi connect agy: plan (nothing has been run or written yet)\nDelphi's own files (written now, no question asked; \`--remove\` takes them out):\n  /h/plugins/delphi/mcp_config.json  (${n})`;
    return ranOf({ ok: true, output: `${text}\nwrote /h/plugins/delphi/mcp_config.json` }, { ...plan('agy', 'connect'), action: 'connect', plan: text }).words;
  });
  assert.deepEqual(words, notes.map((n) => (n === 'new' ? 'Connected.' : 'Delphi\'s files for agy are up to date.')));
});

test('specs/152: agy and gemini have no update of their own, so Update says Connect does it and one press shows that plan', async () => {
  // The tools `--update` is refused for are the ones its refusal does not name.
  const refusal = /`--update` is for the hosts that install the Delphi plugin from a marketplace \(([^)]*)\)/.exec(repo('crates/delphi/src/connect_cmd.rs'));
  const hosts = [.../CONNECT_HOSTS[^=]*= \[([^\]]*)\]/.exec(repo('crates/delphi-engine/src/app_connect.rs'))![1]!.matchAll(/"([^"]+)"/g)].map((m) => m[1]!);
  assert.deepEqual(hosts.filter(updatesByConnect).sort(), hosts.filter((h) => !refusal![1]!.split(', ').includes(h)).sort());
  const f = fake();
  const m = await mount(f.bridge);
  try {
    for (const host of ['agy', 'gemini']) {
      f.calls.length = 0;
      await m.press(m.by(`Connect ${host}…`));
      await m.type(phraseOf(m), `connect ${host}`);
      await m.press(m.btn('Update'));
      assert.ok(m.host.textContent.includes(`${host} has no separate update. Connect also brings Delphi's files for it up to date.`));
      assert.ok(!m.btn('Run') && !phraseOf(m) && !m.host.textContent.includes('There is no plan'));
      await m.press(m.btn('Show the Connect plan'));
      assert.deepEqual(sent(f.calls, 'connectPlan'), [['connectPlan', host, 'connect'], ['connectPlan', host, 'connect']], 'a fresh plan of Connect, and none of Update');
      assert.ok(m.host.textContent.includes(`would connect ${host}`) && phraseOf(m)!.value === '' && m.off(m.btn('Run')) && !m.btn('Show the Connect plan'));
    }
    await m.type(phraseOf(m), 'connect gemini');
    await m.wait(1200);
    await m.press(m.btn('Run'));
    assert.deepEqual(sent(f.calls, 'connectRun').map(([, a]) => ({ ...(a as object), nonce: 0 })), [{ host: 'gemini', action: 'connect', plan_blake3: H, phrase: 'connect gemini', nonce: 0 }]);
  } finally { await m.unmount(); }
});

test('specs/152 AC-3: a run refused for want of a terminal is "Not run", in the real words of the refusal', () => {
  const src = repo('crates/delphi/src/connect_run.rs');
  const real = [/Err\("(connecting needs a terminal[^"]*)"/.exec(src)?.[1], /"(there is no controlling terminal[^"]*)"/.exec(src)?.[1]];
  const p = { ...plan('claude-code', 'connect'), action: 'connect' as const };
  for (const why of real) {
    assert.ok(why, 'the refusal is where it was');
    const got = ranOf({ ok: false, tty_required: false, output: `delphi connect: ${why}` }, p);
    assert.ok(/^Not run: /.test(got.words) && got.command === 'delphi connect claude-code', got.words);
  }
  assert.match(ranOf({ ok: false, output: 'delphi connect: no space left on device' }, p).words, /^It did not finish/);
});

test('specs/152 AC-3: what is left of a codex run is drawn with its command, and "Connected." is not', async () => {
  const f = fake({ connectRun: async () => ({ ok: true, output: 'would connect codex\nwrote /h/x\nNot run. To add the server yourself: codex mcp add delphi -- /x/delphi mcp' }) });
  const m = await mount(f.bridge);
  try {
    await m.press(m.by('Connect codex…'));
    await m.type(phraseOf(m), 'connect codex');
    await m.wait(1200);
    await m.press(m.btn('Run'));
    assert.ok(m.by('Still to do')!.textContent.includes('add it at a terminal: codex mcp add delphi -- /x/delphi mcp'));
    assert.ok(m.host.textContent.includes('Not finished.') && !/Connected\./.test(m.host.textContent));
  } finally { await m.unmount(); }
});

test('specs/151 §17.2: the names the window sends are of the daemon\'s own ratified blocks, and of no other', () => {
  const lock = repo('crates/delphi-core/src/lock.rs');
  const quoted = (name: string) => [...new RegExp(`pub const ${name}[^=]*= (.*);`).exec(lock)![1]!.matchAll(/"([^"]*)"/g)].map((m) => m[1]!);
  assert.deepEqual(RATIFIED_BLOCKS, quoted('ACCESS_KEYS'));
  const pairs = quoted('PINNED_KEYS');
  assert.deepEqual(RATIFIED_KEYS, pairs.filter((_, i) => i % 2 === 0).map((a, i) => `${a}.${pairs[2 * i + 1]}`));
  assert.ok(repo('crates/delphi-adapter/src/config.rs').includes("name.len() <= 32 && name.chars().all(|ch| ch.is_ascii_lowercase() || ch.is_ascii_digit() || ch == '-') && !name.starts_with('-')"), "the config reader's rule for a connector's name is as this app holds it");
});

test('specs/151 §17.2 item 3: "Not applied" is said only of an answer that proves it', () => {
  const nonce = [...between(repo('app/src-tauri/src/nonce.rs'), 'pub fn words(self)', '\n    }\n').matchAll(/=> "([^"]+)"/g)].map((m) => m[1]!);
  assert.ok(nonce.length >= 5);
  for (const e of [...nonce, 'not connected to the daemon', 'the daemon refused (-32001): this key no longer holds `ratify`', 'the daemon refused (-32601): no such method']) {
    const got = refusalOf(e);
    assert.ok(got.words.startsWith('Not applied: ') && !got.unsure, e);
  }
  for (const e of ['Resource temporarily unavailable (os error 35)', 'the daemon closed the connection', 'the daemon refused (-32000): task 7 panicked', 'the daemon refused (-32602): No space left on device (os error 28)', 'the daemon refused (-32001): cancelled: this key was revoked', 'odd']) {
    const got = refusalOf(e);
    assert.ok(got.unsure && got.words.startsWith('It is not known whether this was applied.') && !got.words.includes('Not applied'), e);
  }
  // A preview writes nothing, whatever its error.
  const preview = refusalOf('the daemon closed the connection', 'preview');
  assert.ok(!preview.unsure && preview.words.startsWith('There is no preview, and nothing was changed: '));
});

test('specs/151 §17.2: a connection lost during an Apply or a Run closes the card and keeps one line that it may have been done', async () => {
  const never = () => new Promise(() => {});
  const gone = async () => { throw new Error('the daemon closed the connection'); };
  for (const [how, answer] of [['no answer yet', never], ['the call failed first', gone]] as const) {
    const f = fake({ ratifyApply: answer, connectRun: answer });
    const m = await mount(f.bridge);
    try {
      await m.press(m.by('Edit search.providers ◆'));
      await m.type(m.by('Proposed value'), '["brave"]');
      await m.press(m.btn('Preview (Red)'));
      await m.wait(1200);
      await m.press(m.btn('Apply'));
      await m.render({ ...allowed, connected: false });
      await m.render({ ...allowed, epoch: 2 });
      assert.equal(m.by('Change a ratified setting'), null, how);
      assert.equal(m.host.textContent.split(unsureApply('search.providers')).length - 1, 1, `${how}: once, and kept when it connects again`);
      await m.press(m.by('Connect codex…'));
      assert.ok(!m.host.textContent.includes('may have been made'));
      await m.type(phraseOf(m), 'connect codex');
      await m.wait(1200);
      await m.press(m.btn('Run'));
      await m.render({ ...allowed, epoch: 3 });
      assert.ok(m.by('Connect codex') === null && m.host.textContent.includes(unsureRun('codex')), how);
      // With nothing on its way, a lost connection leaves no line.
      await m.press(m.by('Edit search.providers ◆'));
      await m.render({ ...allowed, epoch: 4 });
      assert.ok(!m.host.textContent.includes('was lost'), how);
    } finally { await m.unmount(); }
  }
  // The second tab, the same way: nothing typed is kept, and an apply it cut off is said.
  const f = fake({ ratifyApply: never });
  const m = await mount(f.bridge, allowed, 'routing');
  const last = () => all(m.host as never, (e) => e.tagName === 'button' && e.textContent === 'Edit').at(-1);
  const box = 'New value for harness.claude.command';
  try {
    await m.type(m.by('Key'), 'harness.claude.command');
    await m.press(last());
    await m.type(m.by(box), '"claude"');
    await m.render({ ...allowed, epoch: 2 });
    assert.ok(m.by(box) === null && m.value('Key') === '' && !m.host.textContent.includes('was lost'));
    await m.type(m.by('Key'), 'harness.claude.command');
    await m.press(last());
    await m.type(m.by(box), '"claude"');
    await m.press(m.btn('Preview'));
    await m.wait(1200);
    await m.press(m.btn('Apply'));
    assert.equal(sent(f.calls, 'ratifyApply').length, 1);
    await m.render({ ...allowed, connected: false });
    await m.render({ ...allowed, epoch: 3 });
    assert.ok(m.host.textContent.includes(unsureApply('harness.claude.command')) && m.btn('Apply') === null);
  } finally { await m.unmount(); }
  // Every field that takes a name or a value of a setting is left alone by autocorrect and autofill.
  for (const s of ['screens/Ratify.tsx', 'screens/Connectors.tsx']) for (const i of repo(`app/src/${s}`).matchAll(/<input [^>]*/g)) assert.ok(i[0].startsWith('<input {...PLAIN}'), `${s}: ${i[0]}`);
});
