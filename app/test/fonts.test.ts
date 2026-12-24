// Spec 151 §15.2 item 2 (erratum 151-A6-E1, AC-A6-12): the window's letters. The files are in the app, unchanged, each with its licence;
// the families, sizes, weights and spacing are read from the prototype, never copied here; and nothing is drawn before they are loaded.
// That a browser really loads and uses them, with no network, is `dev/visual-check.mjs`.
import assert from 'node:assert/strict';
import { createHash } from 'node:crypto';
import { existsSync, readFileSync, readdirSync } from 'node:fs';
import { test } from 'node:test';
import { createElement } from 'react';
import { renderToStaticMarkup } from 'react-dom/server';
import { fontsReady } from '../src/fonts.ts';
import { Rich } from '../src/Rich.tsx';

const at = (path: string) => new URL(`../${path}`, import.meta.url);
const text = (path: string) => readFileSync(at(path), 'utf8');
const bare = (css: string) => css.replace(/\/\*[\s\S]*?\*\//g, '');
const CSS = bare(text('src/theme.css'));
const PROTOTYPE = bare(/<style>([\s\S]*?)<\/style>/.exec(text('../specs/assets/151-app-control-evolution/app-evolution-prototype-v2.html'))![1]!);

type Face = { family: string; weight: string; style: string; src: string };
const FACES: Face[] = [...CSS.matchAll(/@font-face \{([^}]*)\}/g)].map(([, b]) => {
  const of = (p: string) => new RegExp(`(?:^|;)\\s*${p}:\\s*([^;]+)`).exec(b!)?.[1]?.trim() ?? '';
  return { family: of('font-family').replace(/['"]/g, ''), weight: of('font-weight'), style: of('font-style'), src: of('src') };
});

test('specs/151 AC-A6-12: each face names a file of the app, never a font of the machine or of the web', () => {
  assert.deepEqual([...new Set(FACES.map((f) => f.family))].sort(), ['Inter', 'JetBrains Mono', 'Space Grotesk']);
  assert.ok(!/local\(/i.test(CSS));
  assert.ok(!/@import/i.test(CSS));
  const used = FACES.map((f) => {
    const url = /^url\('(\/fonts\/[\w./-]+\.woff2)'\) format\('woff2'\)$/.exec(f.src)?.[1];
    assert.ok(url && existsSync(at(`public${url}`)), `${f.family} ${f.weight}: ${f.src}`);
    return url.slice('/fonts/'.length);
  });
  const folder = readdirSync(at('public/fonts'), { recursive: true }).map(String);
  assert.deepEqual(folder.filter((f) => f.endsWith('.woff2')).sort(), used.sort(), 'a file that no face uses is not shipped');
  // The policy that keeps every fetch inside the app covers fonts too, as it did before them.
  const csp = JSON.parse(text('src-tauri/tauri.conf.json')).app.security.csp as string;
  assert.match(csp, /^default-src 'self';/);
  assert.ok(!csp.includes('font-src'));
});

test('specs/151 AC-A6-12: each file is the one its maker released, and its licence is beside it', () => {
  const rows = new Map([...text('public/fonts/README.md').matchAll(/^\| `([\w./-]+)` \| [^|]+ \| (\d+) \| `([0-9a-f]{64})` \|$/gm)].map((m) => [m[1]!, { bytes: Number(m[2]), sha: m[3]! }]));
  const files = readdirSync(at('public/fonts'), { recursive: true }).map(String).filter((f) => /\/.+\./.test(f));
  assert.deepEqual([...rows.keys()].sort(), files.sort());
  for (const f of files) {
    const b = readFileSync(at(`public/fonts/${f}`));
    assert.equal(b.length, rows.get(f)!.bytes, f);
    assert.equal(createHash('sha256').update(b).digest('hex'), rows.get(f)!.sha, f);
    if (f.endsWith('.woff2')) assert.equal(b.subarray(0, 4).toString('latin1'), 'wOF2', f);
  }
  for (const [folder, file] of [['inter', 'LICENSE.txt'], ['jetbrains-mono', 'OFL.txt'], ['space-grotesk', 'OFL.txt']]) {
    const licence = text(`public/fonts/${folder}/${file}`);
    assert.match(licence, /^Copyright .*Project Authors/);
    assert.match(licence, /SIL OPEN FONT LICENSE Version 1\.1/);
  }
});

const token = (css: string, name: string) => new RegExp(`${name}:\\s*([^;]+);`).exec(css)?.[1]?.trim();

test('specs/151 AC-A6-12: the three families are the prototype\'s, with the machine\'s fonts after each for what it lacks', () => {
  assert.equal(token(CSS, '--display'), token(PROTOTYPE, '--display'));
  assert.equal(token(CSS, '--sans'), token(PROTOTYPE, '--font'));
  assert.equal(token(CSS, '--mono'), token(PROTOTYPE, '--mono'));
  // A weight that has no file would be drawn as another one, thickened by the browser.
  const weights = new Set([...CSS.replace(/@font-face \{[^}]*\}/g, '').matchAll(/font(?:-weight)?:\s*(\d{3})\b/g)].map((m) => m[1]!));
  for (const family of ['Inter', 'JetBrains Mono']) for (const w of weights) assert.ok(FACES.some((f) => f.family === family && f.weight === w && f.style === 'normal'), `${family} ${w}`);
});

/** What a rule says of its letters, with `font: 500 12px/1.3 var(--sans)` read as its parts. A later rule of the same name wins. */
const type = (css: string, sel: string): Record<string, string> => {
  const out: Record<string, string> = {};
  const n = (v: string) => v.trim().replace(/\b0\./g, '.');
  for (const [, head, body] of css.matchAll(/([^{}]+)\{([^{}]*)\}/g)) {
    if (!head!.split(',').some((h) => h.trim().replace(/\s+/g, ' ') === sel)) continue;
    for (const d of body!.split(';')) {
      const [p, v] = [d.slice(0, d.indexOf(':')).trim(), n(d.slice(d.indexOf(':') + 1))];
      const short = p === 'font' ? /^(?:(\d{3}) )?([\d.]+px)(?:\/[\d.]+)? var\(--(\w+)\)$/.exec(v) : null;
      if (short) Object.assign(out, { 'font-weight': short[1] ?? '400', 'font-size': short[2], 'font-family': `var(--${short[3]})` });
      else if (/^(font-(family|size|weight)|letter-spacing)$/.test(p)) out[p] = v;
    }
  }
  if (out['font-family'] === 'var(--sans)') out['font-family'] = 'var(--font)';
  return out;
};

test('specs/151 AC-A6-12: a part both draw has the prototype\'s family, size, weight and spacing', () => {
  // Ours, and the prototype's rule for the same part.
  const PARTS: [string, string][] = [
    ['.view-title', '.view-title'], ['.view-sub', '.view-sub'], ['.menu-group-label', '.group-label'], ['.menu-item', '.nav-item'], ['.menu-badge', '.badge'],
    ['.where-btn', '.ws-btn'], ['.conn-btn', '.conn-btn'], ['.conn-popover', '.conn-popover'], ['.kbd-hint', '.kbd-hint'], ['.toggle-badge', '.collapsed-badge'],
    ['.seg-btn', '.seg-btn'], ['.pill', '.pill'], ['.btn', '.btn'], ['.btn.small', '.btn.sm'], ['.tag', '.tag'], ['.rel-time', '.rel-time'], ['.mono-box', '.mono-box'],
    ['.msg-who', '.role-chip'], ['.msg-role', '.msg-role'], ['.msg-bubble', '.msg-bubble'], ['.show-more-btn', '.show-more-btn'], ['.msg-menu > button', '.msg-menu button'],
    ['.delivered', '.delivered-note'], ['.relayed', '.relay-card'], ['.composer-wrap .composer .note-field', '.composer textarea'], ['.at-option', '.mention-opt'],
    ['.agent-id', '.role-badge'], ['.empty', '.quiet-placeholder'], ['.front-search', '.front-search'], ['.crumb-btn', '.crumb-btn'], ['.crumb-btn.current', '.crumb-btn.current'],
    ['.wiki-infobox-title', '.wiki-infobox-title'], ['.wiki-article .said.doc', '.wiki-article p'], ['.wiki-article .said.doc li', '.wiki-article li'],
    ['.wiki-article .rich .md-h2', '.wiki-article h2'], ['.md-link', '.inapp-link'], ['.cite.num', '.cite'], ['.cap-table', '.cap-table'], ['.cap-table th', '.cap-table th'],
    ['.diff-box', '.diff-box'], ['.red-banner', '.red-banner'], ['.skill-pill', '.skill-pill'],
  ];
  // Where the weight is on a part inside, or on every heading of a text.
  const INSIDE: Record<string, string> = { '.agent-id': '.agent-id .who', '.wiki-article .rich .md-h2': '.rich .md-h' };
  for (const [mine, proto] of PARTS) {
    const ours = { ...type(CSS, mine) }, theirs = type(PROTOTYPE, proto);
    assert.ok(Object.keys(theirs).length > 0, `${proto} is in the prototype`);
    if (INSIDE[mine]) ours['font-weight'] = type(CSS, INSIDE[mine]!)['font-weight']!;
    for (const [p, v] of Object.entries(theirs)) assert.equal(ours[p] ?? (p === 'font-family' ? 'var(--font)' : undefined), v, `${mine}: ${p}`);
  }
});

test('specs/151 AC-A6-12: exact text is drawn character by character', () => {
  const rule = CSS.split('}').find((r) => r.includes('font-variant-ligatures: none'));
  for (const part of ['.answer-card', '.diff-box', '.copy-line', '.md-addr']) assert.ok(rule?.includes(part), part);
});

test('specs/151 AC-A6-12: the window waits for its letters, and never for ever', async () => {
  const seen: string[] = [];
  const slow = { load: () => new Promise((done) => setTimeout(() => { seen.push('slow'); done(null); }, 20)) };
  await fontsReady([{ load: async () => { seen.push('fast'); } }, slow]);
  assert.deepEqual(seen, ['fast', 'slow'], 'every face is loaded first');
  await fontsReady([{ load: async () => { throw new Error('cannot be read'); } }, { load: () => { throw new Error('at once'); } }]);
  await fontsReady([{ load: () => new Promise(() => {}) }], 5);
  await fontsReady(undefined);
  assert.match(text('src/main.tsx'), /fontsReady\(document\.fonts\)\.then\(\(\) => root\.render\(/);
});

test('specs/151 AL-8: a link to a topic with no page yet is red and says so; one whose page is there, or not known, is not', () => {
  const html = (noPage?: (s: string) => boolean) => renderToStaticMarkup(createElement(Rich, { text: '[Lamps](page:lamps) and [Tides](page:tides)', ctx: { openPage: () => {}, noPage } }));
  const got = html((s) => s === 'tides');
  assert.match(got, /<button type="button" class="md-link" title="the topic page lamps">/);
  assert.match(got, /<button type="button" class="md-link no-page" title="the topic page tides \(no page yet\)">/);
  assert.ok(!html().includes('no-page'));
});
