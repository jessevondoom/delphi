// Spec 138a-A1 (§12.2 items 3 and 5, §12.3 item 3, §12.5): the title bar is the window's one drag region. Its buttons, their icons
// and their labels still click; a double click on it sends nothing. The framework's own drag script (`drag.js` of the Tauri version
// in `src-tauri/Cargo.lock`, kept beside this test and compared with the one in the Cargo registry when that is on this machine) is
// run against the title bar the App draws, with a stub `invoke` that records each call.
import assert from 'node:assert/strict';
import { existsSync, readdirSync, readFileSync, statSync } from 'node:fs';
import { homedir } from 'node:os';
import { join } from 'node:path';
import { test } from 'node:test';
import { runInNewContext } from 'node:vm';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../src/App.tsx';
import { fixtureProjects } from '../src/bridge.ts';
import { SwitcherPanel } from '../src/screens/Projects.tsx';
import { isMac, stopDoubleClick } from '../src/titlebar.ts';
import { parseXml } from './mini-dom.ts';

const SRC = new URL('../src/', import.meta.url);
const TAURI = /\nname = "tauri"\nversion = "([^"]+)"/.exec(readFileSync(new URL('../src-tauri/Cargo.lock', import.meta.url), 'utf8'))?.[1];
const VENDORED = new URL(`./vendor/tauri-${TAURI}-drag.js`, import.meta.url);

/** Every file under `dir`, with its path relative to `app/src`. */
const files = (dir: string, rel = ''): { name: string; text: string }[] =>
  readdirSync(dir).flatMap((n) => {
    const p = join(dir, n);
    return statSync(p).isDirectory() ? files(p, `${rel}${n}/`) : [{ name: `${rel}${n}`, text: readFileSync(p, 'utf8') }];
  });

test('spec 138a-A1 only the title bar is a drag region', () => {
  const hits: string[] = [];
  // The page the window loads, too (red-team read of #1128, P2-2).
  const page = { name: '../index.html', text: readFileSync(new URL('../index.html', import.meta.url), 'utf8') };
  for (const { name, text } of [...files(SRC.pathname), page]) {
    const lines = text.split('\n');
    lines.forEach((line) => { if (/data-tauri-drag-region|tauriDragRegion|start_dragging/i.test(line)) hits.push(`${name}:${line.trim()}`); });
  }
  assert.equal(hits.length, 1, hits.join('\n'));
  assert.match(hits[0]!, /^App\.tsx:<header className=\{MAC \? 'titlebar mac' : 'titlebar'\} data-tauri-drag-region="deep" onMouseDown=\{stopDoubleClick\} onMouseUp=\{stopDoubleClick\}>$/);
  // Drawn: the attribute is on the header alone.
  const html = renderToStaticMarkup(createElement(App));
  assert.equal([...html.matchAll(/data-tauri-drag-region/gi)].length, 1, 'one drag region in the drawn window');
  assert.match(html, /<header class="titlebar" data-tauri-drag-region="deep">/);
  // The switcher's menu is drawn after the bar, never inside it (red-team read of #1128, P1).
  const app = readFileSync(new URL('App.tsx', SRC), 'utf8');
  assert.equal([...app.matchAll(/<SwitcherPanel\b/g)].length, 1);
  assert.ok(app.indexOf('<SwitcherPanel') > app.indexOf('</header>'), 'the switcher is a sibling of the title bar');
  const menu = readFileSync(new URL('screens/Projects.tsx', SRC), 'utf8');
  assert.equal([...`${app}${menu}`.matchAll(/className="switcher"/g)].length, 1);
  assert.ok(menu.indexOf('className="switcher"') > menu.indexOf('export function SwitcherPanel('), 'only SwitcherPanel draws the menu');
});

test('spec 138a-A1 the traffic lights get room on macOS only, read from the user agent', () => {
  assert.equal(isMac('Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/605.1.15 (KHTML, like Gecko)'), true);
  for (const ua of ['Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36', 'Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 Edg/120', 'Mozilla/5.0 (iPad; CPU OS 17_0 like Mac OS X)', 'Node.js/24', '']) {
    assert.equal(isMac(ua), false, ua);
  }
  const css = readFileSync(new URL('theme.css', SRC), 'utf8');
  assert.match(css, /\n\.titlebar\.mac \{ padding-left: 84px; \}/);
});

test('spec 138a-A1 the vendored drag script is the framework\'s own', (t) => {
  assert.ok(TAURI, 'the Tauri version is in Cargo.lock');
  assert.ok(existsSync(VENDORED), `test/vendor/tauri-${TAURI}-drag.js: copy it from the tauri ${TAURI} crate (src/window/scripts/drag.js)`);
  const registry = join(process.env.CARGO_HOME ?? join(homedir(), '.cargo'), 'registry', 'src');
  const found = existsSync(registry)
    ? readdirSync(registry).map((d) => join(registry, d, `tauri-${TAURI}`, 'src', 'window', 'scripts', 'drag.js')).find((p) => existsSync(p))
    : undefined;
  // CI's app job runs these tests before it builds the bridge, and its cache keeps the registry's archives, not their unpacked source:
  // there the comparison is the bridge's own test (`answer.rs`, `spec_138a_a1_the_vendored_drag_script_is_the_locked_tauri_crates_own`),
  // which runs after the crate is unpacked and fails on CI when it is not found.
  if (!found) { t.skip(`tauri ${TAURI} is not unpacked in this machine's Cargo registry; the bridge's test compares it`); return; }
  assert.equal(readFileSync(VENDORED, 'utf8'), readFileSync(found, 'utf8'), `${found} differs from the vendored copy`);
});

// ── A small DOM the drag script can walk: elements with attributes, a parent, listeners; HTML and SVG kept apart. ───────────────

type Listener = (e: FakeEvent) => void;
class Target {
  parent: Target | null = null;
  readonly listeners = new Map<string, Listener[]>();
  addEventListener(type: string, f: Listener): void { this.listeners.set(type, [...(this.listeners.get(type) ?? []), f]); }
}
class El extends Target {
  readonly children: El[] = [];
  constructor(readonly tagName: string, readonly attrs: Map<string, string>) { super(); }
  getAttribute(n: string): string | null { return this.attrs.has(n) ? this.attrs.get(n)! : null; }
  hasAttribute(n: string): boolean { return this.attrs.has(n); }
  get className(): string { return this.attrs.get('class') ?? ''; }
}
class HTMLEl extends El {}
class SvgEl extends El {}

type Mini = { tagName: string; attrs: { name: string; value: string }[]; children: Mini[] };
const build = (m: Mini, svg: boolean, parent: Target): El => {
  const inSvg = svg || m.tagName === 'svg';
  const el = inSvg ? new SvgEl(m.tagName, new Map(m.attrs.map((a) => [a.name, a.value]))) : new HTMLEl(m.tagName.toUpperCase(), new Map(m.attrs.map((a) => [a.name, a.value])));
  el.parent = parent;
  for (const c of m.children) el.children.push(build(c, inSvg, el));
  return el;
};
const all = (el: El): El[] => [el, ...el.children.flatMap(all)];

type FakeEvent = {
  type: string; button: number; detail: number; clientX: number; clientY: number;
  composedPath(): Target[]; preventDefault(): void; stopPropagation(): void; stopImmediatePropagation(): void;
};

/** The App's title bar in the small DOM, the drag script loaded on its document for `os`, and the calls it makes. */
function window_(os: 'macos' | 'linux' | 'windows', { stop = true, panel = '' } = {}) {
  const html = renderToStaticMarkup(createElement(App));
  const header = /<header[\s\S]*?<\/header>/.exec(html)?.[0];
  assert.ok(header, 'the App draws a title bar');
  const win = new Target();
  const doc = new Target();
  doc.parent = win;
  // The window's root holds the bar and, when open, the switcher's menu after it, as App draws them.
  const root = build((parseXml(`<div class="app">${header}${panel}</div>`) as unknown as { documentElement: Mini }).documentElement, false, doc);
  const bar = root.children[0]!;
  // The App's own handlers on the bar: React runs `onMouseDown`/`onMouseUp` between the bar and the document, as here.
  if (stop) for (const type of ['mousedown', 'mouseup']) bar.addEventListener(type, (e) => stopDoubleClick(e));
  const calls: string[] = [];
  const script = readFileSync(VENDORED, 'utf8').replace('__TEMPLATE_os_name__', JSON.stringify(os));
  runInNewContext(script, { document: doc, window: { __TAURI_INTERNALS__: { invoke: (cmd: string) => { calls.push(cmd); return Promise.resolve(); } } }, HTMLElement: HTMLEl });
  const fire = (target: El, type: string, detail: number) => {
    const path: Target[] = [];
    for (let n: Target | null = target; n; n = n.parent) path.push(n);
    let stopped = false;
    const e: FakeEvent = {
      type, button: 0, detail, clientX: 10, clientY: 10, composedPath: () => path,
      preventDefault: () => {}, stopPropagation: () => { stopped = true; }, stopImmediatePropagation: () => { stopped = true; },
    };
    for (const n of path) {
      for (const f of n.listeners.get(type) ?? []) f(e);
      if (stopped) break;
    }
  };
  const click = (target: El, detail = 1) => { fire(target, 'mousedown', detail); fire(target, 'mouseup', detail); };
  return { root, bar, calls, click };
}

test('spec 138a-A1 a click on a title-bar button, its svg or its span starts no drag', () => {
  for (const os of ['macos', 'linux', 'windows'] as const) {
    const { bar, calls, click } = window_(os);
    const buttons = all(bar).filter((e) => e.tagName === 'BUTTON');
    assert.ok(buttons.length >= 2, `${os}: the sidebar toggle and the workspace switcher are drawn`);
    const inside = buttons.flatMap((b) => all(b));
    assert.ok(inside.some((e) => e instanceof SvgEl && e.tagName === 'svg'), 'an icon inside a button');
    assert.ok(inside.some((e) => e instanceof SvgEl && e.tagName !== 'svg'), 'a shape inside an icon');
    assert.ok(inside.some((e) => e.tagName === 'SPAN'), 'a label inside a button');
    for (const target of inside) click(target);
    assert.deepEqual(calls, [], `${os}: a click inside a button starts no drag`);
    // The bar itself, and what it holds that is not a control, does drag: the test above is not passing for want of a drag region.
    click(bar);
    // The lockup (spec 151 §14.5): the image, a circle and the word each move the window.
    const logo = all(all(bar).find((e) => e.className === 'brand')!).filter((e) => e instanceof SvgEl);
    assert.deepEqual(logo.map((e) => e.tagName), ['svg', 'g', 'circle', 'circle', 'circle', 'text']);
    for (const e of logo) click(e);
    assert.deepEqual(calls, Array(7).fill('plugin:window|start_dragging'), os);
  }
});

test('spec 138a-A1 a double click on the title bar sends no toggle_maximize', () => {
  for (const os of ['macos', 'linux', 'windows'] as const) {
    const { bar, calls, click } = window_(os);
    const word = all(bar).find((e) => e.tagName === 'text')!;
    for (const target of [bar, word]) { click(target, 1); click(target, 2); }
    assert.ok(!calls.some((c) => c.includes('maximize')), `${os}: ${calls.join(', ')}`);
    assert.deepEqual(calls, ['plugin:window|start_dragging', 'plugin:window|start_dragging'], `${os}: the first click of each still drags`);
    // Without the bar's stop, the framework's script would send it: the stop is what keeps it out.
    const bare = window_(os, { stop: false });
    bare.click(bare.bar, 2);
    assert.ok(bare.calls.includes('plugin:window|internal_toggle_maximize'), `${os}: ${bare.calls.join(', ')}`);
  }
});

test('spec 138a-A1 with the switcher open, a press on its padding, scrollbar, rows, text or last line starts no drag', () => {
  const list = { lines: fixtureProjects('odd'), more: 4, last: null, held: false, current: null };
  const panel = renderToStaticMarkup(createElement(SwitcherPanel, { anchor: { current: null }, strip: '', list, open: list.lines[0]!.key, connected: true, mac: true, onPick: () => {}, onClose: () => {} }));
  for (const os of ['macos', 'linux', 'windows'] as const) {
    const { root, calls, click } = window_(os, { panel });
    const menu = root.children[1]!;
    assert.equal(menu.className, 'switcher');
    const inside = all(menu);
    assert.ok(inside.length > 10, 'the menu and its lines');
    assert.ok(inside.some((e) => e.getAttribute('role') === 'status'), 'the last line');
    // The menu itself stands for its padding and its scrollbar: a press there targets the menu.
    for (const target of inside) { click(target); click(target, 2); }
    assert.deepEqual(calls, [], `${os}: nothing in the menu moves the window`);
  }
});
