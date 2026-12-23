// The browser check of Chat in use: faults the operator met in 0.7.5 that no test without a layout engine can see. It builds
// `test/browser/chat.html` (the app's own Chat and styles over a bridge that answers as a daemon would), opens it in headless Chrome
// with the pointer resting on the thread, and checks that the thread shows its newest message, that nothing covers it when no restart
// waits, that the restart banner shows all of its text when one does, and that no row moves when the banner comes or goes.
// Run from app/: `npm run check-chat` (`-- --out <dir>` keeps pictures). Needs Chrome or Chromium (`CHROME=<path>`); fails without.
import { spawn } from 'node:child_process';
import { existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import http from 'node:http';
import { tmpdir } from 'node:os';
import { extname, join, normalize } from 'node:path';
import { fileURLToPath } from 'node:url';
import { build } from 'vite';

const app = fileURLToPath(new URL('..', import.meta.url));
const say = (s) => console.log(`chat-check: ${s}`);
const at = process.argv.indexOf('--out');
const pictures = at > 0 ? process.argv[at + 1] : null;
if (pictures) mkdirSync(pictures, { recursive: true });
const chrome = [process.env.CHROME, '/Applications/Google Chrome.app/Contents/MacOS/Google Chrome', '/Applications/Chromium.app/Contents/MacOS/Chromium', '/usr/bin/google-chrome', '/usr/bin/chromium', '/usr/bin/chromium-browser'].find((p) => p && existsSync(p));
if (!chrome) { say('no Chrome or Chromium found (set CHROME); this check cannot run'); process.exit(1); }

const out = mkdtempSync(join(tmpdir(), 'dchat-out-'));
const profile = mkdtempSync(join(tmpdir(), 'dchat-profile-'));
await build({ configFile: false, root: join(app, 'test/browser'), base: './', logLevel: 'error', build: { outDir: out, emptyOutDir: true, target: 'es2022', rollupOptions: { input: join(app, 'test/browser/chat.html') } } });
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css' };
const server = http.createServer((req, res) => {
  const file = normalize(join(out, decodeURIComponent(new URL(req.url, 'http://x').pathname)));
  if (!file.startsWith(out) || file.endsWith('/') || !existsSync(file)) { res.writeHead(404).end(); return; }
  res.writeHead(200, { 'content-type': types[extname(file)] ?? 'application/octet-stream' }).end(readFileSync(file));
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
const browser = spawn(chrome, ['--headless=new', '--no-first-run', '--no-default-browser-check', '--disable-gpu', '--disable-extensions', `--user-data-dir=${profile}`, '--remote-debugging-port=0', 'about:blank'], { stdio: 'ignore' });
const sleep = (ms) => new Promise((r) => setTimeout(r, ms));
const problems = [];
let checks = 0;
const check = (name, ok, detail) => { checks += 1; if (!ok) problems.push(`${name} (${JSON.stringify(detail)})`); };
try {
  let port = null;
  for (let i = 0; i < 300 && !port; i++) { const f = join(profile, 'DevToolsActivePort'); if (existsSync(f) && readFileSync(f, 'utf8').includes('\n')) port = readFileSync(f, 'utf8').split('\n'); else await sleep(100); }
  if (!port) throw new Error('Chrome did not open a debugging port');
  const ws = new WebSocket(`ws://127.0.0.1:${port[0]}${port[1]}`);
  await new Promise((r, j) => { ws.onopen = r; ws.onerror = j; });
  let id = 0;
  const waiting = new Map();
  ws.onmessage = (m) => { const g = JSON.parse(m.data); const w = waiting.get(g.id); if (!w) return; waiting.delete(g.id); if (g.error) w[1](new Error(JSON.stringify(g.error))); else w[0](g.result); };
  const send = (method, params = {}, sessionId) => new Promise((ok, no) => { waiting.set(++id, [ok, no]); ws.send(JSON.stringify({ id, method, params, sessionId })); });
  const { targetId } = await send('Target.createTarget', { url: 'about:blank' });
  const { sessionId: s } = await send('Target.attachToTarget', { targetId, flatten: true });
  await send('Emulation.setDeviceMetricsOverride', { width: 1100, height: 760, deviceScaleFactor: 1, mobile: false }, s);
  const evaluate = async (expression) => { const r = await send('Runtime.evaluate', { expression, returnByValue: true, awaitPromise: true }, s); if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description ?? r.exceptionDetails.text); return r.result.value; };
  const shot = async (name) => { if (pictures) writeFileSync(join(pictures, `${name}.png`), Buffer.from((await send('Page.captureScreenshot', { format: 'png' }, s)).data, 'base64')); };
  // Where things are drawn: how far the thread is from its end, the space the banner keeps, and where the row in the middle sits.
  const LOOK = `(() => { const b = document.querySelector('.chat-stream'), slot = document.querySelector('[data-slot="restart-banner"]'); const rows = [...b.querySelectorAll('article')]; const r = b.getBoundingClientRect();
    const seen = rows.filter((e) => { const q = e.getBoundingClientRect(); return q.top >= r.top && q.bottom <= r.bottom; }); window.__row ??= null;
    return { left: Math.round(b.scrollHeight - b.clientHeight - b.scrollTop), over: b.scrollHeight - b.clientHeight, slot: Math.round(slot.getBoundingClientRect().height), last: rows.at(-1).getBoundingClientRect().bottom <= r.bottom + 1, mark: window.__row ? Math.round(window.__row.getBoundingClientRect().top) : null }; })()`;
  const MARK = `(() => { const b = document.querySelector('.chat-stream').getBoundingClientRect(); window.__row = [...document.querySelectorAll('.chat-stream article')].findLast((e) => { const q = e.getBoundingClientRect(); return q.top > b.top + 260 && q.bottom < b.bottom; }); return !!window.__row; })()`;
  await send('Page.navigate', { url: `http://127.0.0.1:${server.address().port}/chat.html` }, s);
  for (let i = 0; i < 100 && !(await evaluate('window.__ready === true')); i++) await sleep(100);
  await send('Input.dispatchMouseEvent', { type: 'mouseMoved', x: 500, y: 500 }, s);
  await sleep(150);
  let v = await evaluate(LOOK);
  check('it opens at the newest message', v.over > 200 && v.left <= 1 && v.last, v);
  await evaluate('window.t.release()'); await sleep(200);
  v = await evaluate(LOOK);
  check('with no restart waiting, nothing covers Chat though the pointer rests on it', v.slot === 0 && v.left <= 1, v);
  await shot('chat-nothing-waits');
  await evaluate('window.t.say()'); await sleep(200);
  v = await evaluate(LOOK);
  check('a new message is followed', v.left <= 1 && v.last, v);
  // A restart: the banner comes, whole, and no row in view moves.
  await evaluate(MARK); const before = (await evaluate(LOOK)).mark;
  await evaluate('window.t.restart(3)'); await sleep(250);
  v = await evaluate(LOOK);
  check('the banner opens for a restart', v.slot > 0, v);
  check('no row moves when the banner opens', before !== null && Math.abs(v.mark - before) <= 1, { before, after: v.mark });
  const cut = await evaluate(`(() => { const card = document.querySelector('[data-slot="restart-banner"] section'), slot = card.parentElement.getBoundingClientRect(); const c = card.getBoundingClientRect(); return [...card.children].filter((e) => !e.classList.contains('sr-only')).map((e) => ({ area: e.dataset.area ?? e.tagName, below: Math.round(e.getBoundingClientRect().bottom - Math.min(c.bottom, slot.bottom)) })).filter((e) => e.below > 0); })()`);
  check('every part of the banner is inside its box', cut.length === 0, cut);
  await shot('chat-banner');
  await evaluate('window.t.restart(0)'); await sleep(250);
  v = await evaluate(LOOK);
  check('the banner gives its space back when nothing waits', v.slot === 0, v);
  check('no row moves when the banner goes', Math.abs(v.mark - before) <= 1, { before, after: v.mark });
  // Someone reading further up stays where they are.
  await evaluate(`document.querySelector('.chat-stream').scrollTop -= 400`); await sleep(150);
  await evaluate(MARK); const read = (await evaluate(LOOK)).mark;
  await evaluate('window.t.restart(2)'); await sleep(250);
  v = await evaluate(LOOK);
  check('a reader further up is not moved by a banner', read !== null && v.slot > 0 && Math.abs(v.mark - read) <= 1, { read, after: v.mark, slot: v.slot });
  ws.close();
} catch (e) { problems.push(`the check did not finish: ${e.message}`); } finally {
  const gone = new Promise((r) => (browser.exitCode !== null ? r() : browser.once('exit', r)));
  browser.kill(); await gone; server.close();
  rmSync(out, { recursive: true, force: true });
  rmSync(profile, { recursive: true, force: true, maxRetries: 5, retryDelay: 200 });
}
if (problems.length) { console.error(problems.map((p) => `chat-check: FAIL ${p}`).join('\n')); process.exit(1); }
say(`ok: ${checks} checks`);
