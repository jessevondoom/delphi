import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { test } from 'node:test';
import { renderToStaticMarkup } from 'react-dom/server';
import { App } from '../src/App.tsx';
import { FOOTER_ITEM, HISTORY_AREA, Lockup, NAV_GROUPS, NavButton, navKeyOf } from '../src/components/Chrome.tsx';
import { Crumbs, Narrow, PageHead } from '../src/components/Page.tsx';
import { parseXml } from './mini-dom.ts';

const css = readFileSync(new URL('../src/theme.css', import.meta.url), 'utf8');
/** The declarations of the first rule whose selector is exactly `sel`. */
const rule = (sel: string): string => {
  const at = css.indexOf(`\n${sel} {`);
  assert.ok(at >= 0, `no rule ${sel}`);
  return css.slice(css.indexOf('{', at) + 1, css.indexOf('}', at));
};

test('specs/151 AC-1 as amended by 138b-A8 §19.3 item 1: the sidebar holds 3 groups and the Settings footer', () => {
  assert.deepEqual(
    NAV_GROUPS.map((g) => ({ id: g.id, title: g.title, labels: g.items.map((i) => i.label) })),
    [
      { id: 'now', title: 'NOW', labels: ['Chat', 'Decisions', 'Councils'] },
      { id: 'knowledge', title: 'KNOWLEDGE', labels: ['Library', 'Work Output'] },
      { id: 'archive', title: 'ARCHIVE & TEAM', labels: ['History', 'Agents & Skills'] },
    ],
  );
  // Spec 138b-A8 §19.3 item 1: Missions and Handoffs left the sidebar; History reaches them, and is the current item on each.
  assert.deepEqual(HISTORY_AREA.map((a) => a.key), ['history', 'missions', 'handoffs']);
  assert.deepEqual(['history', 'missions', 'handoffs', 'activity', 'encyclopedia'].map((k) => navKeyOf(k as never)), ['history', 'history', 'history', 'activity', 'encyclopedia']);
  // Each item now carries the prototype's icon; the key and label are unchanged.
  assert.deepEqual({ key: FOOTER_ITEM.key, label: FOOTER_ITEM.label }, { key: 'settings', label: 'Settings' });
});

test('specs/151 AC-1: every sidebar item draws a 15px stroke icon, muted until current, and no per-Council list', () => {
  for (const it of [...NAV_GROUPS.flatMap((g) => g.items), FOOTER_ITEM]) {
    const html = renderToStaticMarkup(<NavButton item={it} current={false} onOpen={() => {}} />);
    assert.match(html, /<svg class="nav-icon" viewBox="0 0 16 16"[^>]*aria-hidden="true">/, it.label);
  }
  const on = renderToStaticMarkup(<NavButton item={FOOTER_ITEM} current count={3} onOpen={() => {}} />);
  assert.match(on, /aria-current="page"/);
  assert.match(on, /class="menu-badge">3</);
  assert.match(rule('.menu'), /width: 204px; flex: 0 0 204px/);
  assert.match(rule('.menu-item'), /height: 32px/);
  assert.match(rule('.menu-item'), /color: var\(--muted\)/);
  assert.ok(!/font-weight/.test(rule(".menu-item[aria-current='page']")), 'the current item is not bold');
  assert.match(rule('.menu-badge, .badge'), /background: var\(--badge-bg\)/);
  assert.ok(!/flex-wrap: wrap/.test(rule('.body')), 'the page never wraps under the sidebar');
  const app = renderToStaticMarkup(<App />);
  assert.ok(!app.includes('menu-rows') && !app.includes('menu-head'), 'the sidebar holds the 4 groups and Settings only (§2.1 item 2)');
});

test('specs/151 AC-1: the sidebar closes to width 0 and slides only when motion is allowed', () => {
  assert.match(rule('.menu.collapsed'), /width: 0/);
  assert.match(rule('.menu'), /transition: width 150ms/);
  // Every source stillMotion reads stills it: the root's `still` class stops every transition and animation, the media query too.
  assert.match(rule('.app.still, .app.still *, .app.still *::before, .app.still *::after'), /animation: none !important; transition: none !important/);
  assert.match(css, /@media \(prefers-reduced-motion: reduce\) \{ \.menu \{ transition: none !important; \} \}/);
  const src = readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8');
  assert.match(src, /<div className=\{still\.current \? 'app still' : 'app'\}>/, 'the root takes its motion from stillMotion');
  assert.match(src, /watchMotion\(/, 'a change of the system setting draws the window again');
  // Server-drawn with no bridge and no media, motion is allowed: the root carries no still class.
  const html = renderToStaticMarkup(<App />);
  assert.match(html, /^<div class="app">/, 'motion allowed: no still class');
});

test('specs/151 AC-1: one fixed 52px title bar with the panel toggle, the switcher and the connection words always shown', () => {
  assert.match(rule('.titlebar'), /height: 52px; flex: 0 0 52px/);
  assert.ok(!/flex-wrap/.test(rule('.titlebar')));
  const html = renderToStaticMarkup(<App />);
  const bar = html.slice(html.indexOf('<header'), html.indexOf('</header>'));
  // Spec 138a-A1 (AC-5 as reworded): the bar is the window's one drag region; the capability grants `start_dragging` and nothing more.
  assert.ok(bar.startsWith('<header class="titlebar" data-tauri-drag-region="deep">'), bar.slice(0, 80));
  assert.match(bar, /<rect x="1.75" y="2.5" width="12.5" height="11" rx="2"/, 'the panel icon, not a hamburger');
  // Spec 120 §6 item 2 over the prototype: the connection's word is text in the bar, not a tooltip only (read-only is in the word).
  assert.match(bar, /<button type="button" class="conn-btn" aria-haspopup="dialog" aria-expanded="false" aria-label="[^"]+"><span class="live-dot [a-z]+" aria-hidden="true"><\/span><span class="conn-text" role="status">[^<]+</);
  const cap = JSON.parse(readFileSync(new URL('../src-tauri/capabilities/default.json', import.meta.url), 'utf8'));
  assert.deepEqual(cap.permissions, ['core:event:default', 'core:window:allow-start-dragging']);
});

// Spec 151 §14.5 (151-A6, AC-A6-3): the logo and the wordmark are the prototype's lockup. What is expected is read from the prototype
// file, never copied here, so a change of its drawing moves the test.
type Drawn = { tag: string; attrs: Record<string, string>; text: string; children: Drawn[] };
type Mini = { tagName: string; textContent: string; attrs: { name: string; value: string }[]; children: Mini[] };
const shape = (e: Mini): Drawn => ({
  tag: e.tagName,
  attrs: Object.fromEntries(e.attrs.map((a) => [a.name, a.name === 'style' ? a.value.replace(/[;\s]/g, '') : a.value] as const).sort(([a], [b]) => (a < b ? -1 : 1))),
  text: e.children.length ? '' : e.textContent,
  children: e.children.map(shape),
});
// The small parser keeps an attribute's apostrophes as React writes them.
const parse = (svg: string): Drawn => shape((parseXml(svg.replaceAll('&#x27;', "'")) as unknown as { documentElement: Mini }).documentElement);
const PROTOTYPE = readFileSync(new URL('../../specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html', import.meta.url), 'utf8');
const lockupOf = (theme: 'dark' | 'light'): Drawn => {
  const found = [...PROTOTYPE.matchAll(new RegExp(`<svg class="brand-lockup-${theme}"[\\s\\S]*?</svg>`, 'g'))];
  assert.equal(found.length, 1, `the prototype draws one ${theme} lockup`);
  return parse(found[0]![0]);
};
/** The image without what says how it is shown and named: the prototype hides its two and names the box around them. */
const picture = ({ attrs, ...rest }: Drawn) => {
  const { class: _class, xmlns: _xmlns, role: _role, 'aria-hidden': _hidden, 'aria-label': _label, ...drawn } = attrs;
  return { ...rest, attrs: drawn };
};

test('specs/151 AC-A6-3: the lockup is the prototype\'s own shapes and colours, light and dark, in one named image', () => {
  for (const theme of ['dark', 'light'] as const) {
    const want = lockupOf(theme);
    // The prototype's drawing itself, so that a broken reader cannot make two empty pictures equal.
    assert.deepEqual([want.children.length, want.children[0]!.children.map((c) => c.tag), want.children[1]!.text], [2, ['circle', 'circle', 'circle'], 'DELPHI']);
    const html = renderToStaticMarkup(<Lockup light={theme === 'light'} />);
    const got = parse(html);
    assert.deepEqual(picture(got), picture(want), theme);
    assert.deepEqual([got.attrs.role, got.attrs['aria-label'], got.attrs['aria-hidden']], ['img', 'DELPHI', undefined]);
    assert.ok(!/href|url\(|<image|<use|@import/i.test(html), 'nothing is fetched');
  }
  assert.notDeepEqual(picture(lockupOf('dark')), picture(lockupOf('light')), 'two variants');
});

test('specs/151 AC-A6-3: the bar holds the lockup alone where the six dots and the lower-case word were', () => {
  const html = renderToStaticMarkup(<App />);
  const bar = html.slice(html.indexOf('<header'), html.indexOf('</header>'));
  assert.ok(bar.includes(`<span class="brand">${renderToStaticMarkup(<Lockup light={false} />)}</span>`), 'the brand is the lockup and nothing else');
  assert.equal(bar.split('aria-label="DELPHI"').length - 1, 1);
  assert.ok(!/class="mark"|wordmark|>delphi</.test(bar), 'no dots, no lower-case word');
  assert.ok(!/\n\.(mark|wordmark)\b/.test(css), 'their rules are gone');
  assert.match(rule('.brand'), /flex: none/);
  // The app draws the variant of the theme it shows, pinned or the system's.
  assert.match(readFileSync(new URL('../src/App.tsx', import.meta.url), 'utf8'), /<Lockup light=\{light\} \/>/);
});

// Spec 151 §15.1 (AC-A6-3 as extended): the sizes of the whole bar, each read from the prototype's own rule. Where the parts then stand
// in the drawn page is `dev/visual-check.mjs`'s to compare.
/** A rule's declarations, with `font: <weight> <size>…` as the two it sets. */
const decls = (body: string): Record<string, string> => {
  const out: Record<string, string> = {};
  for (const d of body.replace(/\/\*[\s\S]*?\*\//g, '').split(';')) {
    const at = d.indexOf(':');
    if (at < 0) continue;
    const [k, v] = [d.slice(0, at).trim(), d.slice(at + 1).trim().replace(/\s+/g, ' ').replace(/(^|[ (,])0\./g, '$1.')];
    const font = k === 'font' ? /^(\d+) ([\d.]+px)/.exec(v) : null;
    if (font) { out['font-weight'] = font[1]!; out['font-size'] = font[2]!; } else out[k] = v;
  }
  return out;
};
const protoRule = (sel: string): Record<string, string> => {
  const at = PROTOTYPE.indexOf(`\n    ${sel} {`);
  assert.ok(at >= 0, `the prototype has no rule ${sel}`);
  return decls(PROTOTYPE.slice(PROTOTYPE.indexOf('{', at) + 1, PROTOTYPE.indexOf('}', at)));
};
const px = (v: string | undefined): number => { const m = /^(-?[\d.]+)px$/.exec(v ?? ''); assert.ok(m, `not a length: ${v}`); return Number(m[1]); };

test('specs/151 AC-A6-3 (§15.1): each part of the bar has the prototype\'s size, shape and type size', () => {
  const PARTS: [string, string, string[]][] = [
    ['.topbar', '.titlebar', ['height', 'flex', 'padding', 'gap', 'border-bottom', 'background']],
    ['.topbar-left', '.titlebar-left', ['gap']],
    ['.topbar-right', '.titlebar-right', ['gap']],
    ['.icon-btn', '.icon-btn', ['height', 'min-width', 'padding', 'border-radius', 'gap', 'color']],
    ['.collapsed-badge', '.toggle-badge', ['font-size', 'font-weight', 'color', 'background', 'border', 'padding', 'border-radius']],
    ['.ws-btn', '.where-btn', ['width', 'max-width', 'height', 'padding', 'border', 'border-radius', 'color', 'font-size', 'font-weight', 'gap', 'white-space']],
    ['.conn-btn', '.conn-btn', ['height', 'padding', 'background', 'border', 'border-radius', 'color', 'font-size', 'font-weight', 'gap', 'white-space']],
    ['.live-dot', '.live-dot', ['width', 'height', 'border-radius', 'flex']],
    ['.conn-popover', '.conn-popover', ['width', 'border', 'border-radius', 'padding', 'box-shadow', 'font-size']],
    ['.conn-kv', '.conn-kv', ['gap', 'padding', 'border-bottom']],
    ['.btn.sm', '.conn-popover .conn-refresh', ['padding', 'font-size']],
  ];
  for (const [theirs, ours, props] of PARTS) {
    const want = protoRule(theirs), got = decls(rule(ours));
    for (const p of props) {
      assert.ok(want[p], `the prototype's ${theirs} says nothing of ${p}`);
      assert.equal(got[p], want[p], `${ours} ${p}`);
    }
  }
  // macOS draws its own window buttons: the room for them is the prototype's three drawn ones and the space around them.
  const [traffic, light] = [protoRule('.traffic'), protoRule('.traffic span')];
  const room = px(protoRule('.topbar').padding!.split(' ')[1]) + 3 * px(light.width) + 2 * px(traffic.gap) + px(traffic['margin-right']) + px(protoRule('.topbar-left').gap);
  assert.equal(px(decls(rule('.titlebar.mac'))['padding-left']), room);
});

test('specs/151 AC-1: the page head, narrow column and breadcrumbs follow the prototype', () => {
  const head = renderToStaticMarkup(<PageHead title="Chat" sub="mission m" right={<button type="button">x</button>} />);
  assert.equal(head, '<div class="view-head"><div class="view-head-text"><h1 class="view-title">Chat</h1><div class="view-sub">mission m</div></div><div class="view-head-right"><button type="button">x</button></div></div>');
  assert.match(rule('.view-title'), /font-size: 16px; font-weight: 600/);
  assert.match(rule('.view-sub'), /12.5px\/1.4 var\(--sans\)/);
  assert.match(rule('.view-head'), /border-bottom: 1px solid var\(--line\)/);
  assert.match(renderToStaticMarkup(<Narrow width={920}>x</Narrow>), /max-width:920px/);
  const crumbs = renderToStaticMarkup(<Crumbs trail={[{ label: 'Councils', go: () => {} }, { label: '#1' }]} />);
  assert.match(crumbs, /<button type="button" class="crumb-btn">Councils<\/button><span class="crumb-sep" aria-hidden="true">›<\/span><button type="button" class="crumb-btn current" aria-current="page">#1<\/button>/);
  // All 10 screens title themselves through PageHead.
  for (const f of ['Activity', 'Work', 'Council', 'Encyclopedia', 'Missions', 'Output', 'History', 'Handoff', 'Team', 'Settings']) {
    const src = readFileSync(new URL(`../src/screens/${f}.tsx`, import.meta.url), 'utf8');
    assert.match(src, /<PageHead title=/, f);
  }
});

test('specs/151 AC-2: theme.css defines recessed input tokens for dark and light modes', () => {
  for (const token of ['--field-bg:', '--field-border:', '--field-shadow:', '--focus-ring:']) {
    assert.ok(css.includes(token), `missing ${token} in theme.css`);
  }
  assert.ok(css.includes('.search-input'), 'missing .search-input rule');
});

test('specs/151 AC-2: the prototype tokens, outlined pills and buttons, tinted tags', () => {
  for (const [dark, light] of [['--hover: #1f1c19', '--hover: #e7e3dc'], ['--dim: #7a736b', '--dim: #787169'], ['--badge-bg: #2a2622', '--badge-bg: #e4dfd7'], ['--red: #ef4444', '--red: #dc2626'], ['--amber: #f59e0b', '--amber: #b45309'], ['--blue: #38bdf8', '--blue: #0369a1']]) {
    assert.ok(css.includes(dark), dark);
    assert.equal(css.split(light).length - 1, 2, `${light} in both light blocks`);
  }
  assert.match(css, /--sans: -apple-system, BlinkMacSystemFont, 'SF Pro Text', Inter/);
  assert.match(rule('.pill'), /border-radius: 7px; border: 1px solid var\(--line\); background: transparent/);
  assert.match(rule(".pill[aria-pressed='true'], .pill[aria-selected='true']"), /background: var\(--panel\).*border-color: var\(--muted\)/);
  assert.match(rule('.btn'), /border-radius: 7px.*font: 500 12.5px/);
  assert.match(rule('.btn::before, .pill::before'), /inset: -8px -2px/, 'the hit area stays at least 44px tall');
  for (const v of ['.btn.primary', '.btn.danger', '.btn.good', '.tag.amber', '.tag.blue']) rule(v);
  assert.match(rule('.tag.red, .chip.warn'), /color: var\(--red-ink\)/);
  // Light tag text is darkened to clear AA at 11px on its tint (advocate A6); dark keeps the tag colour itself.
  assert.match(css, /--red-ink: var\(--red\); --amber-ink: var\(--amber\); --live-ink: var\(--live\);/);
  assert.equal((css.match(/--red-ink: #b91c1c; --amber-ink: #92400e; --live-ink: #166534;/g) ?? []).length, 2, 'both light blocks');
  assert.match(rule('.sub'), /var\(--sans\)/);
  assert.match(rule('.time'), /var\(--sans\)/);
});
