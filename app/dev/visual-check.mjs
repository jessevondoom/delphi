// The visual check of the app against the prototype (spec 151 §1: the prototype is normative for layout, grouping, hierarchy and
// flow). It builds the window with the fixture bridge (or takes `--dist <dir>`), serves it, opens it and the prototype in headless
// Chrome, and writes a screenshot pair per panel, dark and light, plus the app in several fixture states, into `--out <dir>` (a new
// temporary folder by default; never the repository). Then it runs structural checks on the app: a failure exits non-zero; a check
// that a later slice fixes is printed as "pending" and does not fail. Last, each screen's head and section labels are compared with
// prototype v2's own DOM, and a per-screen summary is printed: headings match, pending <slice>, or FAILED
// <what differs>. That says nothing of how the rest of a screen looks: only the ledger beside the prototype (`conformance.md`, spec 151
// §14.4) tells whether a screen is done.
// Run from app/: `node --import tsx dev/visual-check.mjs [--out <dir>] [--dist <dir>] [--strict] [--dump]`. `--strict` (or
// DELPHI_VISUAL_STRICT=1) fails the run on any pending result; `--dump` prints what was read from both pages. Needs Chrome
// (`CHROME=<path>`); fails without.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, readdirSync, writeFileSync } from 'node:fs';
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
// The app's own content security policy, so what it forbids is not drawn here either. The prototype, a file, may read the app's fonts.
const csp = JSON.parse(readFileSync(join(app, 'src-tauri/tauri.conf.json'), 'utf8')).app.security.csp;
const server = http.createServer((req, res) => {
  let path = decodeURIComponent(new URL(req.url, 'http://x').pathname);
  if (path === '/') path = '/index.html';
  const file = normalize(join(dist, path));
  if (!file.startsWith(dist) || !existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream', 'access-control-allow-origin': '*', 'content-security-policy': csp }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const origin = `http://127.0.0.1:${server.address().port}`;

const profile = mkdtempSync(join(tmpdir(), 'delphi-visual-profile-'));
const browser = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--disable-extensions', '--hide-scrollbars', '--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1', `--user-data-dir=${profile}`, '--remote-debugging-port=0', `--window-size=${W},${H}`, 'about:blank'], { stdio: 'ignore' });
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
/** Every address a page asked for. */
const asked = new Set();
ws.onmessage = (m) => { const msg = JSON.parse(m.data); if (msg.method === 'Network.requestWillBeSent') asked.add(msg.params.request.url); if (msg.id && waiting.has(msg.id)) { const [ok, fail] = waiting.get(msg.id); waiting.delete(msg.id); if (msg.error) fail(new Error(JSON.stringify(msg.error))); else ok(msg.result); } };
const send = (method, params = {}, sessionId) => new Promise((ok, fail) => { const n = ++id; waiting.set(n, [ok, fail]); ws.send(JSON.stringify({ id: n, method, params, sessionId })); });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
const { sessionId: s } = await send('Target.attachToTarget', { targetId, flatten: true });
await send('Page.enable', {}, s);
await send('Network.enable', {}, s);
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);
const evaluate = async (expression) => (await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, s)).result.value;
const scheme = (value) => send('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value }, { name: 'prefers-reduced-motion', value: 'reduce' }] }, s);
// The prototype names the three families and carries no file of them, so it is given the app's own: a difference is then one of size,
// weight or place, not of what this machine has installed. Some of its buttons name no family and would be drawn in the browser's Arial,
// among them the sidebar button's count; its text is Inter (151 §15.2 item 2), so they take it, where no rule of its own says otherwise.
const faces = readdirSync(join(dist, 'assets')).filter((f) => f.endsWith('.css')).flatMap((f) => readFileSync(join(dist, 'assets', f), 'utf8').match(/@font-face\s*\{[^}]*\}/g) ?? []);
const GIVE_FONTS = `(async () => { document.head.append(Object.assign(document.createElement('style'), { textContent: ${JSON.stringify(':where(button) { font-family: var(--font); }\n' + faces.join('\n').replaceAll('../fonts/', `${origin}/fonts/`))} })); await Promise.all([...document.fonts].map((f) => f.load())); })()`;
// A fresh load each time: a change of the address's hash alone would not reload the page, and the app reads its screen at load.
let loads = 0;
const go = async (url) => { const u = url.startsWith('file:') ? url : url.replace('#', `&load=${++loads}#`); await send('Page.navigate', { url: u }, s); await sleep(1200); if (u === proto) await evaluate(GIVE_FONTS); };
const shot = async (name) => { const r = await send('Page.captureScreenshot', { format: 'png' }, s); writeFileSync(join(out, `${name}.png`), Buffer.from(r.data, 'base64')); };

// The prototype's panel and the app's screen for it.
// v2 has no Missions or Handoffs panel: both are in History (§19.3 item 1, §19.7).
const PANELS = [['chat', 'activity'], ['decisions', 'work'], ['councils', 'council'], ['library', 'encyclopedia'], ['output', 'output'], ['history', 'history'], ['team', 'agents'], ['settings', 'settings']];
const results = [];
const check = (level, name, ok, detail = '') => results.push({ level: ok ? 'ok' : level, name, detail });
const fail = (name, ok, detail) => check('FAIL', name, ok, detail);
const pending = (name, ok, detail) => check('pending S2-S5', name, ok, detail);

// The headings against prototype v2 (spec 151 §1: the prototype is normative for layout, grouping, hierarchy and flow; 138b-A8 §19.2: v2
// is the reference for every screen §19 changes; 151 §14.4: a match here is not a screen that is done). The structural checks above pass for a
// screen in the old design, so each screen is also compared with v2's own DOM: its title and subtitle, the set and order of the
// segmented tabs or filters in its head, and the section labels v2 draws on its first page. Every expected value is read from the
// prototype file at run time, never copied here, so a prototype update moves the check.
// With `--strict` (or DELPHI_VISUAL_STRICT=1) a pending result fails the run.
const strict = process.argv.includes('--strict') || process.env.DELPHI_VISUAL_STRICT === '1';
// A screen whose v2 slice is not built yet: it is reported as "pending <slice>", never as ok.
const HEADS_PENDING = {
  library: 'spec 097-A (not yet specced)',
  output: '138b-A8 V4',
  team: '138b-A8 V6',
  settings: 'SE-1 (the fifth tab) and §17.2 item 5 (the title line in the sample says why the ◆ buttons are off)',
};
// v2's text that is sample data, not structure (138b-A8 §19.2: "v2's fixture data (names, counts, themed names) is illustration").
// Chat's subtitle is the session's name: only its presence is compared.
const SUB_IS_SAMPLE = new Set(['chat']);
// The operator's overrides of v2, applied to what is expected (138b-A8 §19.2: "where v2 and this text differ, this text governs").
const OVERRIDES = [
  // No Quarantine in the app: spec 151 §11.3 item 1 (146 §13.1 item 2). Quarantine stays at chat `/quarantine`.
  (label) => (/quarantine/i.test(label) ? null : label),
  // Limits are tokens, never money: spec 151 OD-7 (answered 2026-12-11, §11.7) and OD-9 (§12.9). v2's "Mission budget (USD)"
  // is expected as the token row instead.
  (label) => label.replace(/\(USD\)|\bUSD\b|\$/g, 'tokens'),
];
const override = (label) => OVERRIDES.reduce((l, f) => (l === null ? null : f(l)), label);
// The operator's overrides of whole tab sets: a group of v2's head tabs that is the prototype's own demo navigation, not part of the
// app, matched by its panel and its labels in order, is not expected.
const DEMO_NAV = [
  // Councils' "All Councils / Running / Ruling Card" only moves between the prototype's sample pages. The operator, 2026-12-15:
  // "consider the tabs demo navigation, not part of the final app. you can link to all those items from the main page design."
  { panel: 'councils', labels: ['All Councils', 'Running', 'Ruling Card'] },
];
const demoNav = (p, seg) => DEMO_NAV.some((d) => d.panel === p && d.labels.map(norm).join(' / ') === seg.map(norm).join(' / '));
// Counts and numbers are sample data: "Running (1)" is "Running", "All 7 records verified" is "All # records verified".
// Punctuation and case are not structure: "sessions, and" is "sessions and".
const norm = (s) => s.replace(/\s*\(\d+\)/g, '').replace(/\d+/g, '#').toLowerCase().replace(/[^\p{L}\p{N}#&]+/gu, ' ').trim();
// A page's head and section labels, read the same way in the prototype (`section.view.active`) and the app (`main`).
const HEADS = (rootExpr) => `(() => {
  const root = ${rootExpr};
  if (!root) return null;
  const vis = (el) => { const r = el.getBoundingClientRect(); return r.width > 0 && r.height > 0; };
  const t = (el) => (el ? el.textContent : '').replace(/\\s+/g, ' ').trim();
  const head = root.querySelector('.view-head');
  const segs = head ? [...head.querySelectorAll('.segmented, [role=tablist]')].filter((g) => vis(g) && !g.parentElement.closest('.segmented, [role=tablist]'))
    .map((g) => [...g.querySelectorAll('button, [role=tab]')].filter(vis).map(t).filter(Boolean)) : [];
  // A section label: a visible leaf outside the head whose rendered text is short and all capitals (v2's small-caps eyebrows).
  const labels = [...root.querySelectorAll('*')].filter((el) => el instanceof HTMLElement && !el.children.length && !el.closest('.view-head, button, a, .tag, .pill, .badge, .role-badge, code, pre') && vis(el))
    .map((el) => el.innerText.replace(/\\s+/g, ' ').trim())
    .filter((s) => s.length >= 4 && s.length <= 48 && /[A-Z]{2,}/.test(s) && s === s.toUpperCase() && (s.match(/[A-Z]/g) || []).length >= 4);
  return { title: t(head && head.querySelector('.view-title')), sub: t(head && head.querySelector('.view-sub')), headText: head ? head.innerText : '', segs, labels: [...new Set(labels)], text: root.innerText };
})()`;
const protoHeads = new Map();
const appHeads = new Map();
// Compare one screen; returns the list of what differs (empty when the headings match).
const differences = (p, want, got) => {
  const diff = [];
  if (!want) return ['the prototype panel was not found'];
  if (!got) return ['the app screen has no main'];
  if (norm(want.title) !== norm(got.title)) diff.push(`title "${got.title}", v2 "${want.title}"`);
  // v2's subtitle is read as its parts ("All 7 records verified · Missions, …"): each must be in the app's head, in the subtitle
  // or beside it (a pill or a quiet mark), since the head's arrangement inside is not what is compared. A part that counts things
  // ("All 7 records verified", "3 of 4 …") is data: the app draws it only when its read serves the count, so it is not required.
  const head = norm(got.headText ?? '');
  const isCount = (part) => /\b\d+\s+(?:of\s+\d+\s+)?\p{L}+s\b/u.test(part);
  const parts = want.sub.split('·').filter((part) => !isCount(part)).map(norm).filter(Boolean);
  if (SUB_IS_SAMPLE.has(p) ? !!want.sub !== !!got.sub : parts.some((part) => !head.includes(part))) diff.push(`subtitle "${got.sub}", v2 "${want.sub}"`);
  const groups = (segs) => segs.map((g) => g.map(override).filter((l) => l !== null).map(norm).join(' / ')).filter(Boolean);
  const w = groups(want.segs.filter((seg) => !demoNav(p, seg))), g = groups(got.segs);
  if (w.join(' | ') !== g.join(' | ')) diff.push(`tabs [${g.join(' | ') || 'none'}], v2 [${w.join(' | ') || 'none'}]`);
  // A label's parenthesis is sample detail ("WORKING NOW (AGENTS)"); the app may style its label in capitals or not.
  const text = norm(got.text);
  const missing = want.labels.map(override).filter((l) => l !== null).map((l) => norm(l.replace(/\s*\(.*?\)/g, ''))).filter((l) => l && !text.includes(l));
  if (missing.length) diff.push(`sections missing: ${missing.join(', ')}`);
  return diff;
};
const dump = process.argv.includes('--dump');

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

// The title bar's lockup (spec 151 §14.5, AC-A6-2 and AC-A6-3), read the same way from the prototype and the app: the one image the
// page shows, its size, and each shape as the browser draws it (place inside the image, colour, blend, type), never as the source says.
const LOCKUP = (barExpr) => `(() => {
  const bar = ${barExpr};
  if (!bar) return null;
  const shown = [...bar.querySelectorAll('svg')].filter((s) => s.querySelector('text') && s.getBoundingClientRect().width > 0);
  const svg = shown[0];
  if (!svg) return { shown: 0 };
  const box = svg.getBoundingClientRect(), at = (n) => Math.round(n * 100) / 100;
  const shapes = [...svg.querySelectorAll('circle, text')].map((e) => {
    const c = getComputedStyle(e), r = e.getBoundingClientRect();
    return { tag: e.tagName, x: at(r.x - box.x), y: at(r.y - box.y), w: at(r.width), h: at(r.height), fill: c.fill, blend: c.mixBlendMode, ...(e.tagName === 'text' ? { word: e.textContent, font: c.fontFamily, size: c.fontSize, weight: c.fontWeight, spacing: c.letterSpacing } : {}) };
  });
  return { shown: shown.length, width: at(box.width), height: at(box.height), middle: at(box.y + box.height / 2 - bar.getBoundingClientRect().y), isolation: getComputedStyle(svg).isolation, shapes };
})()`;
// What the app's bar says of its brand: the image's name, and whether anything else is drawn beside it (the six dots, a second word).
const BRAND = `(() => {
  const brand = document.querySelector('header.titlebar .brand');
  const svg = brand?.querySelector('svg');
  const fetched = svg ? [...svg.querySelectorAll('*')].filter((e) => /^(image|use|style|a)$/i.test(e.tagName) || [...e.attributes].some((a) => /href|src/i.test(a.name) || /url\\(/i.test(a.value))).length : null;
  return { role: svg?.getAttribute('role'), name: svg?.getAttribute('aria-label'), children: brand?.children.length, dots: document.querySelectorAll('header.titlebar .mark, header.titlebar .mark span, header.titlebar .wordmark').length, fetched };
})()`;
/** The lockup's pixels, with both bars put on one colour (the surfaces are a later row of the ledger). */
const lockupPixels = async (barExpr, bg) => {
  const clip = await evaluate(`(() => { const bar = ${barExpr}; bar.style.background = '${bg}'; const s = [...bar.querySelectorAll('svg')].find((x) => x.querySelector('text') && x.getBoundingClientRect().width > 0); if (!s) return null; const r = s.getBoundingClientRect(); return { x: r.x, y: r.y, width: r.width, height: r.height, scale: 2 }; })()`);
  if (!clip) return null;
  const r = await send('Page.captureScreenshot', { format: 'png', clip }, s);
  await evaluate(`(${barExpr}).style.background = ''`);
  return r.data;
};
// The largest difference of one colour channel (0 to 255) between two such pictures, and how many pixels differ at all. The edge of a
// circle is blended a little differently at another place in the window, so a small one is not a difference to the eye; another colour,
// a missing blend or a moved shape is far above it.
const EDGE = 40;
const pixelDiff = (a, b) => evaluate(`(async () => {
  const read = async (d) => { const i = new Image(); i.src = 'data:image/png;base64,' + d; await i.decode(); const c = document.createElement('canvas'); c.width = i.width; c.height = i.height; const x = c.getContext('2d'); x.drawImage(i, 0, 0); return { w: i.width, h: i.height, d: x.getImageData(0, 0, i.width, i.height).data }; };
  const p = await read('${a}'), q = await read('${b}');
  if (p.w !== q.w || p.h !== q.h) return { size: [p.w, p.h, q.w, q.h], most: 255 };
  let most = 0, pixels = 0;
  for (let i = 0; i < p.d.length; i += 4) { const e = Math.max(...[0, 1, 2].map((k) => Math.abs(p.d[i + k] - q.d[i + k]))); if (e) pixels++; most = Math.max(most, e); }
  return { most, pixels, of: p.d.length / 4 };
})()`);

// The letters (spec 151 §15.2 item 2, AC-A6-12), with no network: the browser finds no host but this one. Each face of the style sheet is
// loaded before the window draws anything, and what is drawn is drawn with it: a font of the same name on this machine is not a custom one.
await send('Page.addScriptToEvaluateOnNewDocument', { source: `new MutationObserver((_, o) => { const t = document.querySelector('.view-title'); if (!t) return; o.disconnect(); const w = () => ['.view-title', '.menu-item .nav-left', '.brand', '.view-sub'].map((q) => Math.round((document.querySelector(q)?.getBoundingClientRect().width ?? 0) * 100) / 100); window.__letters = { first: [...document.fonts].map((f) => f.status), widths: w(), now: w }; }).observe(document, { childList: true, subtree: true })` }, s);
await go(`${origin}/?daemons=one#activity`);
const letters = await evaluate(`({ faces: [...document.fonts].map((f) => [f.family.replace(/"/g, ''), f.weight, f.style, f.status].join(' ')), first: window.__letters?.first, was: window.__letters?.widths, is: window.__letters?.now() })`);
fail('letters: every font face the app names is loaded, with no network (151 AC-A6-12)', letters.faces.length === faces.length && faces.length > 0 && letters.faces.every((f) => f.endsWith(' loaded')), letters.faces.join(', '));
fail('letters: they are loaded before the window draws, and nothing changes its width after (151 AC-A6-12)', !!letters.first?.length && letters.first.every((f) => f === 'loaded') && JSON.stringify(letters.was) === JSON.stringify(letters.is), JSON.stringify(letters));
await send('DOM.enable', {}, s);
await send('CSS.enable', {}, s);
const { root: page } = await send('DOM.getDocument', { depth: 0 }, s);
for (const [what, sel, family] of [["the page's name", '.view-title', 'Space Grotesk'], ['a menu item', '.menu-item .nav-left', 'Inter'], ["a reply's text", '.msg-bubble .said span', 'Inter'], ['the wordmark', '.brand svg text', 'JetBrains Mono'], ["a face's letter", '.msg-head .bdg i', 'JetBrains Mono']]) {
  const { nodeId } = await send('DOM.querySelector', { nodeId: page.nodeId, selector: sel }, s);
  const fonts = nodeId ? (await send('CSS.getPlatformFontsForNode', { nodeId }, s)).fonts : [];
  fail(`letters: ${what} is drawn in the app's own ${family} (151 AC-A6-12)`, fonts.length > 0 && fonts.every((f) => f.isCustomFont && f.familyName.startsWith(family)), JSON.stringify(fonts));
}

// The whole bar (spec 151 §15.1, AC-A6-3 as extended). The app is drawn in the state the prototype shows, by its own code: `?window=paired`
// answers its commands as a paired daemon would, with the prototype's names, and `waits` cards wait for an answer.
const PAIRED_WINDOW = `(() => {
  const q = new URLSearchParams(location.search);
  if (q.get('window') !== 'paired') return;
  const callbacks = new Map();
  const GEMINI = "delphi connect gemini: plan (nothing has been run or written yet)\\nDelphi's own files (written now, no question asked; --remove takes them out):\\n  /Users/you/.gemini/extensions/delphi/DELPHI.md  (differs: it will be replaced (a file Delphi did not write is never touched; see below))\\n  /Users/you/.gemini/extensions/delphi/adapter.json  (already there, unchanged)";
  const reply = {
    info: () => ({ workspace_name: 'delphi', version: '0.7.0', roles: {}, projects: [{ name: 'delphi', root: '~/delphi', home: true }] }),
    conn: () => ({ connected: true, detail: '', paired: q.get('key') ?? 'pair-7f3a…9c12', grants: (q.get('grants') ?? 'read,control').split(','), methods: ['owed.list', 'ratify.preview', 'ratify.apply'] }),
    state: () => ({ mission_id: 'm-shown', tasks: {}, agents: {}, nodes: {}, approvals: {}, councils: [], changes: [], lines: [] }),
    snapshot: () => ({ events: [] }), session: () => ({}), needs: () => ({ cards: 0, not_checked: 0 }), owed: () => ({ rows: [] }),
    approvals: () => Array.from({ length: Number(q.get('waits') ?? 0) }, (_, i) => ({ approval_id: 'ap_' + i, task_id: 't_' + i, tier: 'red', role: 'builder', summary: 'a card' })),
    projects: () => ({ lines: [{ key: 'h1/p1', hash: 'h1', project: 'p1', kind: 'project', name: 'delphi', under: null, waiting: 0, status: null, reason: null, running: true }], more: 0, last: { key: 'h1/p1', name: 'delphi' }, held: true, current: null }),
    open_project: () => ({ hash: 'h1', project: 'p1', mission: 'm-shown', cards_only: false, unpaired: false }), show_project: () => true,
    daemons: () => ({ held: false, current: 'h1', app_version: '0.7.0', daemons: [{ hash: 'h1', state: 'running', answers: true, workspace_name: 'delphi', workspace: '~/delphi', home: '~/.delphi', version: '0.7.0', pid: 1, started: '', summary: null }] }),
    // Settings' first page (spec 151 §17.2): a preview, and a plan for each tool but agy, whose plan fails. Every value is made up.
    nonce: () => 'n'.repeat(32), guard_rearm: () => 'm'.repeat(32),
    ratify_preview: ({ arg }) => ({ preview_id: 'rp_0123456789abcdef01234567', hash: 'c'.repeat(64), kind: 'setting', target: arg.target, red: true, apply: true, diff: '  [search]\\n- providers = ["parallel"]\\n+ providers = ' + arg.proposed + '\\n', what_changes: ['Widens what agents can reach.', arg.target + ' changes.'], expires_in: 600 }),
    work_read: ({ what, arg }) => {
      // The native side's answer (spec 151 §18.2), one set of tags or another; status=wait never answers.
      if (what === 'connect_status') {
        const row = (host, tag, missing = [], old = []) => ({ host, tag, missing, old });
        const set = q.get('status') ?? 'one';
        if (set === 'wait') return new Promise(() => {});
        if (set === 'two') return { hosts: [row('claude-code', 'incompatible'), row('agy', 'connected'), row('codex', 'connected'), row('copilot', 'none', ['plugin']), row('gemini', 'old', [], ['server', 'section'])] };
        return { hosts: [row('claude-code', 'connected'), row('agy', 'old', [], ['server', 'section']), row('codex', 'none', ['server', 'section']), row('copilot', 'partly', ['launch']), row('gemini', 'unknown')] };
      }
      if (what !== 'connect_plan') throw new Error('not served here');
      if (arg.host === 'agy') throw new Error('the daemon refused (-32000): delphi connect: agy was not found on this computer');
      const command = 'delphi connect ' + arg.host + (arg.action === 'update' ? ' --update' : '');
      // The words of the real plan (crates/delphi-engine/src/host_install.rs), with made-up paths. Gemini's files are there already.
      if (arg.host === 'gemini') return { host: arg.host, action: arg.action, command, plan: GEMINI, plan_blake3: 'c'.repeat(64), phrase: arg.action + ' ' + arg.host };
      return { host: arg.host, action: arg.action, command, plan: 'would write  ~/.example/' + arg.host + '/config\\nwould add    the delphi MCP server\\nwould keep   everything else in the file', plan_blake3: 'c'.repeat(64), phrase: arg.action + ' ' + arg.host };
    },
    work_act: ({ arg }) => {
      if (arg.act !== 'connect_run') throw new Error('not served here');
      if (arg.host === 'gemini') return { ok: true, output: GEMINI + '\\nwrote /Users/you/.gemini/extensions/delphi/DELPHI.md' };
      return { ok: true, output: 'would write  ~/.example/codex/config\\nwould add    the delphi MCP server\\nwould keep   everything else in the file\\nwrote /Users/you/.codex/delphi/DELPHI.md\\nNot run. To add the server yourself: codex mcp add delphi -- /Users/you/.local/bin/delphi mcp\\nNot changed: /Users/you/.codex/AGENTS.md. To add the section yourself, paste the block above into it.' };
    },
    ratify_apply: () => new Promise(() => {}),
    'plugin:event|listen': ({ event, handler }) => { (window.__heard ??= {})[event] = (payload) => callbacks.get(handler)?.({ event, payload }); return 1; }, 'plugin:event|unlisten': () => null,
  };
  window.__TAURI_INTERNALS__ = { transformCallback: (cb) => { callbacks.set(callbacks.size + 1, cb); return callbacks.size; }, invoke: async (cmd, args) => { (window.__sent ??= []).push([cmd, args]); if (!reply[cmd]) throw new Error('not served here'); return reply[cmd](args ?? {}); } };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})()`;
await send('Page.addScriptToEvaluateOnNewDocument', { source: PAIRED_WINDOW }, s);
// Each part of the bar: its name, where it is in the prototype and in the app, and when it is drawn.
const PARTS = [
  ['the sidebar button', '#sidebar-btn', '.icon-btn'], ["the sidebar button's icon", '#sidebar-btn svg', '.icon-btn svg'],
  ['the lockup', '.brand svg', '.brand svg'],
  ['the switcher button', '#ws-btn', '.where-btn'], ["the switcher's dot", '#ws-active-dot', '.where-btn .live-dot'], ["the switcher's name", '#ws-name', '.where-name'], ["the switcher's chevron", '#ws-btn svg', '.where-btn svg'],
  ['the connection button', '#conn-btn', '.conn-btn'], ["the connection's dot", '#conn-dot', '.conn-btn .live-dot'], ["the connection's word", '#conn-label', '.conn-text'],
];
const HIDDEN_PARTS = [['the count beside the sidebar button', '#collapsed-decisions-badge', '.toggle-badge'], ...PARTS.slice(0, 3)];
const POPOVER_PARTS = [
  ["the popover's title", '#conn-popover strong', '.conn-popover strong'], ['Refresh', '#conn-refresh-btn', '.conn-popover button'],
  ...[1, 2, 3].flatMap((n) => [['label', 1], ['value', 2]].map(([what, c]) => [`row ${n}'s ${what}`, `#conn-popover .conn-kv:nth-of-type(${n + 1}) > span:nth-child(${c})`, `.conn-popover .conn-kv:nth-of-type(${n + 1}) > span:nth-child(${c})`])),
];
/** Where each part is drawn, from the bar's top left corner, with its shape, its type and the names of the theme's colours it has. Both pages have the same font files (`GIVE_FONTS`). */
const MEASURE = (which, parts) => `(() => {
  const seen = (sel) => [...document.querySelectorAll(sel)].find((e) => e.getBoundingClientRect().width > 0) ?? null;
  const bar = document.querySelector('header'), from = bar.getBoundingClientRect(), root = getComputedStyle(document.documentElement);
  const paint = document.createElement('i'); document.body.append(paint);
  const named = Object.fromEntries(['side', 'panel', 'line', 'text', 'muted', 'dim', 'hover', 'live', 'amber', 'badge-bg'].map((t) => { paint.style.color = 'var(--' + t + ')'; return [t, getComputedStyle(paint).color]; }));
  paint.remove();
  const ground = getComputedStyle(bar).backgroundColor;
  const names = (c) => (/, 0\\)$/.test(c) || c === ground ? ['the bar'] : Object.keys(named).filter((t) => named[t] === c));
  const at = (n) => Math.round(n * 100) / 100;
  const read = (e) => {
    if (!e) return null;
    const c = getComputedStyle(e), r = e.getBoundingClientRect(), svg = e.tagName === 'svg', borders = c.borderTopWidth !== '0px';
    return { x: at(r.x - from.x), y: at(r.y - from.y), w: at(r.width), h: at(r.height), radius: c.borderTopLeftRadius, border: borders ? c.borderTopWidth + ' ' + c.borderTopStyle : 'none', text: e.children.length || svg ? '' : e.textContent, ...([...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) ? { size: c.fontSize, weight: c.fontWeight } : {}),
      colours: { ground: names(c.backgroundColor), ink: names(svg ? c.stroke === 'none' ? c.fill : c.stroke : c.color), ...(borders ? { border: names(c.borderTopColor) } : {}) } };
  };
  return { bar: { ...read(bar), x: 0, y: 0, line: names(getComputedStyle(bar).borderBottomColor) }, ...Object.fromEntries(${JSON.stringify(parts)}.map((p) => [p[0], read(seen(p[${which}]))])) };
})()`;
/** What differs, as sentences; empty when each part is in the prototype's place, size, shape and type, on the same kind of ground. */
const barDifferences = (want, got) => {
  const out = [];
  for (const [part, w] of Object.entries(want)) {
    const g = got[part];
    if (!w || !g) { out.push(`${part}: ${w ? 'not in the app' : 'not found in the prototype'}`); continue; }
    for (const k of ['x', 'y', 'w', 'h']) if (Math.abs(w[k] - g[k]) > 0.1) out.push(`${part}: ${k} ${g[k]}, prototype ${w[k]}`);
    for (const k of ['radius', 'border', 'text', 'size', 'weight']) if (w[k] !== g[k]) out.push(`${part}: ${k} ${g[k]}, prototype ${w[k]}`);
    // A colour is compared by its name in the theme, not its shade; one the theme names twice is either.
    for (const k of Object.keys(w.colours)) if (!w.colours[k].some((n) => (g.colours[k] ?? []).includes(n))) out.push(`${part}: ${k} ${g.colours[k] ?? 'none'}, prototype ${w.colours[k]}`);
  }
  return out;
};
await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)' }, s);
for (const [mode, light] of [['dark', false], ['light', true]]) {
  await scheme(mode);
  await go(proto);
  if (light) await evaluate(`document.getElementById('toggle-theme').click()`);
  const want = { shown: await evaluate(MEASURE(1, PARTS)) };
  await evaluate(`document.getElementById('conn-btn').click()`);
  want.popover = await evaluate(MEASURE(1, POPOVER_PARTS));
  want.box = await evaluate(MEASURE(1, [['the popover', '#conn-popover', '.conn-popover']]));
  await evaluate(`document.getElementById('sidebar-btn').click()`); await sleep(400);
  want.hidden = await evaluate(MEASURE(1, HIDDEN_PARTS));
  await send('Emulation.setDeviceMetricsOverride', { width: Math.round(want.shown.bar.w), height: H, deviceScaleFactor: 1, mobile: false }, s);
  await go(`${origin}/?window=paired&waits=${want.hidden['the count beside the sidebar button'].text}#activity`);
  const got = { shown: await evaluate(MEASURE(2, PARTS)) };
  await evaluate(`document.querySelector('header .conn-btn').click()`); await sleep(100);
  got.popover = await evaluate(MEASURE(2, POPOVER_PARTS));
  got.box = await evaluate(MEASURE(2, [['the popover', '#conn-popover', '.conn-popover']]));
  await evaluate(`document.querySelector('header .icon-btn').click()`); await sleep(400);
  got.hidden = await evaluate(MEASURE(2, HIDDEN_PARTS));
  // The app remembers its sidebar: shown again for the checks that follow.
  await evaluate(`document.querySelector('header .icon-btn').click()`); await sleep(100);
  // Its rows are the status, Delphi's version and the project (spec 151 §14.3 exception 6), and Details: each row's place and type are the
  // prototype's, its words and so the words' widths are not, and the box is as high as what it holds.
  for (const m of [want.popover, got.popover]) for (const [k, v] of Object.entries(m)) if (v && /^row|title$/.test(k)) { v.text = ''; v.w = 0; if (/value/.test(k)) v.x = 0; }
  if (got.box['the popover'] && want.box['the popover']) want.box['the popover'].h = got.box['the popover'].h;
  for (const [key, when] of [['shown', 'the sidebar shown'], ['hidden', 'the sidebar hidden'], ['popover', 'the connection popover open'], ['box', "the popover's place, width and shape"]]) {
    const d = barDifferences(want[key], got[key]);
    fail(`title bar (${mode}), ${when}: every part is where, and as large, as in the prototype (151 §15.1)`, d.length === 0, d.join('; '));
  }
  await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);
}
await send('Emulation.setUserAgentOverride', { userAgent: '' }, s);

for (const [mode, light] of [['dark', false], ['light', true]]) {
  // The prototype: its own theme button, then each panel by its sidebar item.
  await scheme(mode);
  await go(proto);
  if (light) await evaluate(`document.getElementById('toggle-theme').click()`);
  const wantLockup = await evaluate(LOCKUP(`document.querySelector('header.topbar')`));
  const wantPixels = await lockupPixels(`document.querySelector('header.topbar')`, light ? '#ffffff' : '#000000');
  for (const [p] of PANELS) {
    await evaluate(`document.querySelector('[data-view="${p}"]').click()`); await sleep(250); await shot(`${p}-${mode}-prototype`);
    if (mode === 'dark') protoHeads.set(p, await evaluate(HEADS(`document.querySelector('section.view.active')`)));
  }
  // The app's lockup against the prototype's, in this theme.
  await go(`${origin}/?daemons=one#activity`);
  const gotLockup = await evaluate(LOCKUP(`document.querySelector('header.titlebar')`));
  const same = JSON.stringify(gotLockup) === JSON.stringify(wantLockup);
  fail(`title bar (${mode}): the prototype draws one lockup of three circles and a word`, wantLockup?.shown === 1 && wantLockup.shapes.map((e) => e.tag).join() === 'circle,circle,circle,text', JSON.stringify(wantLockup));
  fail(`title bar (${mode}): the lockup's shapes, colours, type and place in the bar are the prototype's (151 §14.5 item 1)`, same, same ? '' : `app ${JSON.stringify(gotLockup)}, prototype ${JSON.stringify(wantLockup)}`);
  const gotPixels = await lockupPixels(`document.querySelector('header.titlebar')`, light ? '#ffffff' : '#000000');
  const off = wantPixels && gotPixels ? await pixelDiff(gotPixels, wantPixels) : null;
  fail(`title bar (${mode}): the lockup drawn is the prototype's, on one background, but for the edges of its circles`, !!off && off.most <= EDGE, JSON.stringify(off));
  say(`title bar (${mode}): the lockup against the prototype's: ${JSON.stringify(off)}`);
  const brand = await evaluate(BRAND);
  fail(`title bar (${mode}): one image named DELPHI, nothing beside it, nothing fetched, none of the six dots (151 §14.5 items 1 and 2)`, brand.role === 'img' && brand.name === 'DELPHI' && brand.children === 1 && brand.dots === 0 && brand.fetched === 0, JSON.stringify(brand));
  // The app: the system's colour scheme, one daemon attached, each screen by its address.
  for (const [p, screen] of PANELS) {
    await go(`${origin}/?daemons=one#${screen}`);
    await shot(`${p}-${mode}-app`);
    if (mode === 'dark') appHeads.set(p, await evaluate(HEADS(`document.querySelector('main')`)));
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
    if (screen === 'settings') fail('Settings opens on Connectors & CLIs', /Connectors/.test(v.tab ?? ''), v.tab ?? '');
    if (screen === 'council') fail('Councils opens on its front page', v.councilFront);
    if (screen === 'output') fail('Work Output under KNOWLEDGE, beside Library (138b-A8 §19.3 item 1)', v.groups.find((g) => g.title === 'KNOWLEDGE')?.items.map((i) => i.label).join(',') === 'Library,Work Output');
  }
}

/** Text cut off by its box or the window, in the title bar, the sidebar, a page's head and the popovers (the checks at 1,024 px below). */
const CUT = `(() => {
  const cut = [];
  const sel = 'header.titlebar *, nav.menu *, .view-head *, .conn-popover *, .switcher .ws-opt *, .open-strip *, .segmented *';
  for (const el of document.querySelectorAll(sel)) {
    if (el.closest('.sr-only')) continue;
    if (!el.childNodes.length || ![...el.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim())) continue;
    const r = el.getBoundingClientRect();
    if (r.width === 0 && r.height === 0) continue;
    // A project's name in the switcher is the one text that is shortened (spec 151 §17.1 item 2).
    if (el.matches('.switcher .ws-name')) continue;
    // Text overflowing a box that clips (hidden, an ellipsis) is cut; a box that lets it show (a button's hit area) is not.
    const clips = getComputedStyle(el).overflowX !== 'visible';
    if ((clips && el.scrollWidth > el.clientWidth + 1) || r.right > window.innerWidth + 0.5 || r.left < -0.5) cut.push(el.textContent.trim().slice(0, 40));
  }
  return cut;
})()`;

// Settings' first page (spec 151 §17.2, S12e) beside the prototype's, at three widths, in both themes. Each part is measured from the
// column's left edge and the table's top; what §17.2 item 2 leaves empty and exceptions 10 and 11 are not compared,
// nor is the shade of the letters: the app's are the ones that meet its contrast (§15, §17.3).
const FIRST = (root) => `(() => {
  const col = ${root}, seen = (e) => !!e && e.getBoundingClientRect().height > 0;
  const table = col.querySelector('.cap-table'), from = { x: col.getBoundingClientRect().x, y: table.getBoundingClientRect().y };
  const at = (n) => Math.round(n * 10) / 10;
  const read = (e, more = []) => { if (!seen(e)) return null; const r = e.getBoundingClientRect(), c = getComputedStyle(e); return Object.fromEntries([['x', at(r.x - from.x)], ['w', at(r.width)], ['h', at(r.height)], ['size', c.fontSize], ['weight', c.fontWeight], ...more.map((k) => [k, c[k]])]); };
  const box = ['paddingLeft', 'paddingTop', 'borderTopLeftRadius', 'backgroundColor'];
  const cards = [...col.querySelectorAll('.card')].filter((c) => seen(c) && !/Preview \\(Red\\)$|^Connect /.test(c.querySelector('button')?.textContent ?? '') && /MCP Connectors|Web Search/.test(c.textContent));
  const [mcp, web] = cards, leaf = (r, words) => [...r.querySelectorAll('div, h2')].find((e) => e.textContent.startsWith(words) && !e.querySelector('div, h2, button'));
  const text = (e) => e.textContent.replace(/\\s+/g, '');
  const rows = [...table.querySelectorAll('tbody tr')], row = (n) => rows.find((r) => text(r.cells[0]) === n);
  return {
    column: at(col.getBoundingClientRect().width), rowHeights: rows.map((r) => at(r.getBoundingClientRect().height)),
    heads: [...table.querySelectorAll('th')].map((e) => text(e.firstChild)), order: rows.map((r) => text(r.cells[0])), signs: Object.fromEntries(rows.map((r) => [text(r.cells[0]), [1, 2, 3].map((i) => (r.cells[i].querySelector('[aria-hidden]') ?? r.cells[i]).textContent.trim()).join('')])),
    options: [...mcp.querySelectorAll('option')].map((o) => o.value),
    words: [text(mcp.firstElementChild), text(mcp.children[1]), ...[...mcp.querySelectorAll('input')].map((i) => i.placeholder), text(mcp.querySelector('button')), text(web.firstElementChild), ...[...web.children[1].children].map(text)],
    parts: {
      'the table': read(table, box), 'a head cell': read(table.querySelector('th'), ['paddingLeft', 'backgroundColor', 'letterSpacing']), "a row's name": read(row('claude').cells[0].querySelector('strong')), 'a sign': read(row('claude').cells[1], ['paddingLeft']), "a status cell's tag": read(row('claude').querySelector('.tag'), box.concat('borderTopStyle')), 'Edit quota_source': read(row('claude').querySelector('button'), box),
      'the connector card': read(mcp, box), "the connector card's title": read(leaf(mcp, 'MCP Connectors')), "the connector card's hint": read(mcp.children[1]),
      'the name': read(mcp.querySelector('input'), box.concat('borderTopColor')), 'the field': read(mcp.querySelector('select'), box), 'the value': read(mcp.querySelectorAll('input')[1], box), 'Preview (Red)': read(mcp.querySelector('button'), box),
      'the search card': read(web, box), "the search card's title": read(leaf(web, 'Web Search')), "the search card's tag": read(web.querySelector('.tag'), box), 'Edit providers': read(web.querySelectorAll('button')[0], box), 'Edit credential': read(web.querySelectorAll('button')[1], box),
    },
  };
})()`;
const firstDifferences = (want, got) => {
  const out = [];
  // Below its full width the column is what the window leaves beside the sidebar, which is the shell's row of the ledger, not this page's.
  const wider = got.column - want.column;
  if (wider && got.column >= 940) out.push(`column ${got.column}, prototype ${want.column}`);
  if (want.heads.join() !== got.heads.slice(0, 6).join() || got.heads[6] !== 'Connect') out.push(`columns ${got.heads}`);
  if (want.order.join() !== got.order.filter((n) => want.order.includes(n)).join()) out.push(`rows ${got.order}`);
  for (const n of want.order) if (want.signs[n] !== got.signs[n]) out.push(`${n}: ${got.signs[n]}, prototype ${want.signs[n]}`);
  if (want.options.join() !== got.options.join()) out.push(`fields ${got.options}`);
  want.words.forEach((w, i) => { if (w !== got.words[i]) out.push(`"${got.words[i]}", prototype "${w}"`); });
  for (const [part, w] of Object.entries(want.parts)) for (const k of Object.keys(w ?? {})) {
    const g = got.parts[part]?.[k];
    // The columns share the table's width by what they hold, and Connect is one more (exception 10): a cell's place and width are not compared.
    if (/cell|sign|quota|name$/.test(part) && part !== 'the name' && (k === 'x' || (k === 'w' && !/quota/.test(part)))) continue;
    // Its rows are more (§17.2 item 1); a card's own letters are its children's; a tag's ground is mixed from §17.3's colours.
    if ((part === 'the table' && k === 'h') || (/ card$/.test(part) && k === 'size') || (/tag$/.test(part) && k === 'backgroundColor')) continue;
    if (/^[xw]$/.test(k) && Math.abs(w[k] + wider - (g ?? 1e9)) <= 1) continue;
    if (typeof w[k] === 'number' ? Math.abs(w[k] - (g ?? 1e9)) > 1 : w[k] !== g) out.push(`${part}: ${k} ${g}, prototype ${w[k]}`);
  }
  return out;
};
const clickText = (words, root = 'main') => evaluate(`(() => { const b = [...document.querySelectorAll('${root} button')].find((e) => (e.getAttribute('aria-label') ?? e.textContent) === ${JSON.stringify(words)}); b?.click(); return !!b; })()`);
const typeInto = (label, value) => evaluate(`(() => { const i = document.querySelector('main input[aria-label=${JSON.stringify(label)}]'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, ${JSON.stringify(value)}); i.dispatchEvent(new Event('input', { bubbles: true })); })()`);
const MADE_UP = 'sk-live-MADEUP1';
for (const [mode, light] of [['dark', false], ['light', true]]) for (const width of [1024, 1280, 1440]) {
  await send('Emulation.setDeviceMetricsOverride', { width, height: H, deviceScaleFactor: 1, mobile: false }, s);
  await scheme(mode);
  const at = `Settings, first page (${mode}, ${width} px)`, name = (what) => `settings-${mode}-${width}-${what}`;
  await go(proto);
  if (light) await evaluate(`document.getElementById('toggle-theme').click()`);
  await evaluate(`document.querySelector('[data-view="settings"]').click()`); await sleep(250);
  const want = await evaluate(FIRST(`document.getElementById('stab-connectors')`));
  await shot(name('prototype'));
  await evaluate(`document.querySelector('#stab-connectors [data-ratify-open="search.providers"]').click()`); await sleep(100);
  await evaluate(`document.getElementById('ratify-run-preview-btn').click()`); await sleep(900);
  await shot(name('preview-prototype'));
  const open = async (grants, status = 'one') => { await go(`${origin}/?window=paired&key=app-0a1b2c&grants=${grants}&status=${status}#settings`); };
  const calm = async (what) => {
    const cut = await evaluate(CUT), over = await evaluate(`[...document.querySelectorAll('.settings-first *')].filter((e) => e.getBoundingClientRect().right > document.querySelector('.settings-first').getBoundingClientRect().right + 1).map((e) => e.textContent.slice(0, 40))`);
    fail(`${at}, ${what}: no text cut off, nothing outside the column`, cut.length + over.length === 0, [...cut, ...over].join(' | '));
    await shot(name(what));
  };
  await open('read,control,ratify');
  const got = await evaluate(FIRST(`document.querySelector('.settings-first')`));
  const d = firstDifferences(want, got);
  fail(`${at}: the table and the two cards are the prototype's (151 AC-A6-17)`, d.length === 0, d.join('; '));
  fail(`${at}: every row is one line`, got.rowHeights.every((h) => h <= Math.max(...want.rowHeights) + 1), got.rowHeights.join());
  await calm('app');
  // The Status column (§18.2, AC-A6-19): every tag, "Checking…", and one line a row in each.
  const statuses = () => evaluate(`[...document.querySelectorAll('.settings-first tbody tr')].map((r) => r.cells[5].firstChild.textContent)`);
  const edges = () => evaluate(`[...document.querySelectorAll('.settings-first th')].map((e) => Math.round(e.getBoundingClientRect().x)).join()`);
  const stood = await edges();
  const oneLine = async (what, words) => {
    const now = await statuses(), h = (await evaluate(FIRST(`document.querySelector('.settings-first')`))).rowHeights;
    fail(`${at}, ${what}: each status is drawn, and every row is one line`, now.join() === [...words, '—', '—', '—'].join() && h.every((x) => x <= Math.max(...want.rowHeights) + 1), `${now} ${h}`);
    fail(`${at}, ${what}: no column moves with what Status says`, await edges() === stood, `${await edges()}, ${stood}`);
  };
  await oneLine('the tags', ['Connected', 'Out of date', 'Not connected', 'Partly set up', 'Not known']);
  await open('read,control,ratify', 'two');
  await oneLine('the other tags', ['Not compatible', 'Connected', 'Connected', 'Not connected', 'Out of date']);
  await calm('other-tags');
  await open('read,control,ratify', 'wait');
  await oneLine('the first read', Array(5).fill('Checking…'));
  await calm('checking');
  await open('read,control,ratify');
  await clickText('Edit search.providers ◆'); await typeInto('Proposed value', '["parallel", "brave"]'); await clickText('Preview (Red)'); await sleep(900);
  fail(`${at}: a preview is drawn at the top with its Apply`, await evaluate(`document.querySelector('.settings-open')?.textContent.includes('+ providers') && [...document.querySelectorAll('.settings-open button')].some((b) => b.textContent === 'Apply' && !b.disabled)`));
  await calm('preview');
  await clickText('Close'); await clickText('Edit search.brave.credential ◆'); await typeInto('Proposed value', MADE_UP);
  await evaluate(`window.__sent = []`); await clickText('Preview (Red)'); await sleep(300);
  fail(`${at}: a pasted key is in no request, not on the page, and its field is empty`, await evaluate(`!JSON.stringify(window.__sent).includes('MADEUP') && !window.__sent.some(([c]) => c === 'ratify_preview') && !document.documentElement.outerHTML.includes('MADEUP') && document.querySelector('input[aria-label="Proposed value"]').value === '' && document.querySelector('.settings-open').textContent.includes('Nothing was sent')`));
  await calm('refused');
  await clickText('Connect codex…'); await sleep(300);
  fail(`${at}: a plan is drawn, and Run waits for the phrase`, await evaluate(`document.querySelector('.settings-open').textContent.includes('would add') && [...document.querySelectorAll('.settings-open button')].some((b) => b.textContent === 'Run' && b.disabled)`));
  await calm('plan');
  await clickText('Connect agy…'); await sleep(300);
  fail(`${at}: a failed plan says why`, await evaluate(`document.querySelector('.settings-open').textContent.includes('agy was not found on this computer')`));
  await calm('plan-failed');
  // Update for a tool that has none of its own, and what is said after a run (spec 152 AC-3).
  await clickText('Update'); await sleep(200);
  fail(`${at}: Update for agy points to Connect, with no plan asked for`, await evaluate(`document.querySelector('.settings-open').textContent.includes('Connect also brings') && !window.__sent.some(([c, a]) => c === 'work_read' && a.arg?.host === 'agy' && a.arg.action === 'update')`));
  await calm('update-by-connect');
  const runNow = async (host) => {
    await clickText('Close'); await clickText(`Connect ${host}…`); await sleep(300);
    await evaluate(`(() => { const i = document.querySelector('.settings-confirm input'); Object.getOwnPropertyDescriptor(HTMLInputElement.prototype, 'value').set.call(i, 'connect ${host}'); i.dispatchEvent(new Event('input', { bubbles: true })); })()`); await sleep(900);
    await clickText('Run'); await sleep(300);
  };
  await runNow('codex');
  fail(`${at}: a run that left a part says which, and not "Connected."`, await evaluate(`(() => { const t = document.querySelector('.settings-open').textContent; return t.includes('Not finished.') && t.includes('codex mcp add delphi') && !t.includes('Connected.'); })()`));
  await calm('run-left');
  await runNow('gemini');
  fail(`${at}: Connect again is said as an update`, await evaluate(`document.querySelector('.settings-open').textContent.includes("Delphi's files for gemini are up to date.")`));
  await calm('run-updated');
  await clickText('Close'); await clickText('Edit search.providers ◆'); await typeInto('Setting', MADE_UP); await typeInto('Proposed value', 'true');
  await evaluate(`window.__sent = []`); await clickText('Preview (Red)'); await sleep(300);
  fail(`${at}: a key pasted as a name is in no request and not on the page, and both fields are empty`, await evaluate(`!JSON.stringify(window.__sent).includes('MADEUP') && !document.documentElement.outerHTML.includes('MADEUP') && ['Setting', 'Proposed value'].every((l) => document.querySelector('input[aria-label="' + l + '"]').value === '')`));
  await calm('refused-name');
  await typeInto('Setting', 'search.providers'); await typeInto('Proposed value', '["brave"]'); await clickText('Preview (Red)'); await sleep(900); await clickText('Apply'); await sleep(100);
  await evaluate(`window.__heard['delphi://conn']({ connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'ratify'], methods: ['owed.list', 'ratify.preview', 'ratify.apply'], epoch: 9 })`); await sleep(300);
  fail(`${at}: a connection lost during an Apply leaves one line`, await evaluate(`document.querySelector('.settings-open').textContent.includes('may have been made')`));
  await calm('connection-lost');
  await open('read');
  fail(`${at}: without the permission every ◆ button is off, and the command is said once`, await evaluate(`[...document.querySelectorAll('main button')].filter((b) => b.textContent.includes('◆')).every((b) => b.disabled) && document.querySelector('main').textContent.split('delphi app grant').length === 2`));
  await calm('no-permission');
}
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);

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

// Chat as it is used, not only as it is labelled: it opens at its newest message, follows a new one, leaves someone who scrolled up
// where they are, and a reply's open menu holds all of its text.
const END = `(() => { const b = document.querySelector('.chat-stream'); return b ? { over: b.scrollHeight - b.clientHeight, left: Math.round(b.scrollHeight - b.clientHeight - b.scrollTop) } : null; })()`;
const GROW = `(() => { const d = document.createElement('div'); d.style.height = '300px'; d.style.flexShrink = '0'; document.querySelector('.chat-stream').firstElementChild.appendChild(d); })()`;
await send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 560, deviceScaleFactor: 1, mobile: false }, s);
await go(`${origin}/?daemons=one#activity`);
const opened = await evaluate(END);
fail('Chat opens at its newest message', !!opened && opened.over > 100 && opened.left <= 1, JSON.stringify(opened));
await shot('chat-opened');
await evaluate(GROW); await sleep(200);
const grown = await evaluate(END);
fail('Chat follows a new message', !!grown && grown.over > opened.over && grown.left <= 1, JSON.stringify(grown));
await evaluate(`document.querySelector('.chat-stream').scrollTop = 0`); await sleep(200);
await evaluate(GROW); await sleep(200);
fail('Chat leaves a reader who scrolled up where they are', (await evaluate(`document.querySelector('.chat-stream').scrollTop`)) === 0);
await evaluate(`document.querySelector('.msg-more-btn')?.click()`); await sleep(100);
await evaluate(`[...document.querySelectorAll('.msg-menu button')].find((b) => b.textContent === 'Details')?.click()`); await sleep(100);
// The sample's ids are short, so a hash of the daemon's length stands in for one.
const menu = await evaluate(`(() => { const m = document.querySelector('.msg-menu'), h = m?.querySelector('.hash'); if (!h) return null; const x = document.createElement('div'); x.innerHTML = 'bound by hash <span class="mono"></span>'; x.lastChild.textContent = 'f9945d40c345e38e'.repeat(4); h.appendChild(x); const r = x.lastChild.getBoundingClientRect(), b = m.getBoundingClientRect(); return { text: Math.round(r.right), box: Math.round(b.right) }; })()`);
fail("a reply's menu holds all of its text", !!menu && menu.text <= menu.box, JSON.stringify(menu));
await shot('chat-menu');
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);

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

// Two layout faults of 2026-12-24 (spec 151 §14.2): an open card was cut off in a box of its own inside the Decisions pane, and a long
// status tag ran out of the Library's side box. `?window=cards` answers the app as a paired daemon with one item of each kind the
// pane draws, the first a long Red card; every value is made up here.
const CARDS_WINDOW = `(() => {
  if (new URLSearchParams(location.search).get('window') !== 'cards') return;
  const hash = 'f9945d40c345e38e'.repeat(4), lines = (n, word) => Array.from({ length: n }, (_, i) => word + ' ' + (i + 1)).join('\\n');
  const project = { id: 'a'.repeat(32), name: 'Harbour tables for the whole of the northern coast', under: 'work' };
  const card = (id, tier, payload, summary) => ({ approval_id: id, task_id: 't_1', role: 'builder', tier, tool: 'shell', pattern: 'shell make *', summary, payload, payload_blake3: hash, workspace: 'ws_0000000000000000', timeout_secs: 600, similar_allowed: tier !== 'red', session_allowed: tier !== 'red', since_ms: 1766600000000, project });
  const owed = (kind, id, label) => ({ kind, id, label, age_secs: 720, count: 1, payload_blake3: hash, if_accept: 'The change is kept.', if_decline: 'Nothing changes.' });
  const host = 'tides.example';
  const work = {
    rules: { rules: [{ ref: 'm-tides/r-1', key: 'rule:' + '0c'.repeat(12), content_blake3: hash, scopes: ['workspace', 'operator'], op: 'add', scope: 'workspace', text: lines(24, 'Say which harbour a tide table is for, rule line'), rationale: 'Two tables were mixed up.', source: { by: 'scout', mission: 'm-tides' }, taint: 'trusted', blocked: [] }], lessons: [], promotions: 0 },
    held: { items: [{ entry_id: 'he-' + '0b'.repeat(12), content_blake3: hash, summary: 'Spring tides reach 4.2 m.', taint: 'untrusted', source: { host, url: 'https://' + host + '/tables', class: 'web', retrieved: '2026-12-24' } }], staged: ['scout', 'writer'].map((to, i) => ({ entry_id: 'sp-' + ('0' + i).repeat(12), content_blake3: hash, kind: 'lesson', proposal: 'p-' + i, target: 'agents/' + to + '/LESSONS.md', summary: 'A lesson for the ' + to, diff: lines(40, '+ a lesson line'), red: false, secret: false, apply: true })) },
  };
  const reply = {
    info: () => ({ workspace_name: 'sample', version: '0.7.0', roles: {}, projects: [{ name: 'sample', root: '~/sample', home: true }] }),
    conn: () => ({ connected: true, detail: '', paired: 'app-0a1b2c', grants: ['read', 'control', 'answer', 'review', 'private', 'ratify'], methods: ['answer', 'owed.list', 'decision.get', 'decision.resolve', 'decision.snooze', 'digest.answer', 'digest.review', 'pending.list', 'pending.ratify', 'pending.discard', 'decisions.review', 'ratify.preview', 'rules.list', 'retro.accept', 'retro.reject'] }),
    state: () => ({ mission_id: 'm-tides', tasks: {}, agents: {}, nodes: {}, approvals: {}, councils: [], changes: [], lines: [] }),
    snapshot: () => ({ events: [] }), session: () => ({}), needs: () => ({ cards: 0, not_checked: 0 }), nonce: () => 'n1', guard_rearm: () => 'n2',
    approvals: () => [card('ap_1', 'red', { command: 'git push origin tides', cwd: '.', env: 'TIDES=1', note: lines(14, 'a line of the exact argument'), remote: 'origin' }, 'push the tides branch'), card('ap_2', 'amber', { command: 'make docs', cwd: '.' }, 'make docs')],
    source_cards: () => ({ cards: [{ id: 'raised:rd_1', mission_id: 'm-tides', host, host_unicode: host, payload_blake3: hash, evidence: { host, host_unicode: host, runs: 2, pages: 2, claims: 4, quotes_found: 4, contested: 1, disproved: 0 }, project, kinds: ['standards', 'government', 'journal', 'encyclopedia', 'documentation', 'news'] }],
      fetch_requests: [{ id: 'raised:rd_2', mission_id: 'm-tides', topic_id: 'tp_tides', payload_blake3: hash, raised_at: 1765000000, project: null, items: Array.from({ length: 6 }, (_, i) => ({ index: i, type: 'url', url: 'https://www.' + host + '/tables/' + i, host: 'www.' + host, host_unicode: 'www.' + host, registrable: host, marks: [] })) }] }),
    owed: () => ({ items: [owed('decision', 'raised:rd_3', 'decision: question'), owed('digest', 'digest:pick-1', 'digest pick'), owed('rule', 'm-tides/r-1', 'proposed rule'), { ...owed('provisional', 'provisional:d-1', 'a decision made in a build'), task: 't_2' }],
      // Another conversation's question under the same id: the two are told apart by their mission alone.
      mission_id: 'm-tides', elsewhere: [{ ...owed('decision', 'raised:rd_3', 'decision: question'), mission_id: 'm-lamps', project }] }),
    decision: (a) => ({ mission_id: a.mission, decision: { id: a.id, kind: 'question', tier: 'amber', title: 'Which harbour first, in ' + a.mission + '?', requester: 'scout', raised_at: '2026-12-24T10:00:00Z', summary: 'The tables disagree on the harbour.', changes: Array.from({ length: 6 }, (_, i) => lines(3, 'change ' + (i + 1) + ' line')), choices: [{ id: 'north', label: 'The north harbour', reversible: true }, { id: 'south', label: 'The south harbour', reversible: true }], payload_blake3: hash }, answer: { act: a.id.startsWith('digest:') ? 'answer' : 'resolve', grant: 'answer', choices: ['north', 'south'] } }),
    work_read: (a) => work[a.what],
    projects: () => ({ lines: [{ key: 'h1/p1', hash: 'h1', project: 'p1', kind: 'project', name: 'sample', under: null, waiting: 0, status: null, reason: null, running: true }], more: 0, last: { key: 'h1/p1', name: 'sample' }, held: true, current: null }),
    open_project: () => ({ hash: 'h1', project: 'p1', mission: 'm-tides', cards_only: false, unpaired: false }), show_project: () => true,
    daemons: () => ({ held: false, current: 'h1', app_version: '0.7.0', daemons: [{ hash: 'h1', state: 'running', answers: true, workspace_name: 'sample', workspace: '~/sample', home: '~/.delphi', version: '0.7.0', pid: 1, started: '', summary: null }] }),
    'plugin:event|listen': () => 1, 'plugin:event|unlisten': () => null,
  };
  let n = 0;
  window.__TAURI_INTERNALS__ = { transformCallback: () => ++n, invoke: async (cmd, arg) => { const v = reply[cmd]?.(arg); if (v === undefined) throw new Error('not served here'); return v; } };
  window.__TAURI_EVENT_PLUGIN_INTERNALS__ = { unregisterListener: () => {} };
})()`;
await send('Page.addScriptToEvaluateOnNewDocument', { source: CARDS_WINDOW }, s);
/** What is wrong with the pane now, as sentences: it is read at its top, then scrolled to its end by its own scroll alone. */
const PANE = `(() => {
  const pane = document.querySelector('.split-detail'), out = [];
  if (!pane) return ['no pane'];
  const at = pane.getBoundingClientRect(), name = (e) => e.tagName.toLowerCase() + (e.className ? '.' + String(e.className).split(' ').join('.') : '');
  const empty = pane.querySelector('.empty');
  if (empty) out.push('the item is not drawn: ' + empty.textContent.slice(0, 80));
  if (document.querySelectorAll('main').length !== 1) out.push(document.querySelectorAll('main').length + ' main landmarks');
  if (Math.abs(at.bottom - window.innerHeight) > 1) out.push('the pane ends at ' + Math.round(at.bottom) + ' of ' + window.innerHeight);
  for (const e of pane.querySelectorAll('*')) {
    // The width and height 0 copy of a marked space, and words for a screen reader only, are out of sight on purpose.
    if (e.matches('.ws-real, .sr-only, input, select, option')) continue;
    const c = getComputedStyle(e), r = e.getBoundingClientRect();
    if (c.overflowY !== 'visible' && e.scrollHeight > e.clientHeight + 1 && r.height > 0 && c.display !== 'inline') out.push(name(e) + ' holds ' + e.scrollHeight + 'px in ' + e.clientHeight + 'px');
    if (r.width > 0 && r.right > at.right + 0.5) out.push(name(e) + ' passes the pane');
  }
  const seen = [...pane.querySelectorAll('button, summary')].filter((e) => e.getBoundingClientRect().height > 0), last = seen[seen.length - 1];
  const args = pane.querySelector('.args'), first = pane.querySelector('.answers button');
  if (args && first && args.getBoundingClientRect().bottom > first.getBoundingClientRect().top) out.push('an answer button is above the end of the exact arguments');
  pane.scrollTop = pane.scrollHeight;
  if (last) {
    const r = last.getBoundingClientRect(), hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    if (r.bottom > at.bottom || r.top < at.top || !(hit && last.contains(hit))) out.push('the last button, "' + last.textContent + '", is out of reach at the end of the pane (' + Math.round(r.top) + ' to ' + Math.round(r.bottom) + ')');
  }
  return out;
})()`;
/** The tags that pass the inside of the box they are in, or the window, or that do not hold their own words. */
const TAGS = `(() => [...document.querySelectorAll('main :is(.tag, .chip)')].filter((e) => {
  const r = e.getBoundingClientRect(); if (!r.width) return false;
  const box = e.closest('.wiki-infobox, .aside, .split-row, .card, .split-detail, main'), b = box.getBoundingClientRect(), c = getComputedStyle(box);
  const words = document.createRange(); words.selectNodeContents(e); const w = words.getBoundingClientRect();
  return r.left < b.left + parseFloat(c.paddingLeft) - 0.5 || r.right > b.right - parseFloat(c.paddingRight) + 0.5 || r.right > innerWidth || w.right > r.right + 0.5 || w.bottom > r.bottom + 1;
}).map((e) => e.textContent.slice(0, 60)))()`;
const openPage = (title) => evaluate(`[...document.querySelectorAll('main button')].find((b) => b.textContent.includes(${JSON.stringify(title)}))?.click()`);
for (const [w, h] of [[1024, 700], [1280, 800], [1440, 900]]) {
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }, s);
  for (const mode of ['dark', 'light']) {
    await scheme(mode);
    const size = `${w}x${h}, ${mode}`;
    await go(`${origin}/?window=cards#work`);
    await shot(`layout-card-top-${w}-${mode}`);
    const rows = await evaluate(`[...document.querySelectorAll('[data-row]')].map((r) => r.querySelector('.tag').textContent + ': ' + r.querySelector('.split-title').textContent)`);
    if (mode === 'dark') fail(`Decisions ${size}: an item of each kind is listed`, rows.length === 12, rows.join(' | '));
    for (const [i, row] of rows.entries()) {
      await evaluate(`document.querySelector('[data-row="${i}"]').click()`); await sleep(200);
      const wrong = await evaluate(PANE);
      fail(`Decisions ${size}, "${row}": whole in the pane's one scroll, its last button in reach`, wrong.length === 0, wrong.join('; '));
      if (i === 0) await shot(`layout-card-end-${w}-${mode}`);
      else if (w === 1280) { await evaluate(`document.querySelector('.split-detail').scrollTop = 0`); await shot(`layout-kind-${i}-${mode}`); }
    }
    const tags = await evaluate(TAGS);
    fail(`Decisions ${size}, an item of each kind: every tag is inside its box`, tags.length === 0, tags.join(' | '));
    // Two questions with one id, each in its own mission: each row opens its own, from its top, and only its row is the open one.
    const asked = [];
    for (const i of rows.flatMap((row, n) => (row === 'DECISION: decision: question' ? [n] : []))) {
      await evaluate(`document.querySelector('[data-row="${i}"]').click()`); await sleep(200);
      asked.push(await evaluate(`(() => { const p = document.querySelector('.split-detail'), at = p.scrollTop, on = [...document.querySelectorAll('.split-row.active')].map((r) => r.dataset.row).join(); p.scrollTop = p.scrollHeight; return { row: '${i}', on, at, of: (p.textContent.match(/in (m-[a-z]+)\\?/) ?? [])[1] }; })()`));
    }
    fail(`Decisions ${size}: two questions with one id open each its own, from the top`, asked.length === 2 && asked.every((a) => a.on === a.row && a.at === 0) && asked.map((a) => a.of).sort().join() === 'm-lamps,m-tides', JSON.stringify(asked));
    // The pane's scroll is one for every item: the next one opens at its top, never at the place of the last one's buttons. Measured
    // from one staged change to another: both are long and drawn at once, with no "Reading" between them that would empty the pane.
    await evaluate(`document.querySelector('[data-row="${rows.length - 1}"]').click()`); await sleep(200);
    const left = await evaluate(`(() => { const p = document.querySelector('.split-detail'); p.scrollTop = p.scrollHeight; return p.scrollTop; })()`);
    await evaluate(`window.dispatchEvent(new KeyboardEvent('keydown', { key: 'k' }))`); await sleep(200);
    const next = await evaluate(`({ top: document.querySelector('.split-detail').scrollTop, title: document.querySelector('.split-detail .detail-title').textContent, row: document.querySelector('.split-row.active').dataset.row })`);
    fail(`Decisions ${size}: an item opened by a key is shown from its top`, left > 0 && next.top === 0 && next.row === String(rows.length - 2), `scrolled ${left}, then ${JSON.stringify(next)}`);
    await evaluate(`[...document.querySelectorAll('.seg-btn')].find((b) => b.textContent.startsWith('Ratify')).click()`); await sleep(100);
    await evaluate(`document.querySelector('[data-row="setting"]').click()`); await sleep(200);
    const setting = await evaluate(PANE);
    fail(`Decisions ${size}, change a setting: whole in the pane's one scroll`, setting.length === 0, setting.join('; '));

    for (const [p, screen] of PANELS) { await go(`${origin}/?daemons=one#${screen}`); const t = await evaluate(TAGS); fail(`${screen} ${size}: every tag is inside its box`, t.length === 0, t.join(' | ')); }
    for (const title of ['Tides', 'Lighthouse lamps']) {
      await go(`${origin}/?daemons=one#encyclopedia`);
      await openPage(title); await sleep(400);
      fail(`Library page "${title}" ${size}: the side box is drawn with its tags`, (await evaluate(`document.querySelectorAll('.wiki-infobox .chip').length`)) >= 2);
      const t = await evaluate(TAGS);
      fail(`Library page "${title}" ${size}: every tag is inside its box`, t.length === 0, t.join(' | '));
      await shot(`layout-library-${title.split(' ')[0].toLowerCase()}-${w}-${mode}`);
    }
    await evaluate(`document.querySelectorAll('.wiki-infobox .chip').forEach((e) => { e.textContent = 'averylongwordwithnoplacetobreak'.repeat(3); })`);
    const long = await evaluate(TAGS);
    fail(`Library page ${size}: a long word in a tag stays inside its box`, long.length === 0, long.join(' | '));
  }
}
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);

// The switcher (spec 151 §14.6 and §17.1; AC-A6-4, AC-A6-7, AC-A6-16): the menu's size and lines beside the prototype's, over each sample
// list, at each window size, light and dark; then each way of closing it, with the real pointer and keys; then the strip that says what opens.
const SIZES = [[1024, 700], [1280, 800], [1440, 900]];
const MENU = `(() => {
  const m = document.querySelector('.switcher'); if (!m) return null;
  const box = (e) => { const r = e.getBoundingClientRect(); return { x: r.x, y: r.y, w: r.width, h: r.height, right: r.right, bottom: r.bottom }; };
  const c = getComputedStyle(m), menu = box(m), wrong = [];
  const lines = [...m.querySelectorAll('.ws-opt')].map((l) => {
    const r = box(l), s = getComputedStyle(l), name = l.querySelector('.ws-name');
    for (const e of l.querySelectorAll('.ws-under, .ws-status, .badge, .kbd-hint')) { const b = box(e); if (e.scrollWidth > e.clientWidth + 1 && getComputedStyle(e).overflowX !== 'visible' || b.right > r.right - 9 || b.x < r.x) wrong.push(name.textContent + ': "' + e.textContent + '" is not whole'); }
    return { name: name.textContent, short: name.scrollWidth > name.clientWidth + 1, h: r.h, w: r.w, current: l.getAttribute('aria-current') === 'true', seen: r.y >= menu.y - 1 && r.bottom <= menu.bottom + 1, type: [s.fontSize, s.paddingTop, s.paddingLeft, s.borderTopLeftRadius].join(' ') };
  });
  return { w: menu.w, h: menu.h, right: menu.right, x: menu.x, scrolls: m.scrollHeight > m.clientHeight + 1, sideways: m.scrollWidth > m.clientWidth + 1, box: [c.paddingTop, c.borderTopLeftRadius].join(' '), lines, wrong, controls: m.querySelectorAll('button, a, input, summary').length, last: m.querySelector('.ws-last')?.textContent ?? '', focus: document.activeElement?.querySelector?.('.ws-name')?.textContent ?? '' };
})()`;
const press = async (x, y) => { for (const type of ['mousePressed', 'mouseReleased']) await send('Input.dispatchMouseEvent', { type, x, y, button: 'left', clickCount: 1 }, s); await sleep(60); };
const key = async (k, code, vk, modifiers = 0) => { for (const type of ['rawKeyDown', 'keyUp']) await send('Input.dispatchKeyEvent', { type, key: k, code, windowsVirtualKeyCode: vk, modifiers }, s); await sleep(60); };
const middle = (sel) => evaluate(`(() => { const r = document.querySelector('${sel}').getBoundingClientRect(); return [r.x + r.width / 2, r.y + r.height / 2]; })()`);
const openMenu = async () => { await press(...await middle('header .where-btn')); await sleep(120); };
await send('Emulation.setUserAgentOverride', { userAgent: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)' }, s);
await go(proto);
await evaluate(`document.getElementById('ws-btn').click()`);
const protoMenu = await evaluate(`(() => { const m = [...document.querySelectorAll('.ws-menu')].find((e) => e.getBoundingClientRect().width > 0), l = m.querySelector('.ws-opt'), c = getComputedStyle(m), s = getComputedStyle(l); return { box: [c.paddingTop, c.borderTopLeftRadius].join(' '), type: [s.fontSize, s.paddingTop, s.paddingLeft, s.borderTopLeftRadius].join(' '), h: l.getBoundingClientRect().height, w: m.getBoundingClientRect().width }; })()`);
await shot('switcher-prototype-dark');
await evaluate(`document.getElementById('toggle-theme').click(); if (![...document.querySelectorAll('.ws-menu')].some((e) => e.getBoundingClientRect().width > 0)) document.getElementById('ws-btn').click()`);
await shot('switcher-prototype-light');
for (const [w, h] of SIZES) {
  await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }, s);
  for (const mode of ['dark', 'light']) {
    await scheme(mode);
    for (const which of ['1', '3', '40', 'odd', '300']) {
      await go(`${origin}/?projects=${which}#activity`);
      await openMenu();
      const m = await evaluate(MENU), at = `switcher, ${which === 'odd' ? 'the odd list' : `${which} project${which === '1' ? '' : 's'}`}, ${w}x${h}, ${mode}`;
      await shot(`switcher-${which}-${w}-${mode}`);
      if (!m) { fail(`${at}: the menu opens`, false); continue; }
      const bad = [];
      if (m.w < 249.5 || m.w > 360.5) bad.push(`${m.w} px wide`);
      if (m.sideways) bad.push('it scrolls sideways');
      if (m.x < 0 || m.right > w) bad.push('it is outside the window');
      if (m.h > h * 0.7 + 1) bad.push(`${m.h} px high`);
      if (m.scrolls !== (Number(which) >= 40)) bad.push(m.scrolls ? 'it scrolls' : 'it does not scroll');
      if (m.lines.some((l) => Math.abs(l.h - m.lines[0].h) > 0.6 || l.h > 34)) bad.push(`lines ${[...new Set(m.lines.map((l) => l.h))].join(', ')} px high`);
      if (m.lines.some((l) => l.type !== protoMenu.type) || m.box !== protoMenu.box) bad.push(`${m.box} | ${m.lines[0].type}, prototype ${protoMenu.box} | ${protoMenu.type}`);
      if (m.lines.some((l) => l.short && m.w < 359.5)) bad.push('a name is shortened with room left');
      if (m.controls !== m.lines.length) bad.push(`${m.controls} controls for ${m.lines.length} lines`);
      const now = m.lines.filter((l) => l.current);
      if (now.length !== 1 || !now[0].seen || m.focus !== now[0].name) bad.push(`the current project: ${JSON.stringify(now)}, focus ${m.focus}`);
      if (m.last !== (which === '300' ? '100 more not shown' : '')) bad.push(`the last line says "${m.last}"`);
      bad.push(...m.wrong);
      fail(`${at}: 250 to 360 px, one line each, all but the name whole, only lines, the current one in view (151 AC-A6-16)`, bad.length === 0, bad.join('; '));
    }
  }
}
await scheme('dark');
await send('Emulation.setDeviceMetricsOverride', { width: 1024, height: 700, deviceScaleFactor: 1, mobile: false }, s);
// What gives way in a full line: the name alone while it has room to give, then the folder text too, at its end; never the number, the
// status word or the shortcut (spec 151 §18.3 item 1). Text is measured, not its box: an ellipsis may hide a part of a pixel.
for (const [what, name, under, whole, least] of [
  ['a long name and a folder that fits', 'tide-tables-of-every-harbour-on-the-northern-coast', 'clients/harbour', true, false],
  ['a long name and a folder too long for the line', 'tide-tables-of-every-harbour', 'clients/of-the-northern-coast/with-corrections/for-every-harbour-and-year', false, true],
  ['a short name and a folder that fits', 'harbours', 'clients/north', true, false],
]) {
  await go(`${origin}/?projects=odd#activity`);
  await openMenu();
  const g = await evaluate(`(() => {
    const l = [...document.querySelectorAll('.switcher .ws-opt')].find((b) => b.querySelector('.ws-under') && b.querySelector('.badge'));
    l.querySelector('.ws-name').textContent = ${JSON.stringify(name)}; l.querySelector('.ws-under').textContent = '(' + ${JSON.stringify(under)} + ')';
    const st = document.createElement('span'); st.className = 'ws-status'; st.textContent = 'stopped'; l.querySelector('.badge').after(st);
    const text = (e) => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect().width; };
    const of = (q) => { const e = l.querySelector(q); return { cut: text(e) > e.getBoundingClientRect().width + 0.02 || e.scrollWidth > e.clientWidth, w: e.getBoundingClientRect().width }; };
    const n = l.querySelector('.ws-name'), u = l.querySelector('.ws-under');
    return { name: of('.ws-name'), under: of('.ws-under'), rest: ['.badge', '.ws-status', '.kbd-hint'].map((q) => l.querySelector(q) && of(q).cut), least: parseFloat(getComputedStyle(n).minWidth), end: getComputedStyle(u).textOverflow, high: l.getBoundingClientRect().height, sideways: l.scrollWidth > l.clientWidth };
  })()`);
  await shot(`switcher-line-${what.split(' ').join('-')}`);
  const atLeast = g.name.w <= g.least + 0.5;
  fail(`switcher, ${what}: the name gives way first, the folder text only after it, and the rest is whole (151 §18.3 item 1)`, g.under.cut === !whole && atLeast === least && g.name.cut === name.length > 20 && !g.rest.some((c) => c === true) && g.end === 'ellipsis' && !g.sideways && g.high <= 34, JSON.stringify(g));
}
// The current project far down the list: it opens in view.
await go(`${origin}/?projects=40#activity`);
await openMenu();
await evaluate(`document.querySelectorAll('.switcher .ws-opt')[30].click()`); await sleep(300); await openMenu();
{ const now = (await evaluate(MENU))?.lines.find((l) => l.current); fail('switcher: opened again it shows the current project, the 31st of 40 (151 §17.1 item 3)', now?.seen === true && now.name === 'project-031', JSON.stringify(now)); }
await key('Escape', 'Escape', 27);
// Each way of closing it, and where the focus is after.
const open = () => evaluate(`!!document.querySelector('.switcher')`);
const onButton = () => evaluate(`document.activeElement === document.querySelector('header .where-btn')`);
await go(`${origin}/?projects=odd&slow=900#activity`);
for (const [how, act, focus] of [
  ['Escape', () => key('Escape', 'Escape', 27), true], ['a press outside', () => press(400, 500), false], ['the title button', async () => press(...await middle('header .where-btn')), false],
]) { await openMenu(); const was = await open(); await act(); fail(`switcher: ${how} closes it (151 §17.1 item 4)`, was && !(await open()) && (!focus || await onButton())); }
await openMenu(); await key('ArrowDown', 'ArrowDown', 40); await key('ArrowDown', 'ArrowDown', 40);
fail('switcher: the arrows move between its lines (151 AC-A6-7)', (await evaluate(MENU))?.focus === 'held-project');
await key('Escape', 'Escape', 27);
/** The strip: its words, where it is, and whether anything is drawn over it, sampled along its middle. */
const STRIP = `(() => { const e = document.querySelector('.open-strip'); if (!e) return null; const r = e.getBoundingClientRect(), bar = document.querySelector('header').getBoundingClientRect(); const pts = [0.02, 0.25, 0.5, 0.75, 0.98].map((f) => document.elementFromPoint(r.x + r.width * f, r.y + r.height / 2)); return { text: e.textContent, under: Math.abs(r.y - bar.bottom) < 1.5, clear: pts.every((p) => e.contains(p)), inPage: !!e.closest('main') }; })()`;
for (const [how, act, name] of [
  ['a pick', async () => { await openMenu(); await evaluate(`[...document.querySelectorAll('.switcher .ws-opt')].find((b) => b.querySelector('.ws-name').textContent === 'site').click()`); }, 'site (clients)'],
  ['its shortcut', () => key('5', 'Digit5', 53, 4), 'notes'],
]) {
  await act(); await sleep(120);
  const strip = await evaluate(STRIP);
  fail(`switcher: ${how} closes it at once, and the strip under the bar names the project (151 AC-A6-16)`, !(await open()) && strip?.text === `Opening ${name}…` && strip.under && strip.clear && await evaluate(`document.querySelector('.where-name').textContent`) === name, JSON.stringify(strip));
  if (how === 'a pick') {
    fail('while a project opens nothing of the last one is drawn: its page, its counts, its dots (151 §14.6 item 2)', await evaluate(`document.querySelector('.where-btn .live-dot').className === 'live-dot wait' && [...document.querySelectorAll('.body main, .menu .menu-badge, .menu .nav-live')].every((e) => getComputedStyle(e).visibility === 'hidden')`));
    await shot('switcher-opening');
    await openMenu(); fail('switcher: the open menu does not cover the strip', (await evaluate(STRIP))?.clear === true); await shot('switcher-opening-menu');
    await key('Escape', 'Escape', 27); await press(...await middle('header .conn-btn')); fail('switcher: the open connection popover does not cover the strip', (await evaluate(STRIP))?.clear === true); await key('Escape', 'Escape', 27);
  }
  await sleep(1200);
}
// One that cannot be opened: why, in the strip, with the focus on Try again; and the start screen, with the strip in the page.
for (const [w, h] of SIZES) for (const mode of ['dark', 'light']) {
  await scheme(mode); await send('Emulation.setDeviceMetricsOverride', { width: w, height: h, deviceScaleFactor: 1, mobile: false }, s);
  await go(`${origin}/?projects=odd#activity`);
  await openMenu(); await evaluate(`[...document.querySelectorAll('.switcher .ws-opt')].find((b) => b.querySelector('.ws-name').textContent === 'moved-away').click()`); await sleep(200);
  await shot(`strip-failed-${w}-${mode}`);
  const strip = await evaluate(STRIP);
  fail(`strip, ${w}x${h}, ${mode}: why it could not open, the focus on Try again, the window back at its project (151 §14.6 item 2)`, /^moved-away couldn't be opened\. Its folder was not found/.test(strip?.text ?? '') && strip.clear && await evaluate(`document.activeElement.textContent === 'Try again' && document.querySelector('.where-name').textContent === 'atlas' && !document.querySelector('.body[inert]')`), JSON.stringify(strip));
  await go(`${origin}/?projects=odd&start=1#activity`);
  await shot(`start-${w}-${mode}`);
  await evaluate(`[...document.querySelectorAll('main .ws-opt')].find((b) => b.querySelector('.ws-name').textContent === 'held-project').click()`); await sleep(200);
  await shot(`start-failed-${w}-${mode}`);
  const st = await evaluate(STRIP);
  fail(`start screen, ${w}x${h}, ${mode}: the same lines in the page, and the strip in it (151 §14.6 item 7, §17.1 item 5)`, st?.inPage === true && await evaluate(`document.querySelectorAll('main .ws-opt').length === 10 && document.documentElement.scrollWidth <= innerWidth`), JSON.stringify(st));
}
await go(`${origin}/?projects=none#activity`); await shot('start-none');
await scheme('dark');
await send('Emulation.setUserAgentOverride', { userAgent: '' }, s);
await send('Emulation.setDeviceMetricsOverride', { width: W, height: H, deviceScaleFactor: 1, mobile: false }, s);

// Each screen's headings against v2, one result per screen.
const summary = [];
for (const [p, screen] of PANELS) {
  const want = protoHeads.get(p), got = appHeads.get(p);
  if (dump) say(`dump ${p}: v2 ${JSON.stringify({ ...want, text: undefined })}\n  app ${JSON.stringify({ ...got, text: undefined })}`);
  const diff = differences(p, want, got);
  const name = `${screen}: headings match prototype v2 (151 §1, 138b-A8 §19.2)`;
  if (!diff.length) { check('FAIL', name, true); summary.push([p, 'headings match', '']); }
  else if (HEADS_PENDING[p]) { check(`pending ${HEADS_PENDING[p]}`, name, false, diff.join('; ')); summary.push([p, `pending ${HEADS_PENDING[p]}`, diff.join('; ')]); }
  else { check('FAIL', name, false, diff.join('; ')); summary.push([p, 'FAILED', diff.join('; ')]); }
}

const outside = [...asked].filter((u) => !u.startsWith(`${origin}/`) && !/^(data|blob|file|about):/.test(u));
fail('nothing is asked for from outside the app (151 AC-A6-12)', asked.size > 0 && outside.length === 0, outside.join(', '));
const fails = results.filter((r) => r.level === 'FAIL');
const pend = results.filter((r) => r.level.startsWith('pending'));
for (const r of [...fails, ...pend]) say(`${r.level}: ${r.name}${r.detail ? ` (${r.detail})` : ''}`);
say('headings against prototype v2, per screen:');
for (const [p, state, what] of summary) say(`  ${p.padEnd(10)} ${state}${what ? `: ${what}` : ''}`);
say(`${results.length} checks: ${results.length - fails.length - pend.length} ok, ${pend.length} pending, ${fails.length} failed${strict ? ' (strict: pending fails)' : ''}`);
say(`screenshots in ${out}`);
say('these checks do not say that a screen is done: only the ledger does (specs/assets/151-app-control-evolution/conformance.md, spec 151 §14.4)');
stop(fails.length || (strict && pend.length) ? 1 : 0);
