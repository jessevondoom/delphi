// The visual check of the app against the prototype (spec 151 §1: the prototype is normative for layout, grouping, hierarchy and
// flow). It builds the window with the fixture bridge (or takes `--dist <dir>`), serves it, opens it and the prototype in headless
// Chrome, and writes a screenshot pair per panel, dark and light, plus the app in several fixture states, into `--out <dir>` (a new
// temporary folder by default; never the repository). Then it runs structural checks on the app: a failure exits non-zero; a check
// that a later slice fixes is printed as "pending" and does not fail.
// Run from app/: `node --import tsx dev/visual-check.mjs [--out <dir>] [--dist <dir>]`. Needs Chrome (`CHROME=<path>`); fails without.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize, resolve } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const app = fileURLToPath(new URL('..', import.meta.url));
const arg = (name) => { const i = process.argv.indexOf(name); return i > 0 ? process.argv[i + 1] : undefined; };
const say = (s) => console.log(`visual-check: ${s}`);
const W = 1440, H = 900;

const chrome = [process.env.CHROME, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Chromium.app/Contents/MacOS/Chromium', '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser'].find((p) => p && existsSync(p));
if (!chrome) { say('FAIL: no Chrome or Chromium found (set CHROME); this check cannot run'); process.exit(1); }

const out = resolve(arg('--out') ?? mkdtempSync(join(tmpdir(), 'delphi-visual-')));
mkdirSync(out, { recursive: true });
let dist = arg('--dist') ? resolve(arg('--dist')) : null;
if (!dist) {
  dist = mkdtempSync(join(tmpdir(), 'delphi-visual-dist-'));
  const { build } = await import('vite');
  await build({ root: app, configFile: join(app, 'vite.config.ts'), logLevel: 'warn', build: { outDir: dist, emptyOutDir: true } });
}
// Spec 138b-A8 §19.2: the reference for every screen is the second prototype (v2, pull request #1188).
const proto = pathToFileURL(join(app, '../specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html')).href;

// The built window, served as `vite preview` would serve it: files from the folder, `/` is the page.
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.json': 'application/json', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };
const server = http.createServer((req, res) => {
  let path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (path === '/') path = '/index.html';
  const file = normalize(join(dist, path));
  if (!file.startsWith(dist) || !existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `http://127.0.0.1:${server.address().port}`;

const profile = mkdtempSync(join(tmpdir(), 'delphi-visual-profile-'));
const browser = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--disable-extensions', '--hide-scrollbars', `--user-data-dir=${profile}`, '--remote-debugging-port=0', `--window-size=${W},${H}`, 'about:blank'], { stdio: 'ignore' });
const stop = (code) => { browser.kill(); server.close(); process.exit(code); };
let portFile = null;
for (let i = 0; i < 300 && !portFile; i++) {
  const f = join(profile, 'DevToolsActivePort');
  if (existsSync(f) && readFileSync(f, 'utf8').includes('\n')) portFile = readFileSync(f, 'utf8').split('\n');
  else await new Promise((r) => setTimeout(r, 100));
}
if (!portFile) { say('FAIL: Chrome did not open a debugging port'); stop(1); }
const ws = new WebSocket(`ws://127.0.0.1:${portFile[0]}${portFile[1]}`);
await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
let id = 0;
const waiting = new Map();
ws.onmessage = (m) => { const msg = JSON.parse(m.data); if (msg.id && waiting.has(msg.id)) { const [ok, fail] = waiting.get(msg.id); waiting.delete(msg.id); if (msg.error) fail(new Error(JSON.stringify(msg.error))); else ok(msg.result); } };
const send = (method, params = {}, sessionId) => new Promise((ok, fail) => { const n = ++id; waiting.set(n, [ok, fail]); ws.send(JSON.stringify({ id: n, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
const { sessionId: s } = await send('Target.attachToTarget', { targetId, flatten: true });
await send('Page.enable', {}, s);
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);
const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, s)).result.value;
const scheme = (value) => send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value }, { name: 'prefers-reduced-motion', value: 'reduce' }] }, s);
// A fresh load each time: a change of the address's hash alone would not reload the page, and the app reads its screen at load.
let loads = 0;
const go = async (url) => { const u = url.startsWith('file:') ? url : url.replace('#', `&load=${++loads}#`); await send('Page.navigate', { url: u }, s); await sleep(1200); };
const shot = async (name) => { const r = await send('Page.captureScreenshot', { format: 'png' }, s); writeFileSync(join(out, `${name}.png`), Buffer.from(r.data, 'base64')); };

// The prototype's panel and the app's screen for it.
// v2 has no Missions or Handoffs panel: both are in History (§19.3 item 1, §19.7).
const PANELS = [['chat', 'activity'], ['decisions', 'work'], ['councils', 'council'], ['library', 'encyclopedia'], ['output', 'output'], ['history', 'history'], ['team', 'agents'], ['settings', 'settings']];
const results = [];
const check = (level, name, ok, detail = '') => results.push({ level: ok ? 'ok' : level, name, detail });
const fail = (name, ok, detail) => check('FAIL', name, ok, detail);
const pending = (name, ok, detail) => check('pending S2-S5', name, ok, detail);

// What the page says of its own structure (run in the app's page).
const PROBE = `(() => {
  const bar = document.querySelector('header.titlebar');
  const groups = [...document.querySelectorAll('nav.menu .menu-group')].map((g) => ({ title: g.querySelector('.menu-group-label')?.textContent ?? '', items: [...g.querySelectorAll('.menu-item')].map((i) => ({ label: i.textContent.trim(), svg: !!i.querySelector('svg.nav-icon') })) }));
  const root = getComputedStyle(document.documentElement);
  const fieldBg = root.getPropertyValue('--field-bg').trim();
  const toRgb = (c) => { const d = document.createElement('div'); d.style.color = c; document.body.appendChild(d); const v = getComputedStyle(d).color; d.remove(); return v; };
  const inputs = [...document.querySelectorAll('input.field, input.search-input, textarea.field, textarea.note-field')].map((i) => getComputedStyle(i).backgroundColor);
  const conn = document.querySelector('header .conn-btn .conn-text');
  const banner = document.querySelector('.fixture-banner');
  const me = document.querySelector('.msg.me');
  const tab = document.querySelector('[role=tab][aria-selected=true]');
  return {
    barHeight: bar ? Math.round(bar.getBoundingClientRect().height) : 0, groups,
    fieldBg: toRgb(fieldBg), inputs,
    conn: conn ? { text: conn.textContent, shown: conn.getBoundingClientRect().width > 0 } : null,
    banner: banner ? banner.getBoundingClientRect().height > 0 : false,
    aside: !!document.querySelector('main ~ aside, aside.aside'),
    meRight: me ? me.getBoundingClientRect().right > (me.parentElement.getBoundingClientRect().right - 40) : null,
    tab: tab ? tab.textContent : null,
    councilFront: !!document.querySelector('[aria-label="Filter councils"]'),
    text: document.querySelector('main')?.innerText ?? '',
  };
})()`;

for (const [mode, light] of [['dark', false], ['light', true]]) {
  // The prototype: its own theme button, then each panel by its sidebar item.
  await scheme(mode);
  await go(proto);
  if (light) await evaluate(`document.getElementById('toggle-theme').click()`);
  for (const [p] of PANELS) { await evaluate(`document.querySelector('[data-view="${p}"]').click()`); await sleep(250); await shot(`${p}-${mode}-prototype`); }
  // The app: the system's colour scheme, one daemon attached, each screen by its address.
  for (const [p, screen] of PANELS) {
    await go(`${origin}/?daemons=one#${screen}`);
    await shot(`${p}-${mode}-app`);
    const v = await evaluate(PROBE);
    const at = `${screen} (${mode})`;
    fail(`${at}: title bar is 52px`, v.barHeight === 52, `${v.barHeight}px`);
    fail(`${at}: 3 sidebar groups (138b-A8 §19.3 item 1)`, v.groups.length === 3, v.groups.map((g) => g.title).join(', '));
    fail(`${at}: every sidebar item has an svg icon`, v.groups.every((g) => g.items.every((i) => i.svg)), v.groups.flatMap((g) => g.items.filter((i) => !i.svg).map((i) => i.label)).join(', '));
    fail(`${at}: inputs use the recessed field tokens`, v.inputs.every((bg) => bg === v.fieldBg), v.inputs.join(' '));
    fail(`${at}: connection words shown as text (spec 120 §6 item 2)`, !!v.conn?.shown, v.conn?.text ?? 'none');
    fail(`${at}: FIXTURE DATA banner shown`, v.banner);
    if (mode !== 'dark') continue;
    if (screen === 'activity') {
      fail('Chat has no right rail', !v.aside);
      fail('operator chat bubbles are right-aligned', v.meRight !== false, v.meRight === null ? 'no operator turn in the sample' : '');
    }
    if (screen === 'settings') pending('Settings opens on Connectors & CLIs', /Connectors/.test(v.tab ?? ''), v.tab ?? '');
    if (screen === 'council') fail('Councils opens on its front page', v.councilFront);
    if (screen === 'output') fail('Work Output under KNOWLEDGE, beside Library (138b-A8 §19.3 item 1)', v.groups.find((g) => g.title === 'KNOWLEDGE')?.items.map((i) => i.label).join(',') === 'Library,Work Output');
  }
}

// The app in the fixture's states (the draft amendment to spec 151 on PR #1116, §9.3): dark, the Decisions and Chat screens.
for (const state of ['default', 'zero', 'offline', 'readonly', 'many', 'long']) {
  await scheme('dark');
  for (const screen of ['work', 'activity']) {
    await go(`${origin}/?daemons=one${state === 'default' ? '' : `&state=${state}`}#${screen}`);
    await shot(`state-${state}-${screen}`);
    const v = await evaluate(PROBE);
    fail(`state ${state} ${screen}: title bar is 52px`, v.barHeight === 52, `${v.barHeight}px`);
    fail(`state ${state} ${screen}: connection words shown`, !!v.conn?.shown, v.conn?.text ?? 'none');
    if (state === 'many' && screen === 'work') fail('every waiting card reachable from Decisions', (v.text.match(/run cargo test --workspace \(\d+\)/g) ?? []).length >= 50, `${(v.text.match(/run cargo test --workspace \(\d+\)/g) ?? []).length} of 50 listed`);
  }
}

// Spec 151 §9.2 item 2 / AC-11: with the sidebar collapsed the waiting count is in the title row (the toggle's badge); opened again after.
await go(`${origin}/?daemons=one#work`);
await evaluate(`document.querySelector('header.titlebar .icon-btn').click()`);
await sleep(300);
await shot('state-collapsed-work');
const badge = await evaluate(`(() => { const b = document.querySelector('header.titlebar .toggle-badge'); return b ? b.getBoundingClientRect().width > 0 && b.textContent : ''; })()`);
fail('collapsed sidebar: the waiting count is visible in the title row', !!badge, String(badge));
await evaluate(`document.querySelector('header.titlebar .icon-btn').click()`);

// Spec 138b-A8 AC-33: no text is cut off at a window 1,024 px wide. Every element that holds text in the title bar, the sidebar, a
// page's head and the popovers is measured: its text must fit its box (scrollWidth) and the box the window. The connection's popover
// and the switcher are opened for it.
const CUT = `(() => {
  const cut = [];
  const sel = 'header.titlebar *, nav.menu *, .view-head *, .conn-popover *, .switcher .daemon-head *, .segmented *';
  for (const el of document.querySelectorAll(sel)) {
    if (el.closest('.sr-only')) continue;
    if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) continue;
    // Text overflowing a box that clips (hidden, an ellipsis) is cut; a box that lets it show (a button's hit area) is not.
    const clips = getComputedStyle(el).overflowX !== 'visible';
    if ((clips && el.scrollWidth > el.clientWidth + 1) || r.right > window.innerWidth + 0.5 || r.left < -0.5) cut.push(el.textContent.trim().slice(0, 40));
  }
  return cut;
})()`;
await send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 768, deviceScaleFactor: 1, mobile: false }, s);
await scheme('dark');
for (const [p, screen] of PANELS) {
  await go(`${origin}/?daemons=one#${screen}`);
  await shot(`w1024-${p}-app`);
  fail(`1,024 px ${screen}: no text cut off`, (await evaluate(CUT)).length === 0, (await evaluate(CUT)).join(' | '));
}
for (const state of ['long', 'readonly', 'offline']) {
  await go(`${origin}/?daemons=one&state=${state}#activity`);
  await evaluate(`document.querySelector('header .conn-btn')?.click()`);
  await sleep(250);
  await shot(`w1024-state-${state}-popover`);
  fail(`1,024 px state ${state}: no text cut off, the connection popover open`, (await evaluate(CUT)).length === 0, (await evaluate(CUT)).join(' | '));
}
await go(`${origin}/?daemons=one#activity`);
await evaluate(`document.querySelector('header .where-btn')?.click()`);
await sleep(600);
await shot('w1024-switcher');
fail('1,024 px: no text cut off, the switcher open', (await evaluate(CUT)).length === 0, (await evaluate(CUT)).join(' | '));
// Spec 138b-A8 §19.6 (V3), AC-33: the Councils start sheet, a running Council and a ruling, at 1,024 px, each beside the prototype's view.
await go(`${origin}/?daemons=one#council`);
await evaluate(`[...document.querySelectorAll('.view-head button')].find((b) => b.textContent === 'New Council')?.click()`);
await sleep(300);
await shot('w1024-council-sheet-app');
fail('1,024 px: the New Council sheet opens, no text cut off', !!(await evaluate(`!!document.querySelector('.sheet-backdrop .sheet')`)) && (await evaluate(CUT)).length === 0, (await evaluate(CUT)).join(' | '));
for (const [name, q] of [['running', 'retried'], ['ruling', 'retry queue']]) {
  await go(`${origin}/?daemons=one#council`);
  await evaluate(`[...document.querySelectorAll('button.council-row')].find((b) => b.textContent.includes(${JSON.stringify(q)}))?.click()`);
  await sleep(300);
  await shot(`w1024-council-${name}-app`);
  fail(`1,024 px: the ${name} Council, no text cut off`, (await evaluate(CUT)).length === 0, (await evaluate(CUT)).join(' | '));
}
await go(proto);
await evaluate(`document.querySelector('[data-view="councils"]').click()`);
for (const [name, sub] of [['running', 'csub-running'], ['ruling', 'csub-ruling']]) { await evaluate(`document.querySelector('#councils-nav-seg [data-csub="${sub}"]').click()`); await sleep(250); await shot(`w1024-council-${name}-prototype`); }
await evaluate(`document.getElementById('new-council-btn').click()`);
await sleep(250);
await shot('w1024-council-sheet-prototype');

// The prototype at the same width, beside the app's shots.
await go(proto);
for (const [p] of PANELS) { await evaluate(`document.querySelector('[data-view="${p}"]').click()`); await sleep(250); await shot(`w1024-${p}-prototype`); }

const fails = results.filter((r) => r.level === 'FAIL');
const pend = results.filter((r) => r.level === 'pending S2-S5');
for (const r of [...fails, ...pend]) say(`${r.level}: ${r.name}${r.detail ? ` (${r.detail})` : ''}`);
say(`${results.length} checks: ${results.length - fails.length - pend.length} ok, ${pend.length} pending S2-S5, ${fails.length} failed`);
say(`screenshots in ${out}`);
stop(fails.length ? 1 : 0);
